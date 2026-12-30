# spreat-engine

A deterministic, budgeted computer player for [Spreat](https://github.com/curoli/spreat), a hexagonal chain-reaction board game. It uses the pure Rust `spreat-core` library; all actual moves retain the ordered FIFO explosion trace, whereas search evaluates shared abelian waves.

```rust
use spreat_engine::{Board, Difficulty, Position, choose_move};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let board = Board::new(5)?;
    let game = Position::new(board, 2)?;
    let choice = choose_move(&game, Difficulty::Medium.limits())?.unwrap();
    let trace = game.play_with_trace(choice.field)?;
    println!("Move {}: {} explosions", trace.target, trace.explosions.len());
    Ok(())
}
```

Search uses iterative deepening, alpha-beta minimax for two players and Max-n for three to six players. It ranks moves using material, critical cells, connectivity and immediate vulnerability, checks exact terminal outcomes, and caches position/depth keys. A work budget counts generated candidate outcomes; only the last complete search depth is used. Deterministic weak, medium and strong presets provide different budgets and lookahead, not a guarantee of an optimal move.

Use `cargo bench -p spreat-engine --bench selfplay` in the repository to reproduce paired-seat strength trials with seeded random opponents and varied openings. The results are empirical and depend on the sampled positions.

MIT.
