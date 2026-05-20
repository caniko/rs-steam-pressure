//! Newtype id wrappers that exist in both feature configurations.
//!
//! These id types wrap `u64` in both builds. In the steam build they wrap a
//! Steam-issued identifier; in the no-steam build they wrap an arbitrary
//! `u64` that is never produced (no code path constructs one). Keeping the
//! types present unconditionally lets consumer signatures be identical
//! across builds.

/// Stable Steam lobby identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LobbyId(u64);

impl LobbyId {
    /// Wrap a raw `u64` lobby id.
    #[inline]
    #[must_use]
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// Unwrap to the raw `u64`.
    #[inline]
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

impl From<u64> for LobbyId {
    #[inline]
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl From<LobbyId> for u64 {
    #[inline]
    fn from(value: LobbyId) -> Self {
        value.0
    }
}

/// Stable Steam user identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SteamId(u64);

impl SteamId {
    /// Wrap a raw `u64` Steam id.
    #[inline]
    #[must_use]
    pub const fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    /// Unwrap to the raw `u64`.
    #[inline]
    #[must_use]
    pub const fn raw(self) -> u64 {
        self.0
    }
}

impl From<u64> for SteamId {
    #[inline]
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl From<SteamId> for u64 {
    #[inline]
    fn from(value: SteamId) -> Self {
        value.0
    }
}

/// Lightweight friend record returned by [`crate::Presence::friend_summaries`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FriendSummary {
    /// Raw Steam ID of the friend.
    pub id: u64,
    /// Persona name of the friend.
    pub name: String,
    /// Friend's online state as a free-form string (debug formatting of
    /// `steamworks::FriendState`).
    pub state: String,
}
