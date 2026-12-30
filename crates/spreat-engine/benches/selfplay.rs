//! Deterministic paired-seat trials; not a claim of optimal play.
use spreat_engine::{Board, Difficulty, Position, choose_move};
use std::{sync::Arc, time::Instant};

#[derive(Clone, Copy, Debug)]
enum Opponent {
    Random,
    Weak,
    Medium,
    Strong,
}
fn move_for(p: &Position, kind: Opponent, rng: &mut u64) -> (usize, u64, u8) {
    let difficulty = match kind {
        Opponent::Random => {
            let legal = p.legal_moves().collect::<Vec<_>>();
            *rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            return (legal[(*rng >> 32) as usize % legal.len()], 0, 0);
        }
        Opponent::Weak => Difficulty::Weak,
        Opponent::Medium => Difficulty::Medium,
        Opponent::Strong => Difficulty::Strong,
    };
    let r = choose_move(p, difficulty.limits()).unwrap().unwrap();
    (r.field, r.evaluated, r.completed_depth)
}
fn trial(radius: u8, pairs: usize, challenger: Opponent, opponent: Opponent, varied: bool) {
    let b = Board::new(radius).unwrap();
    let (mut wins, mut moves, mut evaluations, mut depth) = (0, 0, 0, 0);
    let now = Instant::now();
    for i in 0..pairs {
        let mut opening_rng = 0xBEEFu64 + 7919 * i as u64;
        let mut opening = Position::new(Arc::clone(&b), 2).unwrap();
        if varied {
            for _ in 0..(4 + i % 9) {
                let (v, _, _) = move_for(&opening, Opponent::Random, &mut opening_rng);
                let next = opening.play(v).unwrap();
                if next.winner().is_some() {
                    break;
                }
                opening = next;
            }
        }
        for seat in 0..2 {
            let mut rng = 0x5EED_u64 + 7919 * i as u64;
            let mut p = opening.clone();
            let kinds = if seat == 0 {
                [challenger, opponent]
            } else {
                [opponent, challenger]
            };
            while p.winner().is_none() {
                let player = p.current_player() as usize;
                let (field, n, d) = move_for(&p, kinds[player], &mut rng);
                if player == seat {
                    moves += 1;
                    evaluations += n;
                    depth += u64::from(d);
                }
                p = p.play(field).unwrap();
                assert!(p.move_count() <= b.stable_capacity() + 1);
            }
            if p.winner() == Some(seat as u8) {
                wins += 1;
            }
        }
    }
    println!(
        "radius {radius}, varied openings={varied}, {challenger:?} vs {opponent:?}: {wins}/{} wins, mean depth {:.2}, {:.0} candidate evaluations/AI move; {:.2}s",
        pairs * 2,
        depth as f64 / moves as f64,
        evaluations as f64 / moves as f64,
        now.elapsed().as_secs_f64()
    );
}
fn main() {
    for radius in [3, 5, 7] {
        trial(radius, 16, Opponent::Weak, Opponent::Random, false);
    }
    trial(3, 16, Opponent::Medium, Opponent::Weak, true);
    trial(5, 8, Opponent::Medium, Opponent::Weak, true);
    trial(3, 8, Opponent::Strong, Opponent::Medium, true);
}
