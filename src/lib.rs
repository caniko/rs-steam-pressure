//! steam-pressure — zero-cost abstraction over Steam presence for Bevy.
//!
//! # Why
//!
//! Bevy applications that target both Steam-enabled desktop builds and
//! Steam-less builds (mobile, Linux headless, no-Steam CI) typically scatter
//! `Option<Res<bevy_steamworks::Client>>` across every system that might need
//! Steam APIs. The Option pattern has three problems:
//!
//! 1. Every consumer site has to spell the boilerplate (`let Some(c) = client
//!    else { return };`) which silently turns absent-backend into "do nothing"
//!    — a footgun when callers actually wanted an error.
//! 2. Bevy observers (`On<...>`) cannot use `.run_if(resource_exists::<...>)`,
//!    so the Option is the only available gate inside observers — propagating
//!    the pattern unevenly across systems vs observers.
//! 3. The Option burns a runtime branch even in builds where the resource is
//!    *known to be absent at compile time* (no-Steam mobile builds).
//!
//! This crate replaces that pattern with one `SystemParam`, [`Presence`],
//! whose backend is selected at compile time:
//!
//! - With `feature = "steam"` (the default): a thin wrapper over
//!   `Option<Res<bevy_steamworks::Client>>`. The Option lives *inside* the
//!   wrapper; consumers never see it. The runtime branch is still there but
//!   pays for itself exactly once per consumer (instead of being re-typed
//!   into every system signature).
//!
//! - Without `feature = "steam"`: a ZST. [`Presence::is_available`] is a
//!   `const fn` returning `false`. Consumer code shaped as
//!   `if presence.is_available() { ... }` compiles away entirely; the
//!   matching `with_steam(|c| ...)` closures type-check but the body is
//!   never reachable.
//!
//! Steam initialization is genuinely runtime-fallible (Steam daemon down,
//! corrupt install, sandbox lockout), so the *steam build* must keep a runtime
//! branch. The architectural cost is honest: one branch per consumer system,
//! hidden behind the [`Presence::is_available`] / [`Presence::with_steam`]
//! façade. Source code is shape-identical in both feature configurations.
//!
//! # Wiring
//!
//! The host application is responsible for adding `SteamworksPlugin::init_app(app_id)`
//! BEFORE `DefaultPlugins`. The [`Presence`] SystemParam then automatically
//! picks up the `Res<bevy_steamworks::Client>` resource. The crate's
//! [`PresencePlugin`] is currently a no-op marker; it exists for forward
//! compatibility (future Steam-callback bridging may move inside the plugin).
//!
//! # Example
//!
//! ```ignore
//! use steam_pressure::Presence;
//! use bevy::prelude::*;
//!
//! fn my_system(presence: Presence) {
//!     if !presence.is_available() {
//!         return; // compiles away under no-steam
//!     }
//!     if let Some(persona) = presence.local_persona_name() {
//!         info!("hello, {persona}");
//!     }
//! }
//! ```

#![warn(missing_docs)]

mod error;
mod ids;

pub use error::PresenceError;
pub use ids::{FriendSummary, LobbyId, SteamId};

use bevy::prelude::*;

/// Compile-time constant: `true` when this build includes the Steam backend,
/// `false` otherwise.
///
/// Consumers can use this to gate code regions that the optimizer should drop
/// in the no-steam build. [`Presence::is_available`] additionally checks the
/// runtime resource state in the steam build; in the no-steam build it is
/// `const false` and identical to this constant.
#[cfg(feature = "steam")]
pub const STEAM_AVAILABLE: bool = true;
/// Compile-time constant: `true` when this build includes the Steam backend,
/// `false` otherwise.
#[cfg(not(feature = "steam"))]
pub const STEAM_AVAILABLE: bool = false;

// =============================================================================
// Re-exports for low-level callers (Steam-only).
// =============================================================================

/// Re-export of `bevy_steamworks::Client`, available only in the steam build.
///
/// Use this through [`Presence::with_steam`] when you need access to APIs not
/// covered by the [`Presence`] surface (e.g. `client.networking_sockets()` for
/// threading into a transport configuration). The closure body is unreachable
/// in the no-steam build.
#[cfg(feature = "steam")]
pub use bevy_steamworks::Client as SteamClient;

/// Re-export of `bevy_steamworks` for downstream advanced uses.
#[cfg(feature = "steam")]
pub use bevy_steamworks;

// =============================================================================
// Plugin
// =============================================================================

/// Bevy plugin marker for [`Presence`]. Currently a no-op.
///
/// The host application must still call `SteamworksPlugin::init_app(app_id)`
/// before `DefaultPlugins`. This plugin exists to give callers a single
/// "register the abstraction" call site, and to host future event bridging
/// (Steam callbacks → Bevy events) without churning consumer code.
pub struct PresencePlugin;

impl Plugin for PresencePlugin {
    fn build(&self, _app: &mut App) {
        // Reserved for future event-bridge wiring. The Steam client resource
        // is inserted by the host application's SteamworksPlugin.
    }
}

// =============================================================================
// SystemParam (steam backend)
// =============================================================================

#[cfg(feature = "steam")]
mod backend {
    use super::*;
    use bevy::ecs::system::SystemParam;

    /// Cross-platform Steam presence accessor.
    ///
    /// Use as a Bevy `SystemParam` in any system or observer that needs Steam
    /// APIs. Methods that query Steam return `Option<...>` to model the
    /// "Steam absent at runtime" case explicitly (e.g. Steam init failed at
    /// startup). The no-steam build short-circuits every method to `None` /
    /// no-op, and [`Presence::is_available`] becomes `const false`.
    ///
    /// See the [crate-level docs](crate) for the architectural rationale.
    #[derive(SystemParam)]
    pub struct Presence<'w> {
        inner: Option<Res<'w, SteamClient>>,
    }

    impl<'w> Presence<'w> {
        /// Returns `true` if Steam is available in both build and runtime.
        ///
        /// In the no-steam build this is a `const fn` returning `false` and
        /// the consumer's `if presence.is_available() { ... }` block is
        /// dead-code-eliminated. In the steam build this checks whether the
        /// `bevy_steamworks::Client` resource was inserted (Steam init
        /// succeeded).
        #[inline(always)]
        pub fn is_available(&self) -> bool {
            self.inner.is_some()
        }

        /// Steam ID of the local user, if Steam is available.
        #[inline]
        pub fn local_steam_id(&self) -> Option<u64> {
            self.inner.as_deref().map(|c| c.user().steam_id().raw())
        }

        /// Local user's Steam persona name, if Steam is available.
        #[inline]
        pub fn local_persona_name(&self) -> Option<String> {
            self.inner.as_deref().map(|c| c.friends().name())
        }

        /// Snapshot of immediate Steam friends.
        ///
        /// Returns an empty `Vec` when Steam is unavailable.
        #[inline]
        pub fn friend_summaries(&self) -> Vec<FriendSummary> {
            let Some(client) = self.inner.as_deref() else {
                return Vec::new();
            };
            client
                .friends()
                .get_friends(bevy_steamworks::FriendFlags::IMMEDIATE)
                .into_iter()
                .map(|friend| FriendSummary {
                    id: friend.id().raw(),
                    name: friend.name(),
                    state: format!("{:?}", friend.state()),
                })
                .collect()
        }

        /// Invite a friend to join the current Steam game via connect-string.
        pub fn invite_friend(&self, steam_id: u64, connect: &str) -> Result<(), PresenceError> {
            let Some(client) = self.inner.as_deref() else {
                return Err(PresenceError::NotAvailableRuntime);
            };
            client
                .friends()
                .get_friend(bevy_steamworks::SteamId::from_raw(steam_id))
                .invite_user_to_game(connect);
            Ok(())
        }

        /// Steam ID of a lobby's owner (host).
        #[inline]
        pub fn lobby_owner(&self, lobby: LobbyId) -> Option<SteamId> {
            let client = self.inner.as_deref()?;
            let owner = client
                .matchmaking()
                .lobby_owner(bevy_steamworks::LobbyId::from_raw(lobby.raw()));
            Some(SteamId::from(owner.raw()))
        }

        /// List the Steam IDs of every member currently in a lobby.
        ///
        /// Returns an empty `Vec` when Steam is unavailable.
        #[inline]
        pub fn lobby_members(&self, lobby: LobbyId) -> Vec<SteamId> {
            let Some(client) = self.inner.as_deref() else {
                return Vec::new();
            };
            client
                .matchmaking()
                .lobby_members(bevy_steamworks::LobbyId::from_raw(lobby.raw()))
                .into_iter()
                .map(|id| SteamId::from(id.raw()))
                .collect()
        }

        /// Look up a metadata key on a lobby.
        #[inline]
        pub fn lobby_data(&self, lobby: LobbyId, key: &str) -> Option<String> {
            let client = self.inner.as_deref()?;
            client
                .matchmaking()
                .lobby_data(bevy_steamworks::LobbyId::from_raw(lobby.raw()), key)
        }

        /// Leave a Steam lobby, if Steam is available.
        #[inline]
        pub fn leave_lobby(&self, lobby: LobbyId) {
            if let Some(client) = self.inner.as_deref() {
                client
                    .matchmaking()
                    .leave_lobby(bevy_steamworks::LobbyId::from_raw(lobby.raw()));
            }
        }

        /// Low-level escape hatch for callers that need raw `bevy_steamworks::Client`
        /// access (e.g. threading `networking_sockets()` / `networking_utils()` into
        /// transport configuration). Returns `None` when Steam is unavailable.
        ///
        /// The closure body is unreachable in the no-steam build because the
        /// no-steam [`Presence::with_steam`] short-circuits to `None` before
        /// the closure is called.
        #[inline]
        pub fn with_steam<R>(&self, f: impl FnOnce(&SteamClient) -> R) -> Option<R> {
            self.inner.as_deref().map(f)
        }
    }
}

// =============================================================================
// SystemParam (no-steam backend)
// =============================================================================

#[cfg(not(feature = "steam"))]
mod backend {
    use super::*;
    use bevy::ecs::system::SystemParam;

    /// No-steam-backend marker — never holds a value. The closure-arg form is
    /// retained so consumer code that takes `|client: &SteamClient| ...`
    /// type-checks under both feature configs. Constructing a value is
    /// impossible, so the closure body is unreachable; the optimizer
    /// drops it together with the surrounding `if presence.is_available()`
    /// branch.
    #[doc(hidden)]
    #[derive(Resource)]
    pub enum SteamClient {}

    /// Cross-platform Steam presence accessor — no-steam backend.
    ///
    /// In this build the SystemParam has no fields. Every accessor returns the
    /// "absent" answer and inlines to a constant the compiler can fold away.
    #[derive(SystemParam)]
    pub struct Presence<'w> {
        #[doc(hidden)]
        _marker: std::marker::PhantomData<&'w ()>,
    }

    impl<'w> Presence<'w> {
        /// Always `false` in the no-steam build.
        #[inline(always)]
        #[must_use]
        pub const fn is_available(&self) -> bool {
            false
        }

        /// Always `None` in the no-steam build.
        #[inline(always)]
        #[must_use]
        pub const fn local_steam_id(&self) -> Option<u64> {
            None
        }

        /// Always `None` in the no-steam build.
        #[inline(always)]
        #[must_use]
        pub fn local_persona_name(&self) -> Option<String> {
            None
        }

        /// Always empty in the no-steam build.
        #[inline(always)]
        #[must_use]
        pub fn friend_summaries(&self) -> Vec<FriendSummary> {
            Vec::new()
        }

        /// Always `Err(PresenceError::NotAvailableBuild)` in the no-steam build.
        #[inline(always)]
        pub fn invite_friend(&self, _steam_id: u64, _connect: &str) -> Result<(), PresenceError> {
            Err(PresenceError::NotAvailableBuild)
        }

        /// Always `None` in the no-steam build.
        #[inline(always)]
        #[must_use]
        pub const fn lobby_owner(&self, _lobby: LobbyId) -> Option<SteamId> {
            None
        }

        /// Always empty in the no-steam build.
        #[inline(always)]
        #[must_use]
        pub fn lobby_members(&self, _lobby: LobbyId) -> Vec<SteamId> {
            Vec::new()
        }

        /// Always `None` in the no-steam build.
        #[inline(always)]
        #[must_use]
        pub fn lobby_data(&self, _lobby: LobbyId, _key: &str) -> Option<String> {
            None
        }

        /// No-op in the no-steam build.
        #[inline(always)]
        pub const fn leave_lobby(&self, _lobby: LobbyId) {}

        /// Always returns `None` without invoking the closure.
        #[inline(always)]
        pub fn with_steam<R>(&self, _f: impl FnOnce(&SteamClient) -> R) -> Option<R> {
            None
        }
    }
}

pub use backend::Presence;
#[cfg(not(feature = "steam"))]
pub use backend::SteamClient;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::assertions_on_constants)]
    fn steam_available_constant_matches_feature() {
        #[cfg(feature = "steam")]
        const _: () = assert!(STEAM_AVAILABLE);
        #[cfg(not(feature = "steam"))]
        const _: () = assert!(!STEAM_AVAILABLE);
    }

    /// Smoke: registering the plugin compiles.
    #[test]
    fn plugin_builds() {
        let mut app = App::new();
        app.add_plugins(PresencePlugin);
    }
}
