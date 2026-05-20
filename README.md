# steam-pressure

A zero-cost abstraction over Steam presence (lobbies, friends, invites, persistent identity, P2P transport) for Bevy applications.

The crate exposes a single uniform Bevy `SystemParam` whose backend is selected at compile time:

- `feature = "steam"` (default) — backed by the real Steam client.
- `feature = "steam"` disabled — backed by a ZST stub with no-op methods. The `is_available()` query becomes a compile-time `false`, and consumers' Steam-conditional code dead-code-eliminates cleanly.

Systems and observers can write the same code regardless of build flavour; the compiler erases the absent-backend path entirely. No `Option<Res<SteamClient>>` boilerplate at the call sites.

## Status

Early development. Initial seed.

## License

Apache-2.0 OR MIT.
