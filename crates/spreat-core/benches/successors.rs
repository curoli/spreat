//! Reproducible, dependency-free release microbenchmark using reachable games.
use spreat_core::{Board, Outcome, Position};
use std::{hint::black_box, sync::Arc, time::Instant};

fn corpus() -> Vec<Position> {
    let mut states = Vec::new();
    let mut seed = 20261230_u64;
    for size in [3, 5, 7] {
        let board = Board::new(size).unwrap();
        for players in [2, 3, 6] {
            for _ in 0..4 {
                let mut p = Position::new(Arc::clone(&board), players).unwrap();
                while p.winner().is_none() {
                    if p.move_count() % 11 == 0 {
                        states.push(p.clone());
                    }
                    let legal = p.legal_moves().collect::<Vec<_>>();
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    p = p.play(legal[(seed >> 32) as usize % legal.len()]).unwrap();
                }
            }
        }
    }
    states
}
fn run(label: &str, states: &[Position]) {
    let (mut candidates, mut crit, mut shared) = (0, 0, 0);
    for p in states {
        let s = p.evaluate_all().stats;
        candidates += s.candidates;
        crit += s.critical_candidates;
        shared += s.reused_first_waves;
    }
    println!(
        "{label}: {} positions, {candidates} legal moves, {crit} critical candidates, {shared} shared first waves",
        states.len()
    );
    let repeats = 5;
    let mut times = [Vec::new(), Vec::new(), Vec::new()];
    let methods = ["FIFO (all outcomes)", "single waves", "grouped waves"];
    for sample in 0..7 {
        for offset in 0..3 {
            let method = (offset + sample) % 3;
            let now = Instant::now();
            let mut checksum = 0u64;
            for _ in 0..repeats {
                for p in states {
                    let outcomes: Vec<_> = match method {
                        0 => p
                            .legal_moves()
                            .map(|v| {
                                let s = p.play(v).unwrap();
                                (
                                    v,
                                    match s.winner() {
                                        Some(w) => Outcome::Win(w),
                                        None => Outcome::Ongoing(s),
                                    },
                                )
                            })
                            .collect(),
                        1 => p
                            .legal_moves()
                            .map(|v| (v, p.evaluate(v).unwrap()))
                            .collect(),
                        _ => p.evaluate_all().moves,
                    };
                    let outcomes = black_box(outcomes);
                    checksum += outcomes
                        .iter()
                        .filter(|(_, o)| matches!(o, Outcome::Win(_)))
                        .count() as u64;
                }
            }
            black_box(checksum);
            times[method].push(now.elapsed().as_secs_f64());
        }
    }
    for (method, t) in methods.iter().zip(times.iter_mut()) {
        t.sort_by(f64::total_cmp);
        let median = t[t.len() / 2];
        println!(
            "  {method}: {:.2} ms, {:.0} moves/s",
            median * 1000.,
            (candidates * repeats) as f64 / median
        );
    }
}
fn main() {
    let all = corpus();
    let shared = all
        .iter()
        .filter(|p| p.evaluate_all().stats.reused_first_waves > 0)
        .cloned()
        .collect::<Vec<_>>();
    run("All reachable sampled positions", &all);
    run("Reachable positions with shared waves", &shared);
    // Deliberately artificial stress case; do not mix with the reachable corpus.
    let board = Board::new(7).unwrap();
    let mut cells = (0..board.len())
        .map(|v| spreat_core::Cell::occupied(board.degree(v).unwrap() - 1, 0))
        .collect::<Vec<_>>();
    cells[board.len() - 1].owner = Some(1);
    let p = Position::from_stable_cells(board, 2, 0, cells).unwrap();
    run("Saturated radius-7 stress case", &vec![p; 64]);
}
