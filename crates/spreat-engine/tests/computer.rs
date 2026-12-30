use spreat_engine::{Board, Difficulty, Position, SearchError, SearchLimits, choose_move};
use std::sync::Arc;

#[test]
fn immediate_win_is_chosen_and_real_move_uses_fifo() {
    let board = Board::new(3).unwrap();
    let mut p = Position::new(board, 2).unwrap();
    for field in [0, 1, 36, 1, 0, 1] {
        p = p.play(field).unwrap();
    }
    for level in [Difficulty::Weak, Difficulty::Medium, Difficulty::Strong] {
        let r = choose_move(&p, level.limits()).unwrap().unwrap();
        assert_eq!(r.completed_depth, 1);
        assert!(p.can_play(r.field));
        let trace = p.play_with_trace(r.field).unwrap();
        assert_eq!(trace.position.winner(), Some(0));
        assert_eq!(choose_move(&trace.position, level.limits()), Ok(None));
    }
}

#[test]
fn deterministic_budget_and_depth() {
    let p = Position::new(Board::new(3).unwrap(), 2).unwrap();
    let required = p.legal_moves().count() as u64;
    assert_eq!(
        choose_move(
            &p,
            SearchLimits {
                max_depth: 0,
                node_budget: 100
            }
        ),
        Err(SearchError::InvalidDepth)
    );
    assert_eq!(
        choose_move(
            &p,
            SearchLimits {
                max_depth: 13,
                node_budget: 100
            }
        ),
        Err(SearchError::InvalidDepth)
    );
    assert_eq!(
        choose_move(
            &p,
            SearchLimits {
                max_depth: 4,
                node_budget: required - 1
            }
        ),
        Err(SearchError::InsufficientBudget { required })
    );
    let limited = SearchLimits {
        max_depth: 5,
        node_budget: required,
    };
    let one = choose_move(&p, limited).unwrap().unwrap();
    assert_eq!(one.completed_depth, 1);
    assert_eq!(one.evaluated, required);
    assert_eq!(choose_move(&p, limited).unwrap(), Some(one.clone()));
    assert!(p.can_play(one.field));
    let medium = choose_move(&p, Difficulty::Medium.limits())
        .unwrap()
        .unwrap();
    assert!(medium.completed_depth >= 2);
    assert!(medium.evaluated <= Difficulty::Medium.limits().node_budget);
}

#[test]
fn multiple_players_can_complete_games_with_bounded_ai() {
    let b = Board::new(2).unwrap();
    for n in [2, 3, 4, 5, 6] {
        let mut p = Position::new(Arc::clone(&b), n).unwrap();
        while p.winner().is_none() {
            let limits = SearchLimits {
                max_depth: 3,
                node_budget: 1_200,
            };
            let r = choose_move(&p, limits).unwrap().unwrap();
            assert!(r.evaluated <= limits.node_budget);
            assert!(p.can_play(r.field));
            p = p.play(r.field).unwrap();
            assert!(p.move_count() <= b.stable_capacity() + 1);
        }
    }
}
