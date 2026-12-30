use crate::board::MAX_FIELDS;
use crate::{Board, Cell, Error, FieldId, PlayerId, Position};

const WORDS: usize = MAX_FIELDS.div_ceil(64);

#[derive(Clone, Copy, Debug, Default)]
struct Mask([u64; WORDS]);
impl Mask {
    fn contains(&self, i: FieldId) -> bool {
        self.0[i / 64] & (1 << (i % 64)) != 0
    }
    fn insert(&mut self, i: FieldId) -> bool {
        let old = self.contains(i);
        self.0[i / 64] |= 1 << (i % 64);
        !old
    }
    fn covers(&self, other: Self) -> bool {
        self.0.iter().zip(other.0).all(|(&a, b)| a & b == b)
    }
    fn iter(self) -> impl Iterator<Item = FieldId> {
        self.0.into_iter().enumerate().flat_map(|(word, mut bits)| {
            std::iter::from_fn(move || {
                if bits == 0 {
                    return None;
                }
                let offset = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                Some(word * 64 + offset)
            })
        })
    }
}

/// A terminal move is represented by its winner, not an arbitrary terminal
/// diagram. The earlier, precise FIFO stop is preserved by `Position::play`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Ongoing(Position),
    Win(PlayerId),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EvaluationStats {
    pub candidates: usize,
    pub critical_candidates: usize,
    /// Number of candidate first waves that were actually computed.
    pub first_waves: usize,
    /// First wave computations saved by sharing across critical components.
    pub reused_first_waves: usize,
    /// Wave closures computed, including further waves.
    pub total_waves: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Evaluation {
    pub moves: Vec<(FieldId, Outcome)>,
    pub stats: EvaluationStats,
}

struct Wave {
    fired: Mask,
    touched: Mask,
    incoming: [u8; MAX_FIELDS],
}
impl Wave {
    /// Start with the one critical origin; never fire it twice. As all other
    /// cells initially are stable, none can need a second firing within this
    /// wave: before the first hypothetical repeat, each neighbour has sent at
    /// most one atom. The result is a monotone closure independent of traversal.
    fn compute(board: &Board, cells: &[Cell], origin: FieldId) -> Self {
        let mut w = Self {
            fired: Mask::default(),
            touched: Mask::default(),
            incoming: [0; MAX_FIELDS],
        };
        let mut queue = [0; MAX_FIELDS];
        let mut end = 1;
        queue[0] = origin;
        w.fired.insert(origin);
        w.touched.insert(origin);
        let mut front = 0;
        while front < end {
            let v = queue[front];
            front += 1;
            for &u in board.adjacent(v) {
                w.touched.insert(u);
                w.incoming[u] += 1;
                if cells[u].atoms + u16::from(w.incoming[u]) >= board.threshold(u)
                    && w.fired.insert(u)
                {
                    queue[end] = u;
                    end += 1;
                }
            }
        }
        w
    }
    /// Shared first waves can be applied before placing the atom, provided
    /// at least two adjacent critical cells are in their component. Then the
    /// source has received at least one atom and the common base is nonnegative.
    /// For an ordinary single-move wave, the origin already has its extra atom.
    fn apply(&self, position: &mut Position) {
        for v in self.touched.iter() {
            let removed = if self.fired.contains(v) {
                position.board.threshold(v)
            } else {
                0
            };
            let atoms = (position.cells[v].atoms + u16::from(self.incoming[v]))
                .checked_sub(removed)
                .expect("a legal wave cannot create negative atoms");
            position.set_cell(v, Cell::occupied(atoms, position.current));
        }
    }
}

impl Position {
    /// Evaluate a single candidate exactly for search. The FIFO terminal diagram
    /// is intentionally omitted; use `play` for actual moves.
    pub fn evaluate(&self, field: FieldId) -> Result<Outcome, Error> {
        self.check_move(field)?;
        let mut position = self.clone();
        position.add_atom(field);
        Ok(continue_waves(
            position,
            field,
            &mut EvaluationStats::default(),
        ))
    }

    /// Evaluate every legal move, in field-ID order. For all initially critical
    /// cells in one connected component (irrespective of ownership), the first
    /// wave closure is identical. Apply that wave just once, then add the
    /// candidate's extra atom and resolve only the remaining differences.
    pub fn evaluate_all(&self) -> Evaluation {
        let mut stats = EvaluationStats::default();
        let mut moves = Vec::with_capacity(self.cells.len());
        if self.winner.is_some() {
            return Evaluation { moves, stats };
        }

        let mut critical = Mask::default();
        let mut opposing = Mask::default();
        for (v, cell) in self.cells.iter().enumerate() {
            if cell.owner.is_some_and(|p| p != self.current) {
                opposing.insert(v);
            }
            if cell.atoms + 1 == self.board.threshold(v) {
                critical.insert(v);
            }
        }

        let mut visited = Mask::default();
        for v in self.legal_moves() {
            stats.candidates += 1;
            if !critical.contains(v) {
                let mut next = self.clone();
                next.add_atom(v);
                moves.push((v, complete(next)));
                continue;
            }
            if visited.contains(v) {
                continue;
            }
            let mut component = Mask::default();
            let mut queue = [0; MAX_FIELDS];
            queue[0] = v;
            component.insert(v);
            visited.insert(v);
            let (mut front, mut end) = (0, 1);
            while front < end {
                let w = queue[front];
                front += 1;
                for &u in self.board.adjacent(w) {
                    if critical.contains(u) && component.insert(u) {
                        visited.insert(u);
                        queue[end] = u;
                        end += 1;
                    }
                }
            }
            let count = component.iter().filter(|&w| self.can_play(w)).count();
            let origins = component.iter().filter(|&w| self.can_play(w));
            stats.critical_candidates += count;
            stats.first_waves += 1;
            stats.reused_first_waves += count - 1;
            if count == 1 {
                let mut next = self.clone();
                next.add_atom(v);
                moves.push((v, continue_waves(next, v, &mut stats)));
            } else {
                // All critical vertices are reachable from any of the origins;
                // monotonicity of closure gives identical fired and touched
                // sets. Without the extra atom, the shared post-wave base is
                // stable: the original seed had exactly d-1 atoms and has
                // received >= 1; subtracting the seed chip makes it < d.
                let first = Wave::compute(&self.board, &self.cells, v);
                stats.total_waves += 1;
                // The exact terminal snapshot is intentionally not needed
                // for search. One winning shared wave settles the whole group.
                if self.moves + 1 >= u32::from(self.players) && first.touched.covers(opposing) {
                    moves.extend(origins.map(|origin| (origin, Outcome::Win(self.current))));
                    continue;
                }
                let mut base = self.clone();
                first.apply(&mut base);
                debug_assert!(
                    base.cells
                        .iter()
                        .enumerate()
                        .all(|(i, c)| c.atoms < base.board.threshold(i))
                );
                for origin in origins {
                    let mut next = base.clone();
                    next.add_atom(origin);
                    moves.push((origin, continue_waves(next, origin, &mut stats)));
                }
            }
        }
        moves.sort_unstable_by_key(|(field, _)| *field);
        Evaluation { moves, stats }
    }
}

fn complete(mut position: Position) -> Outcome {
    position.finish_turn();
    match position.winner {
        Some(p) => Outcome::Win(p),
        None => Outcome::Ongoing(position),
    }
}
fn continue_waves(mut position: Position, origin: FieldId, stats: &mut EvaluationStats) -> Outcome {
    // At the end of each wave only the origin can still be unstable.
    while !position.won_by_current()
        && position.cells[origin].atoms >= position.board.threshold(origin)
    {
        let wave = Wave::compute(&position.board, &position.cells, origin);
        wave.apply(&mut position);
        stats.total_waves += 1;
        debug_assert!(
            position
                .cells
                .iter()
                .enumerate()
                .all(|(v, c)| v == origin || c.atoms < position.board.threshold(v))
        );
    }
    complete(position)
}
