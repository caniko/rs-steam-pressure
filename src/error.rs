//! Error types for steam-pressure.

use thiserror::Error;

/// Errors returned by [`crate::Presence`] methods.
#[derive(Debug, Error)]
pub enum PresenceError {
    /// Steam support was not compiled into this build.
    #[error("Steam presence is not available in this build")]
    NotAvailableBuild,

    /// Steam support is compiled in but the `bevy_steamworks::Client`
    /// resource is not present at runtime (Steam initialization failed,
    /// daemon down, sandbox blocked it, ...).
    #[error("Steam presence is not available at runtime (resource missing)")]
    NotAvailableRuntime,

    /// A Steam SDK call failed.
    #[error("Steam call failed: {reason}")]
    SteamCallFailed {
        /// Human-readable failure cause.
        reason: String,
    },
}
