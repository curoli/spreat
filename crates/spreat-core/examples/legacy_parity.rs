//! Internal line-oriented differential test harness for test/check-rust-parity.js.
//! Not an application CLI. No additional serialization dependency is required.
use spreat_core::{Board, Cell, Outcome, Position};
use std::io::{self, BufRead};

fn diagram(p: &Position) -> String {
    p.cells()
        .iter()
        .map(|c| match c.owner {
            Some(id) => format!("{}:{id}", c.atoms),
            None => "0:-".into(),
        })
        .collect::<Vec<_>>()
        .join(",")
}
fn parse_cells(s: &str) -> Vec<Cell> {
    s.split(',')
        .map(|cell| {
            let (atoms, owner) = cell.split_once(':').unwrap();
            let atoms = atoms.parse().unwrap();
            if owner == "-" {
                Cell::default()
            } else {
                Cell::occupied(atoms, owner.parse().unwrap())
            }
        })
        .collect()
}
fn main() {
    let mut cases = 0;
    let mut positions = 0;
    let mut cached: Option<(Position, std::collections::BTreeMap<usize, Outcome>)> = None;
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let fields = line.split('\t').collect::<Vec<_>>();
        let [
            radius,
            players,
            current,
            initial,
            target,
            expected_winner,
            expected_next,
            expected_diagram,
            expected_trace,
        ] = fields.as_slice()
        else {
            panic!("bad fixture {cases}")
        };
        let b = Board::new(radius.parse().unwrap()).unwrap();
        let p = Position::from_stable_cells(
            b,
            players.parse().unwrap(),
            current.parse().unwrap(),
            parse_cells(initial),
        )
        .unwrap();
        let v = target.parse().unwrap();
        let exact = p.play_with_trace(v).unwrap();
        let winner = exact
            .position
            .winner()
            .map(|n| n.to_string())
            .unwrap_or_else(|| "-".into());
        assert_eq!(&winner, expected_winner, "winner, fixture {cases}");
        assert_eq!(
            &exact.position.current_player().to_string(),
            expected_next,
            "next player, fixture {cases}"
        );
        assert_eq!(
            &diagram(&exact.position),
            expected_diagram,
            "FIFO final diagram, fixture {cases}"
        );
        assert_eq!(
            &exact
                .explosions
                .iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(","),
            expected_trace,
            "FIFO trace, fixture {cases}"
        );
        if cached.as_ref().is_none_or(|(last, _)| last != &p) {
            let outcomes = p.evaluate_all().moves.into_iter().collect();
            cached = Some((p.clone(), outcomes));
            positions += 1;
        }
        let all = &cached.as_ref().unwrap().1;
        let expected = match exact.position.winner() {
            Some(winner) => Outcome::Win(winner),
            None => Outcome::Ongoing(exact.position),
        };
        assert_eq!(
            all.get(&v),
            Some(&expected),
            "grouped successor, fixture {cases}"
        );
        assert_eq!(
            p.evaluate(v).unwrap(),
            expected,
            "single-wave successor, fixture {cases}"
        );
        cases += 1;
    }
    assert!(cases > 0);
    println!(
        "Verified {cases} actual JS FIFO move traces and search outcomes across {positions} positions."
    );
}
