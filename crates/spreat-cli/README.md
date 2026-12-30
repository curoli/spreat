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
and weak, medium or strong computer opponents). Each hex is numbered and
shows its owner and atom count, e.g. `12:2/3` means field 12, player 2,
three atoms. Type the number to play; enter `?` for legal fields or `q` to
end the game. EOF also ends play.

Actual moves, whether chosen by a human or by the computer, use the rules
engine's original FIFO explosion trace. Each explosion is shown separately.
The original terminal snapshot is preserved, including a potentially unstable
field when the game ends. Computer search uses the engine's fast batched
successor evaluation instead. `--delay-ms 0` removes pauses;
`--no-animate` prints the ordered explosion events and final boards without
intermediate frames. Redirected output defaults to zero delay, without
terminal-clearing escape sequences.

The field labels make the game playable without color or mouse support;
larger boards benefit from a wide terminal. For deterministic scripted games,
pipe newline-separated field IDs (and optionally a final `q`) to the binary.
