# Spreat terminal game

Play the hexagonal chain-reaction game in a terminal using the Rust rules and
strategic computer-player engine. From the repository root:

```sh
cargo run --release -p spreat-cli
cargo run --release -p spreat-cli -- --size 4 --players human,weak,medium
cargo run --release -p spreat-cli -- --size 3 --players human,human --delay-ms 300
cargo run --release -p spreat-cli -- --players weak,weak --no-animate
```

Choose a board radius from 3 to 7, and 2–6 players (any mixture of humans
and weak, medium or strong computer opponents). In a color-capable terminal,
the board uses three alternating field colors, two lines and six columns per
hexagon, with colored atom dots. An atom count larger than four is displayed
as a dot and a number. The largest board has 15 hexagon rows (30 terminal
lines, at most 90 columns), plus the status and input lines.

Type a field coordinate such as `d1` or `A4`; letters are diagonal axial
columns and numbers are horizontal rows. For example, on a radius-3 board,
the top row is d1–g1, the central row is a4–g4, and the bottom row is a7–d7.
Original numeric field IDs still work. Enter `?` for legal fields or `q`
to quit. EOF also ends play.

Use `--plain`, set `NO_COLOR`, or redirect output for the original
uncolored numeric board: `12:2/3` means field 12, player 2, three atoms.
This is also useful with narrow terminals or fonts that render Unicode
geometric symbols at double width.

Actual moves, whether chosen by a human or by the computer, use the rules
engine's original FIFO explosion trace. Each explosion is shown separately.
The original terminal snapshot is preserved, including a potentially unstable
field when the game ends. Computer search uses the engine's fast batched
successor evaluation instead. `--delay-ms 0` removes pauses;
`--no-animate` skips the intermediate board frames; the numeric view
still lists each ordered explosion. In the color view each FIFO explosion
updates the same board in place. Redirected output defaults to zero delay,
without terminal-clearing escape sequences.

The game needs no mouse. For deterministic scripted games, pipe newline-separated
coordinates or legacy field IDs (and optionally a final `q`) to the binary.
