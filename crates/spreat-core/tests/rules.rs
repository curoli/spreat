use spreat_core::{Board, Cell, Error, MAX_PLAYERS, MAX_RADIUS, Outcome, Position};
use std::sync::Arc;

fn assert_same_search(actual: &Position, outcome: &Outcome) {
    match (actual.winner(), outcome) {
        (Some(p), Outcome::Win(w)) => assert_eq!(p, *w),
        (None, Outcome::Ongoing(p)) => assert_eq!(actual, p),
        other => panic!("inconsistent outcomes: {other:?}"),
    }
}

#[test]
fn geometry_and_ids_match_hex_board() {
    for radius in 1..=MAX_RADIUS {
        let b = Board::new(radius).unwrap();
        let r = usize::from(radius);
        assert_eq!(b.len(), 3 * r * (r + 1) + 1);
        assert_eq!(
            b.stable_capacity() as usize,
            2 * (9 * r * r + 3 * r) - b.len()
        );
        let mut last = None;
        for v in 0..b.len() {
            let xy = b.coordinates(v).unwrap();
            assert!(last.is_none_or(|p| p < xy));
            last = Some(xy);
            let ns = b.neighbors(v).unwrap();
            assert!((3..=6).contains(&ns.len()));
            assert!(ns.windows(2).all(|p| p[0] < p[1]));
            for &u in ns {
                assert!(b.neighbors(u).unwrap().contains(&v));
                let (x, y) = b.coordinates(v).unwrap();
                let (a, c) = b.coordinates(u).unwrap();
                let dx = i16::from(x) - i16::from(a);
                let dy = i16::from(y) - i16::from(c);
                assert!(dx.abs() <= 1 && dy.abs() <= 1 && (dx + dy).abs() <= 1);
            }
        }
    }
}

#[test]
fn rules_and_opening_guard() {
    let board = Board::new(3).unwrap();
    let state = Position::new(Arc::clone(&board), 3).unwrap();
    assert_eq!(state.legal_moves().count(), board.len());
    let p = state.play(0).unwrap();
    assert_eq!(p.cells()[0], Cell::occupied(1, 0));
    assert_eq!(p.current_player(), 1);
    assert_eq!(p.winner(), None);
    assert_eq!(p.is_eliminated(2), Some(false));
    assert_eq!(p.play(0), Err(Error::OpposingField(0)));
    assert_eq!(p.play(board.len()), Err(Error::Field(board.len())));
    let p = p.play(1).unwrap().play(2).unwrap();
    assert_eq!(p.current_player(), 0);
    assert_eq!(p.move_count(), 3);
    assert_eq!(p.atom_total(0), Some(1));
}

#[test]
fn exact_terminal_diagram_stops_before_pending_explosion() {
    let b = Board::new(3).unwrap();
    let mut p = Position::new(b, 2).unwrap();
    for field in [0, 1, 36, 1, 0, 1] {
        p = p.play(field).unwrap();
    }
    let trace = p.play_with_trace(0).unwrap();
    assert_eq!(trace.explosions, vec![0]);
    assert_eq!(trace.position.winner(), Some(0));
    assert_eq!(trace.position.cells()[1], Cell::occupied(4, 0));
    assert_eq!(trace.position.move_count(), 7);
    assert_eq!(trace.position.play(0), Err(Error::GameOver));
    assert_eq!(trace.position.evaluate_all().moves.len(), 0);
    assert_eq!(p.evaluate(0), Ok(Outcome::Win(0)));
    assert_same_search(
        &trace.position,
        &p.evaluate_all()
            .moves
            .into_iter()
            .find(|(i, _)| *i == 0)
            .unwrap()
            .1,
    );
}

#[test]
fn shared_critical_wave_can_cross_ownership_boundaries() {
    let b = Board::new(3).unwrap();
    let mut cells = vec![Cell::default(); b.len()];
    let a = 0;
    let mid = 1;
    let end = 2;
    for (v, owner) in [(a, 0), (mid, 1), (end, 0)] {
        cells[v] = Cell::occupied(b.degree(v).unwrap() - 1, owner);
    }
    cells[b.len() - 1] = Cell::occupied(1, 1);
    let p = Position::from_stable_cells(b, 2, 0, cells).unwrap();
    let all = p.evaluate_all();
    assert_eq!(all.stats.critical_candidates, 2);
    assert_eq!(all.stats.first_waves, 1);
    assert_eq!(all.stats.reused_first_waves, 1);
    assert_eq!(all.moves.len(), p.legal_moves().count());
    for (v, outcome) in &all.moves {
        assert_same_search(&p.play(*v).unwrap(), outcome);
        assert_eq!(&p.evaluate(*v).unwrap(), outcome);
    }
}

#[test]
fn dense_board_has_exact_winner_without_limit() {
    let b = Board::new(MAX_RADIUS).unwrap();
    let mut cells = (0..b.len())
        .map(|v| Cell::occupied(b.degree(v).unwrap() - 1, 0))
        .collect::<Vec<_>>();
    cells[b.len() - 1].owner = Some(1);
    let p = Position::from_stable_cells(Arc::clone(&b), 2, 0, cells).unwrap();
    assert_eq!(p.move_count(), b.stable_capacity());
    let all = p.evaluate_all();
    assert_eq!(all.stats.first_waves, 1);
    assert_eq!(all.stats.reused_first_waves, b.len() - 2);
    for (v, o) in all.moves {
        assert_eq!(o, Outcome::Win(0));
        let next = p.play(v).unwrap();
        assert_eq!(next.winner(), Some(0));
        assert_eq!(next.move_count(), b.stable_capacity() + 1);
    }
}

#[test]
fn imports_reject_invalid_geometry_or_diagrams() {
    assert_eq!(Board::new(0), Err(Error::BoardRadius(0)));
    assert_eq!(
        Board::new(MAX_RADIUS + 1),
        Err(Error::BoardRadius(MAX_RADIUS + 1))
    );
    let b = Board::new(3).unwrap();
    assert_eq!(
        Position::new(Arc::clone(&b), MAX_PLAYERS + 1),
        Err(Error::PlayerCount(MAX_PLAYERS + 1))
    );
    assert_eq!(
        Position::from_stable_cells(Arc::clone(&b), 2, 0, vec![]),
        Err(Error::CellCount {
            expected: b.len(),
            actual: 0
        })
    );
    let mut cells = vec![Cell::default(); b.len()];
    cells[0] = Cell {
        atoms: 1,
        owner: None,
    };
    assert_eq!(
        Position::from_stable_cells(Arc::clone(&b), 2, 1, cells.clone()),
        Err(Error::InvalidCell(0))
    );
    cells[0] = Cell::occupied(b.degree(0).unwrap(), 0);
    assert_eq!(
        Position::from_stable_cells(Arc::clone(&b), 2, 0, cells),
        Err(Error::UnstableCell(0))
    );
    assert_eq!(
        Position::from_stable_cells(Arc::clone(&b), 2, 1, vec![Cell::default(); b.len()]),
        Err(Error::InvalidTurn)
    );
}

fn next_random(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
    *seed >> 32
}

#[test]
fn deterministic_reachable_multi_player_games_agree() {
    let mut seed = 0x5eed;
    let mut comparisons = 0;
    let mut wins = 0;
    let mut shared = 0;
    for radius in [1, 2, 3, 5, 7] {
        let b = Board::new(radius).unwrap();
        for n in [2, 3, 6] {
            for _game in 0..4 {
                let mut p = Position::new(Arc::clone(&b), n).unwrap();
                while p.winner().is_none() {
                    let legal = p.legal_moves().collect::<Vec<_>>();
                    assert!(!legal.is_empty());
                    if p.move_count() % 7 == 0 {
                        let all = p.evaluate_all();
                        assert_eq!(all.stats.candidates, legal.len());
                        assert_eq!(
                            all.stats.first_waves + all.stats.reused_first_waves,
                            all.stats.critical_candidates
                        );
                        assert_eq!(all.moves.iter().map(|(v, _)| *v).collect::<Vec<_>>(), legal);
                        shared += all.stats.reused_first_waves;
                        for (v, outcome) in all.moves {
                            let exact = p.play(v).unwrap();
                            assert_same_search(&exact, &outcome);
                            assert_eq!(p.evaluate(v).unwrap(), outcome);
                            assert_eq!(
                                exact
                                    .cells()
                                    .iter()
                                    .map(|c| u32::from(c.atoms))
                                    .sum::<u32>(),
                                exact.move_count()
                            );
                            for player in 0..n {
                                assert_eq!(
                                    exact.atom_total(player),
                                    Some(
                                        exact
                                            .cells()
                                            .iter()
                                            .filter(|c| c.owner == Some(player))
                                            .map(|c| u32::from(c.atoms))
                                            .sum()
                                    )
                                );
                            }
                            if exact.winner().is_none() {
                                assert!(
                                    exact
                                        .cells()
                                        .iter()
                                        .enumerate()
                                        .all(|(i, c)| c.atoms < b.degree(i).unwrap())
                                );
                            } else {
                                wins += 1;
                            }
                            comparisons += 1;
                        }
                    }
                    p = p
                        .play(legal[next_random(&mut seed) as usize % legal.len()])
                        .unwrap();
                    assert!(p.move_count() <= b.stable_capacity() + 1);
                }
            }
        }
    }
    assert!(comparisons > 20_000 && wins > 0 && shared > 0);
    eprintln!("{comparisons} exact comparisons; {wins} wins; {shared} reused waves");
}

#[test]
fn legitimate_long_cascade_is_not_cut_off_at_700() {
    // A stable synthetic radius-seven diagram, intentionally not asserted
    // reachable from an empty board. On this diagram the old browser's
    // administrative cap interrupts a still-active cascade.
    let raw = include_str!("../../../test/fixtures/long-cascade.txt");
    let mut nums = raw.split_whitespace().map(|n| n.parse::<u16>().unwrap());
    let root = usize::from(nums.next().unwrap());
    let enemy = usize::from(nums.next().unwrap());
    let b = Board::new(7).unwrap();
    let cells = nums
        .enumerate()
        .map(|(v, n)| Cell::occupied(n, if v == enemy { 1 } else { 0 }))
        .collect();
    let p = Position::from_stable_cells(b, 2, 0, cells).unwrap();
    let trace = p.play_with_trace(root).unwrap();
    assert_eq!(trace.explosions.len(), 844);
    assert_eq!(trace.position.winner(), Some(0));
    assert_eq!(p.evaluate(root), Ok(Outcome::Win(0)));
    let grouped = p
        .evaluate_all()
        .moves
        .into_iter()
        .find(|(v, _)| *v == root)
        .unwrap()
        .1;
    assert_eq!(grouped, Outcome::Win(0));
}
