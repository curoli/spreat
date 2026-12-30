# spreat-core

Pure Rust rules for [Spreat](https://github.com/curoli/spreat), a hexagonal chain-reaction board game. Geometry is shared and immutable; game state is compact and deterministic.

- `Position::play_with_trace` returns the exact FIFO explosion trace and authoritative final diagram.
- `Position::evaluate_all` shares abelian explosion waves across initially critical components, for fast computer search.
- A terminal search result reports only the winner; an actual move still stops at the exact FIFO victory point.
- Two to six players and board radii one to seven.

See the repository's [engine notes](https://github.com/curoli/spreat/blob/master/docs/rust-engine.md) for proof, tests and compatibility details. MIT.
