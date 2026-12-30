# Spreat Python bindings

Python access to the shared Rust rules and computer player for [Spreat](https://github.com/curoli/spreat). The distribution is named `spreat-python`; the import is `spreat`.

```python
from spreat import Position

position = Position(radius=3, players=2)
while position.winner is None:
    result = position.choose_move("medium")
    if result is None:
        break
    trace = position.play_with_trace(result.field)
    print(trace.target, trace.explosions)
    position = trace.position
print(position.winner)
```

Fields and players are zero-indexed. Board IDs use the Rust game's lexicographic
coordinate order. `Position.cells` is a list of `(atoms, owner)` pairs, where
`owner` is `None` for empty cells. Board geometry is available via
`position.board.coordinates(field)`, `neighbors(field)`, and `degree(field)`.
Board and position objects are immutable; returned Python lists are copies.
`Position.from_stable_cells(radius, players, current_player, cells)` supports
validated stable diagrams, not transient cascade snapshots or unstable
early-win diagrams.

`choose_move` returns a `SearchResult` with the selected field, score,
completed search depth, number of evaluated candidates, and cache hits.
Difficulty presets are `"weak"`, `"medium"` and `"strong"`; keyword arguments
`max_depth` and `node_budget` can override them for deterministic experiments.
Search does not mutate the position and releases the Python GIL during the
Rust computation. A terminal position returns `None`.

Actual moves use the original FIFO cascade order. `play_with_trace` returns
the placed field, ordered list of explosions, and the new game position. An
application can animate these events rather than animate the faster grouped
search simulations. `play` returns the new position directly. Invalid rules
inputs raise `ValueError`; Python numeric conversion rejects out-of-range
integers with `OverflowError`.

## Build and test locally

From the repository root, use a virtual environment with maturin installed:

```sh
maturin develop --release --manifest-path crates/spreat-python/Cargo.toml
python -m unittest discover -s crates/spreat-python/tests -v
```

MIT license.

The regular CPython extension uses the stable ABI from Python 3.9 onward; the same wheel is tested on 3.9, 3.13 and 3.15 in CI. Free-threaded Python wheels are not included.

## Release procedure

After review, use the `Publish Python package` workflow on `master` with the
exact manifest version. The `pypi` environment must be restricted to `master`
and the PyPI Trusted Publisher must be registered for `curoli/spreat`,
`release-python.yml`, environment `pypi`, distribution `spreat-python`.
The workflow builds and tests all distributions before requesting a scoped
OIDC token, and does not publish on ordinary pushes or pull requests.
