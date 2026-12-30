use spreat_core::{MAX_PLAYERS, PlayerId, Position};

pub(crate) const WIN: i32 = 1_000_000;
pub(crate) type Scores = [i32; MAX_PLAYERS as usize];

pub(crate) fn terminal(winner: PlayerId, ply: u8) -> Scores {
    let mut scores = [-WIN + i32::from(ply); MAX_PLAYERS as usize];
    scores[winner as usize] = WIN - i32::from(ply);
    scores
}

/// Material, progress towards criticality, and local vulnerability.
/// A critical enemy neighbour can capture all atoms on the adjacent field.
/// The next player poses the most immediate threat. All terms are small
/// relative to a proven terminal result, and we never call this a proof of
/// long-term optimal play.
pub(crate) fn evaluate(p: &Position) -> Scores {
    let mut raw = [0; MAX_PLAYERS as usize];
    for player in 0..p.player_count() {
        raw[player as usize] = 100 * p.atom_total(player).unwrap_or(0) as i32;
    }
    let board = p.board();
    let cells = p.cells();
    for (v, c) in cells.iter().enumerate() {
        let Some(owner) = c.owner else { continue };
        let degree = board.degree(v).expect("position geometry");
        let margin = degree - c.atoms;
        raw[owner as usize] += 12
            + 9 * i32::from(6 - degree)
            + if margin == 1 {
                50
            } else if margin == 2 {
                14
            } else {
                0
            };
        let mut danger = 0;
        for &u in board.neighbors(v).expect("position geometry") {
            let neighbor = cells[u];
            if let Some(other) = neighbor.owner {
                if other == owner {
                    if margin == 1 && neighbor.atoms + 1 == board.degree(u).unwrap() {
                        raw[owner as usize] += 8;
                    }
                } else {
                    if margin == 1 {
                        raw[owner as usize] += 18 + i32::from(neighbor.atoms) * 7;
                    }
                    if neighbor.atoms + 1 == board.degree(u).unwrap() {
                        danger = danger.max(if other == p.current_player() { 45 } else { 22 });
                    }
                }
            }
        }
        raw[owner as usize] -= danger * i32::from(c.atoms);
    }
    let mut scores = [0; MAX_PLAYERS as usize];
    for player in 0..p.player_count() {
        if p.is_eliminated(player) == Some(true) {
            scores[player as usize] = -WIN / 2;
            continue;
        }
        if p.player_count() == 2 {
            scores[player as usize] = raw[player as usize] - raw[(1 - player) as usize];
        } else {
            // Max-n compares each player's own advantage against their
            // strongest remaining rival. A leader is a greater threat than
            // an already eliminated participant.
            let strongest = (0..p.player_count())
                .filter(|&q| q != player && p.is_eliminated(q) != Some(true))
                .map(|q| raw[q as usize])
                .max()
                .unwrap_or(0);
            scores[player as usize] = raw[player as usize] - strongest / 2;
        }
    }
    scores
}
