# <img src="public/spreat.svg" width="40" height="40" alt="" /> Spreat

Spreat is a static browser game prototype for a chain-reaction board game on a
hexagonal grid.

## Rules

Board game where two (or more) players place atoms on hexagons until these
explode and distribute atoms around, causing chain reactions.

The board consists of hexagons arranged in a honeycomb pattern. Players take
turns. During each turn, a player places a new atom they own on a hexagon that
is either empty or occupied by the player's own atoms.

As soon as a hexagon acquires at least as many atoms as it has nearest
neighbours, it explodes and one atom is distributed to each neighbour while
turning any atoms already on these neighbours into atoms of the player who
triggered the explosion.

An explosion can cause neighbours to immediately explode, too, and trigger a
chain reaction.

The goal is to turn all other players' atoms into your own.

## Run locally

This project no longer depends on Play Framework. It is a static web project.
You can either open `index.html` directly in a browser or serve the directory
with any simple static file server.

Examples:

```bash
python3 -m http.server 8000
```

Then open `http://localhost:8000/`.

## Run tests

The test suite uses Node's built-in test runner. UI regression tests use
LinkeDOM to exercise the bundled D3 library against an SVG DOM.
Use Node.js 20.19 or newer:

```bash
npm ci
npm test
```

The rules engine tests can also run without installing development dependencies:

```bash
node --test test/rules.test.js
```

## Project structure

- `index.html` is the static entry page.
- `src/game/` contains the pure board and rules logic.
- `src/ui/` contains the D3-based rendering and interaction code.
- `src/main.js` wires game state to the UI and serves as the browser entrypoint.
- `public/javascripts/d3.min.js` is the bundled D3 7.9.0 dependency.

## Rust rules engine

`crates/spreat-core` is a dependency-free rules library. The actual move API
preserves the browser's explosion order; the search API computes exact stable
successors and reuses shared explosion waves. The existing browser remains
unchanged. See [the Rust engine documentation](docs/rust-engine.md) for the
API, mathematical reasoning, verification commands and benchmarks.

## Computer player

The `spreat-engine` crate provides deterministic Weak, Medium and Strong
strategies, using iterative-depth alpha-beta search for two players and Max-n
for multiplayer. It searches with the shared-wave API, then applies chosen
moves through the FIFO API like any human move. See the [engine README](crates/spreat-engine/README.md)
for usage and the reproducible strength trials.

## Terminal and Python

Play from crates.io: `cargo install spreat-cli --locked` and then `spreat`.
To try the latest source, run `cargo run --release -p spreat-cli` from the
repository root on current `master`. See the
[terminal game README](crates/spreat-cli/README.md) for all settings.

The `spreat-python` distribution exposes immutable game states, actual FIFO
move traces and the same computer player as a native Python extension. See the
[Python README](crates/spreat-python/README.md) for building and use.

## Android and iPhone

The shared Flutter app uses the same Rust engine, including exact FIFO
animations and computer opponents. See the [mobile development guide](mobile/README.md)
for local and simulator builds. Store releases and signing are separate.

## Dependencies

D3 is pinned to [7.9.0](https://github.com/d3/d3/releases/tag/v7.9.0) and
bundled locally so the game also works offline. The browser needs no package
installation or build step. The distribution comes from
`https://cdn.jsdelivr.net/npm/d3@7.9.0/dist/d3.min.js`; its license is in
`public/javascripts/d3.LICENSE`.

When upgrading D3, replace the bundle and license together and run `npm test`.
UI tests cover data joins, event arguments, and animation completion, which
are particularly important when changing D3 versions.

## History

This game has been modeled after two games I encountered years ago, both being
played on a checkerboard.

The first was called Sprengmeister (German for "demolition master") running on
an Atari ST. In Sprengmeister, explosions happened one at a time, so a
symmetric distribution of atoms may become unsymmetric during explosions.

The second was called Atomic, and I don't remember whether it was on Atari ST
or Intel x86. I also don't remember whether it handled explosions consecutively
or concurrently, but I do remember that it had some bugs and crashed on
occasion.

Oliver Ruebenacker, June 5, Cambridge, MA, USA
