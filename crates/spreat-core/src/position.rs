use crate::board::{Board, FieldId};
use std::{collections::VecDeque, error, fmt, sync::Arc};

pub type PlayerId = u8;
pub const MIN_PLAYERS: u8 = 2;
pub const MAX_PLAYERS: u8 = 6;

/// A cell has no owner precisely when it contains no atoms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub atoms: u16,
    pub owner: Option<PlayerId>,
}
impl Cell {
    pub fn occupied(atoms: u16, owner: PlayerId) -> Self {
        Self {
            atoms,
            owner: (atoms != 0).then_some(owner),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    BoardRadius(u8),
    PlayerCount(u8),
    Player(PlayerId),
    CellCount { expected: usize, actual: usize },
    InvalidCell(FieldId),
    UnstableCell(FieldId),
    InvalidTurn,
    GameOver,
    Field(FieldId),
    OpposingField(FieldId),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BoardRadius(r) => write!(f, "unsupported board radius {r}"),
            Self::PlayerCount(n) => write!(f, "unsupported player count {n}"),
            Self::Player(p) => write!(f, "invalid player {p}"),
            Self::CellCount { expected, actual } => {
                write!(f, "expected {expected} cells, got {actual}")
            }
            Self::InvalidCell(i) => write!(f, "invalid cell {i} (owner or atom count)"),
            Self::UnstableCell(i) => write!(f, "cell {i} is not stable"),
            Self::InvalidTurn => write!(f, "current player cannot take this turn"),
            Self::GameOver => write!(f, "the game is over"),
            Self::Field(i) => write!(f, "invalid field {i}"),
            Self::OpposingField(i) => write!(f, "field {i} belongs to an opponent"),
        }
    }
}
impl error::Error for Error {}

/// Immutable public game state; mutation is internal to move evaluation.
/// Since each move adds exactly one atom and explosions conserve atoms, the
/// total atom count is also the number of moves in a game without a winner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    pub(crate) board: Arc<Board>,
    pub(crate) cells: Vec<Cell>,
    pub(crate) totals: [u32; MAX_PLAYERS as usize],
    pub(crate) players: u8,
    pub(crate) current: PlayerId,
    pub(crate) moves: u32,
    pub(crate) winner: Option<PlayerId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveTrace {
    /// Target is placed first; then these field IDs explode one at a time.
    pub target: FieldId,
    pub explosions: Vec<FieldId>,
    pub position: Position,
}

impl Position {
    pub fn new(board: Arc<Board>, players: u8) -> Result<Self, Error> {
        let cells = vec![Cell::default(); board.len()];
        Self::from_stable_cells(board, players, 0, cells)
    }

    /// Build a position from a stable diagram (e.g. save data or search
    /// fixtures). The move count is inferred by conservation. During the
    /// opening the turn follows the original player order. After the opening,
    /// eliminated players cannot take turns. Terminal stable diagrams are
    /// accepted only with the winner as current player.
    pub fn from_stable_cells(
        board: Arc<Board>,
        players: u8,
        current: PlayerId,
        cells: Vec<Cell>,
    ) -> Result<Self, Error> {
        if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&players) {
            return Err(Error::PlayerCount(players));
        }
        if current >= players {
            return Err(Error::Player(current));
        }
        if cells.len() != board.len() {
            return Err(Error::CellCount {
                expected: board.len(),
                actual: cells.len(),
            });
        }
        let mut totals = [0; MAX_PLAYERS as usize];
        for (i, &cell) in cells.iter().enumerate() {
            match (cell.atoms, cell.owner) {
                (0, None) => {}
                (a, Some(p)) if a > 0 && p < players => totals[p as usize] += u32::from(a),
                _ => return Err(Error::InvalidCell(i)),
            }
            if cell.atoms >= board.threshold(i) {
                return Err(Error::UnstableCell(i));
            }
        }
        let moves: u32 = totals.iter().sum();
        let mut state = Self {
            board,
            cells,
            totals,
            players,
            current,
            moves,
            winner: None,
        };
        state.winner = state.sole_owner();
        if moves < u32::from(players) {
            if current != moves as u8 || state.totals[current as usize..].iter().any(|&n| n != 0) {
                return Err(Error::InvalidTurn);
            }
        } else if state.totals[current as usize] == 0
            || state.winner.is_some_and(|winner| winner != current)
        {
            return Err(Error::InvalidTurn);
        }
        Ok(state)
    }

    pub fn board(&self) -> &Arc<Board> {
        &self.board
    }
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }
    pub fn player_count(&self) -> u8 {
        self.players
    }
    pub fn current_player(&self) -> PlayerId {
        self.current
    }
    pub fn move_count(&self) -> u32 {
        self.moves
    }
    pub fn winner(&self) -> Option<PlayerId> {
        self.winner
    }
    pub fn atom_total(&self, player: PlayerId) -> Option<u32> {
        (player < self.players).then(|| self.totals[player as usize])
    }
    pub fn is_eliminated(&self, player: PlayerId) -> Option<bool> {
        self.atom_total(player)
            .map(|total| self.moves >= u32::from(self.players) && total == 0)
    }
    pub fn can_play(&self, field: FieldId) -> bool {
        self.winner.is_none()
            && self
                .cells
                .get(field)
                .is_some_and(|cell| cell.owner.is_none() || cell.owner == Some(self.current))
    }
    pub fn legal_moves(&self) -> impl Iterator<Item = FieldId> + '_ {
        (0..self.cells.len()).filter(|&field| self.can_play(field))
    }
    pub(crate) fn check_move(&self, field: FieldId) -> Result<(), Error> {
        if self.winner.is_some() {
            return Err(Error::GameOver);
        }
        if field >= self.cells.len() {
            return Err(Error::Field(field));
        }
        if !self.can_play(field) {
            return Err(Error::OpposingField(field));
        }
        Ok(())
    }
    pub(crate) fn set_cell(&mut self, field: FieldId, cell: Cell) {
        let old = std::mem::replace(&mut self.cells[field], cell);
        if let Some(p) = old.owner {
            self.totals[p as usize] -= u32::from(old.atoms);
        }
        if let Some(p) = cell.owner {
            self.totals[p as usize] += u32::from(cell.atoms);
        }
    }
    pub(crate) fn add_atom(&mut self, field: FieldId) {
        self.set_cell(
            field,
            Cell::occupied(self.cells[field].atoms + 1, self.current),
        );
        self.moves += 1;
    }
    pub(crate) fn won_by_current(&self) -> bool {
        self.moves >= u32::from(self.players)
            && self
                .totals
                .iter()
                .enumerate()
                .all(|(p, &n)| p == self.current as usize || n == 0)
    }
    fn sole_owner(&self) -> Option<PlayerId> {
        if self.moves < u32::from(self.players) {
            return None;
        }
        let mut active = self.totals.iter().enumerate().filter(|&(_, &n)| n != 0);
        let (p, _) = active.next()?;
        active.next().is_none().then_some(p as PlayerId)
    }
    pub(crate) fn finish_turn(&mut self) {
        self.winner = self.sole_owner();
        if self.winner.is_none() {
            for offset in 1..=self.players {
                let next = (self.current + offset) % self.players;
                if !self.is_eliminated(next).unwrap_or(true) {
                    self.current = next;
                    break;
                }
            }
        }
    }
    fn critical(&self, field: FieldId) -> bool {
        self.cells[field].atoms >= self.board.threshold(field)
    }

    /// Fast FIFO reference, without recording intermediate board copies.
    pub fn play(&self, field: FieldId) -> Result<Self, Error> {
        self.play_impl(field, |_| {})
    }

    /// Actual move with a compact deterministic trace for the animator.
    pub fn play_with_trace(&self, field: FieldId) -> Result<MoveTrace, Error> {
        let mut explosions = Vec::new();
        let position = self.play_impl(field, |f| explosions.push(f))?;
        Ok(MoveTrace {
            target: field,
            explosions,
            position,
        })
    }

    fn play_impl(&self, field: FieldId, mut observe: impl FnMut(FieldId)) -> Result<Self, Error> {
        self.check_move(field)?;
        let mut result = self.clone();
        result.add_atom(field);
        if !result.won_by_current() && result.critical(field) {
            let board = Arc::clone(&result.board);
            let mut queue = VecDeque::from([field]);
            let mut queued = vec![false; board.len()];
            queued[field] = true;
            // Each legal firing conserves atoms. With the bounded opening
            // (< 6 atoms, fewer than the board's edges) it must stabilize.
            // Subsequently, an infinite legal sequence on this connected
            // graph would fire every vertex infinitely often, so it must
            // already have captured all opposing atoms. No arbitrary cap.
            while let Some(v) = queue.pop_front() {
                if result.won_by_current() {
                    break;
                }
                queued[v] = false;
                if !result.critical(v) {
                    continue;
                }
                let remaining = result.cells[v].atoms - board.threshold(v);
                result.set_cell(v, Cell::occupied(remaining, result.current));
                for &u in board.adjacent(v) {
                    result.set_cell(u, Cell::occupied(result.cells[u].atoms + 1, result.current));
                }
                observe(v);
                // Matches JS: neighbour IDs in order, then the source.
                for u in board.adjacent(v).iter().copied().chain(std::iter::once(v)) {
                    if !queued[u] && result.critical(u) {
                        queued[u] = true;
                        queue.push_back(u);
                    }
                }
            }
        }
        result.finish_turn();
        Ok(result)
    }
}
