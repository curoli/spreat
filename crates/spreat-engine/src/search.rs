use crate::score::{Scores, WIN, evaluate, terminal};
use spreat_core::{FieldId, Outcome, PlayerId, Position};
use std::{collections::HashMap, error, fmt};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Weak,
    Medium,
    Strong,
}
impl Difficulty {
    pub fn limits(self) -> SearchLimits {
        match self {
            Self::Weak => SearchLimits {
                max_depth: 1,
                node_budget: 500,
            },
            Self::Medium => SearchLimits {
                max_depth: 3,
                node_budget: 20_000,
            },
            Self::Strong => SearchLimits {
                max_depth: 6,
                node_budget: 150_000,
            },
        }
    }
}

/// A deterministic work budget: count each generated candidate outcome,
/// including those discarded by alpha-beta pruning. At least one full root
/// sweep is required. No wall-clock speed is promised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchLimits {
    pub max_depth: u8,
    pub node_budget: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchResult {
    pub field: FieldId,
    pub score: i32,
    pub completed_depth: u8,
    pub evaluated: u64,
    pub transposition_hits: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchError {
    InvalidDepth,
    InsufficientBudget { required: u64 },
}
impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDepth => write!(f, "search depth must be between 1 and 12"),
            Self::InsufficientBudget { required } => {
                write!(f, "root sweep requires at least {required} evaluations")
            }
        }
    }
}
impl error::Error for SearchError {}

/// Exact compact key, not an unchecked hash. Board geometry is a function of
/// radius; stable cell counts fit a byte, and atom conservation determines ply.
/// The HashMap compares the keys for equality even if hashes collide.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Key {
    radius: u8,
    players: u8,
    current: PlayerId,
    depth: u8,
    cells: Vec<u8>,
}
impl Key {
    fn new(position: &Position, depth: u8) -> Self {
        Self {
            radius: position.board().radius(),
            players: position.player_count(),
            current: position.current_player(),
            depth,
            cells: position
                .cells()
                .iter()
                .map(|c| ((c.owner.map_or(0, |p| p + 1)) << 3) | (c.atoms as u8))
                .collect(),
        }
    }
}

#[derive(Clone, Copy)]
enum Bound {
    Exact,
    Lower,
    Upper,
}
#[derive(Clone, Copy)]
struct Entry {
    scores: Scores,
    bound: Bound,
}
const MAX_CACHE: usize = 32_768;

struct Context {
    budget: u64,
    evaluated: u64,
    hits: u64,
    root: PlayerId,
    cache: HashMap<Key, Entry>,
}

struct Candidate {
    field: FieldId,
    outcome: Outcome,
    scores: Scores,
}

#[derive(Debug)]
struct BudgetExhausted;
type Work<T> = Result<T, BudgetExhausted>;

impl Context {
    fn expand(&mut self, p: &Position, ply: u8) -> Work<Vec<Candidate>> {
        let required = p.legal_moves().count() as u64;
        if required > self.budget - self.evaluated {
            return Err(BudgetExhausted);
        }
        self.evaluated += required;
        let mut moves = p
            .evaluate_all()
            .moves
            .into_iter()
            .map(|(field, outcome)| {
                let scores = match &outcome {
                    Outcome::Win(w) => terminal(*w, ply),
                    Outcome::Ongoing(next) => evaluate(next),
                };
                Candidate {
                    field,
                    outcome,
                    scores,
                }
            })
            .collect::<Vec<_>>();
        let current = p.current_player() as usize;
        moves.sort_unstable_by(|a, b| {
            b.scores[current]
                .cmp(&a.scores[current])
                .then(a.field.cmp(&b.field))
        });
        Ok(moves)
    }
    fn save(&mut self, key: Key, entry: Entry) {
        if self.cache.len() < MAX_CACHE {
            self.cache.insert(key, entry);
        }
    }

    fn two_player(
        &mut self,
        p: &Position,
        depth: u8,
        ply: u8,
        mut alpha: i32,
        mut beta: i32,
    ) -> Work<i32> {
        if depth == 0 {
            return Ok(evaluate(p)[self.root as usize]);
        }
        let key = Key::new(p, depth);
        let (original_alpha, original_beta) = (alpha, beta);
        if let Some(entry) = self.cache.get(&key).copied() {
            self.hits += 1;
            let v = entry.scores[self.root as usize];
            match entry.bound {
                Bound::Exact => return Ok(v),
                Bound::Lower => alpha = alpha.max(v),
                Bound::Upper => beta = beta.min(v),
            }
            if alpha >= beta {
                return Ok(v);
            }
        }
        let maximizing = p.current_player() == self.root;
        let mut best = if maximizing { -WIN - 1 } else { WIN + 1 };
        for candidate in self.expand(p, ply + 1)? {
            let score = match candidate.outcome {
                Outcome::Win(_) => candidate.scores[self.root as usize],
                Outcome::Ongoing(next) if depth > 1 => {
                    self.two_player(&next, depth - 1, ply + 1, alpha, beta)?
                }
                Outcome::Ongoing(_) => candidate.scores[self.root as usize],
            };
            if maximizing {
                best = best.max(score);
                alpha = alpha.max(best);
            } else {
                best = best.min(score);
                beta = beta.min(best);
            }
            if alpha >= beta {
                break;
            }
        }
        let bound = if best <= original_alpha {
            Bound::Upper
        } else if best >= original_beta {
            Bound::Lower
        } else {
            Bound::Exact
        };
        let mut scores = [0; spreat_core::MAX_PLAYERS as usize];
        scores[self.root as usize] = best;
        self.save(key, Entry { scores, bound });
        Ok(best)
    }

    fn multiplayer(&mut self, p: &Position, depth: u8, ply: u8) -> Work<Scores> {
        if depth == 0 {
            return Ok(evaluate(p));
        }
        let key = Key::new(p, depth);
        if let Some(entry) = self.cache.get(&key) {
            self.hits += 1;
            return Ok(entry.scores);
        }
        let current = p.current_player() as usize;
        let mut best = None::<(FieldId, Scores)>;
        for candidate in self.expand(p, ply + 1)? {
            let scores = match candidate.outcome {
                Outcome::Win(_) => candidate.scores,
                Outcome::Ongoing(next) if depth > 1 => {
                    self.multiplayer(&next, depth - 1, ply + 1)?
                }
                Outcome::Ongoing(_) => candidate.scores,
            };
            if best.is_none_or(|(field, previous)| {
                scores[current] > previous[current]
                    || (scores[current] == previous[current] && candidate.field < field)
            }) {
                best = Some((candidate.field, scores));
            }
        }
        let scores = best.expect("nonterminal state has a move").1;
        self.save(
            key,
            Entry {
                scores,
                bound: Bound::Exact,
            },
        );
        Ok(scores)
    }
}

/// Deterministic iterative deepening. Two players use alpha-beta minimax;
/// three to six use Max-n (each participant pursues their own score). Only
/// completed depths can replace the result; an interrupted iteration never
/// fabricates a terminal board or a completed answer.
pub fn choose_move(
    position: &Position,
    limits: SearchLimits,
) -> Result<Option<SearchResult>, SearchError> {
    if !(1..=12).contains(&limits.max_depth) {
        return Err(SearchError::InvalidDepth);
    }
    if position.winner().is_some() {
        return Ok(None);
    }
    let count = position.legal_moves().count() as u64;
    if count == 0 {
        return Ok(None);
    }
    if limits.node_budget < count {
        return Err(SearchError::InsufficientBudget { required: count });
    }
    let mut ctx = Context {
        budget: limits.node_budget,
        evaluated: 0,
        hits: 0,
        root: position.current_player(),
        cache: HashMap::new(),
    };
    let root = ctx.root as usize;
    let mut candidates = ctx.expand(position, 1).expect("root budget checked");
    let mut best_field = candidates[0].field;
    let mut best_score = candidates[0].scores[root];
    let mut completed_depth = 1;
    if best_score < WIN - 1 {
        for depth in 2..=limits.max_depth {
            // Principal variation first; use stable static move order for
            // the rest, with deterministic field-ID tiebreaks.
            candidates.sort_unstable_by(|a, b| {
                (b.field == best_field)
                    .cmp(&(a.field == best_field))
                    .then(b.scores[root].cmp(&a.scores[root]))
                    .then(a.field.cmp(&b.field))
            });
            let mut next_best = None::<(FieldId, i32)>;
            let mut aborted = false;
            for c in &candidates {
                // All root moves have already been generated and scored.
                let value = match &c.outcome {
                    Outcome::Win(_) => Ok(c.scores[root]),
                    Outcome::Ongoing(p) if position.player_count() == 2 => {
                        let alpha = next_best.map_or(-WIN - 1, |(_, n)| n);
                        ctx.two_player(p, depth - 1, 1, alpha, WIN + 1)
                    }
                    Outcome::Ongoing(p) => ctx.multiplayer(p, depth - 1, 1).map(|s| s[root]),
                };
                match value {
                    Err(_) => {
                        aborted = true;
                        break;
                    }
                    Ok(score) => {
                        // At equal alpha a pruned child is only an upper
                        // bound, not an exact tie. Retain the incumbent.
                        if next_best.is_none_or(|(_, s)| score > s) {
                            next_best = Some((c.field, score));
                        }
                    }
                }
            }
            if aborted {
                break;
            }
            let (field, score) = next_best.expect("at least one root candidate");
            best_field = field;
            best_score = score;
            completed_depth = depth;
            if best_score >= WIN - i32::from(depth) {
                break;
            }
        }
    }
    Ok(Some(SearchResult {
        field: best_field,
        score: best_score,
        completed_depth,
        evaluated: ctx.evaluated,
        transposition_hits: ctx.hits,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use spreat_core::Board;
    use std::sync::Arc;

    // Unpruned reference uses the authoritative FIFO diagrams, not optimized
    // search. Max-n ties choose the lower ID inside every subtree.
    fn oracle(p: &Position, depth: u8, ply: u8) -> Scores {
        if depth == 0 {
            return evaluate(p);
        }
        let current = p.current_player() as usize;
        let mut best = None::<(FieldId, Scores)>;
        for field in p.legal_moves() {
            let next = p.play(field).unwrap();
            let scores = match next.winner() {
                Some(w) => terminal(w, ply + 1),
                None => oracle(&next, depth - 1, ply + 1),
            };
            // Both strategies maximize the current player's value. For two
            // players our utility vector is zero-sum, equivalent to minimax.
            if best.is_none_or(|(id, s)| {
                scores[current] > s[current] || (scores[current] == s[current] && field < id)
            }) {
                best = Some((field, scores));
            }
        }
        best.unwrap().1
    }
    #[test]
    fn search_scores_agree_with_unpruned_fifo_oracle() {
        let mut seed = 2026u64;
        let board = Board::new(1).unwrap();
        let mut compared = 0;
        for players in [2, 3, 6] {
            for _game in 0..8 {
                let mut p = Position::new(Arc::clone(&board), players).unwrap();
                while p.winner().is_none() {
                    for depth in [1, 2, 3] {
                        let r = choose_move(
                            &p,
                            SearchLimits {
                                max_depth: depth,
                                node_budget: 100_000,
                            },
                        )
                        .unwrap()
                        .unwrap();
                        let expected = oracle(&p, depth, 0)[p.current_player() as usize];
                        assert_eq!(
                            r.score, expected,
                            "players={players}, depth={depth}, p={p:?}"
                        );
                        assert!(p.can_play(r.field));
                        compared += 1;
                    }
                    let legal = p.legal_moves().collect::<Vec<_>>();
                    seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                    p = p.play(legal[(seed >> 32) as usize % legal.len()]).unwrap();
                }
            }
        }
        assert!(compared > 300);
        eprintln!("{compared} exact minimax/Max-n oracle comparisons");
    }
}
