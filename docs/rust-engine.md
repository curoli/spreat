# Rust rules engine

The browser prototype remains unchanged. The new dependency-free `spreat-core`
crate is a library for future CLI, Python and mobile frontends. It supports the
same hexagonal boards (browser radii 3–7), smaller radii 1–2 for tests, and 2–6
players. Field IDs and ordered neighbours match `src/game/board.js`. It keeps
geometry immutable and shared across positions.

## APIs

- `Position::new` creates an empty board. `Position::from_stable_cells`
  validates stable diagrams, owners, player count and turn consistency.
  It derives move count from atom conservation; it does not prove that every
  imported stable diagram is reachable from an empty board.
- `play` is the authoritative move, with a FIFO queue and the browser's
  neighbour order. `play_with_trace` additionally records the exact explosion
  IDs for UI replay, rather than copying all intermediate boards.
- `evaluate` evaluates one search candidate using waves.
- `evaluate_all` returns the stable successors of all legal moves in field-ID
  order, sharing first waves across critical components. Both search APIs
  return `Outcome::Win(player)` for a terminal move rather than an alternative
  terminal board. The actual winning diagram is obtained with `play`.
- `EvaluationStats` reports candidate count and how often the first wave
  was shared. It measures closures, not a promised speedup.
- Not yet included: AI policy, CLI, Python bindings, web integration and mobile
  frontends.

## Why waves are exact

Let `h(v)` denote the atoms of field `v`, `d(v)` its degree, and `L = D-A`
the graph Laplacian. A stable field has `0 <= h(v) < d(v)`. A move on `s`
adds one atom to `s`. For a fully stabilizing legal cascade with `u(v)`
explosions at each field, its final counts are

```
h' = h + e_s - L u
```

The stable configuration and the explosion counts are independent of the order
of legal firings (Björner, Lovász and Shor, *Chip-firing games on graphs*,
[1991](https://doi.org/10.1016/S0195-6698(13)80111-4)). All fields touched
during a move take the moving player's colour unless empty, so this also
determines the stable owners. An untouched field keeps its original owner.

A wave starts by firing the source once and lets every other field fire as
soon as it becomes critical, but never fires a field twice. Let `W` be the set
already fired. A not-yet-fired vertex joins when

```
|N(v) ∩ W| >= d(v) - h(v)
```

For the first wave, all vertices except the source start stable. Before a
hypothetical first repeat elsewhere, each of its neighbours could have sent it
at most one atom, leaving at most `h(v) < d(v)` after it fires. Hence every
other field is stable at the end of the wave, and only the source can remain
critical. The next wave repeats with the new counts. The closure uses a small
bitset plus a queue and per-field incoming counts.

All fields that are initially one atom short of exploding in a connected
component belong to the same first wave, regardless of which is the source.
Indeed each can be reached along a path of initially critical fields, and
the above monotone closure starting from any of them therefore contains the
other initial sources. Their closures are identical. We include opposing
critical fields in this component even though moves on them are illegal.

We compute their shared wave once, giving the shared diagram
`h - L 1_W`; if there are at least two legal sources, each has at least one
fired neighbour, so the common diagram is nonnegative and stable. The only
difference after this wave is `+e_s`. Apply it separately and evaluate any
remaining waves. An already-winning common wave needs no terminal diagrams
for search.

## Terminal semantics and termination

The game's stopping rule matters: the original browser stops immediately once
there are no opposing atoms after all players have had a turn. Consequently,
different legal firing orders can lead to different **terminal snapshots**, even
though the winner is the same. In the actual move API we keep the original
FIFO order and preserve still-critical cells in the terminal diagram when
that is when victory occurred. The search representation deliberately does
not promise that diagram.

Unlike a dissipative abelian sandpile, Spreat has no sink. All atoms are
conserved and the total increases by one each turn; a stable board has at
most `sum(d(v)-1)` atoms. If a legal nonterminating firing sequence existed on
this connected finite graph, some vertex would fire infinitely often. Its
neighbours receive infinitely many atoms and (since the total is bounded)
must also fire infinitely often. By connectedness every vertex must fire;
every opposing atom would therefore have been captured in finite time.
After the opening the game must either stabilize or declare victory. Before
the opening guard lifts the number of atoms is below the number of edges even
on radius 1 (12 edges, at most 5 atoms); the chip-firing theorem guarantees
stabilization. The Rust engine does not cut a valid cascade off at 700
explosions.

## Verification and performance

```sh
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
node test/check-rust-parity.js
cargo bench --workspace --locked --bench successors
```

The Rust tests check exact stable states, conservation, owner totals,
elimination and validation, deterministic multi-player games, the immediate
FIFO win snapshot, shared waves spanning an opposing critical field, and a
synthetic long cascade exceeding the legacy cutoff. The JavaScript parity
test runs the actual existing rules against both Rust APIs; it compares
exact FIFO diagrams and traces also for winning moves. Search results compare
the exact stable diagram for nonterminal moves, and the winner for terminal
moves. The historical 700-explosion cutoff is not treated as a legal rule.

The release benchmark compares equivalent complete lists of candidate
outcomes from deterministic reachable games (radii 3, 5, 7; 2, 3, 6 players).
It reports the whole corpus and the subset where sharing is possible separately
from a deliberately saturated synthetic stress case. It does not measure AI
strength. Run it on the target device rather than assuming any absolute speed.
