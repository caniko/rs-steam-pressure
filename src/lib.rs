//! steam-pressure — zero-cost abstraction over Steam presence.
//!
//! See README.md for design intent. Initial seed; real API lands in the
//! follow-up phase that migrates regicide's SteamClient call sites.

#![cfg_attr(not(feature = "steam"), allow(dead_code))]
