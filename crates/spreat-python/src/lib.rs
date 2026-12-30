//! Safe Python bindings. Only the Rust rules engine determines actual
//! move results and FIFO animation steps. Computer choices use fast search.
use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::prelude::*;
use spreat_engine::{
    Board, Cell, Difficulty, FieldId, MoveTrace, PlayerId, Position, SearchResult, choose_move,
};
use std::sync::Arc;

fn value_error(error: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}

fn invalid_field(field: FieldId) -> PyErr {
    PyIndexError::new_err(format!("invalid field {field}"))
}

/// Immutable hexagonal board geometry (radius 1–7).
#[pyclass(name = "Board", module = "spreat", frozen)]
struct PyBoard(Arc<Board>);

#[pymethods]
impl PyBoard {
    #[new]
    #[pyo3(signature = (radius=3))]
    fn new(radius: u8) -> PyResult<Self> {
        Board::new(radius).map(Self).map_err(value_error)
    }

    #[getter]
    fn radius(&self) -> u8 {
        self.0.radius()
    }

    fn __len__(&self) -> usize {
        self.0.len()
    }

    #[getter]
    fn stable_capacity(&self) -> u32 {
        self.0.stable_capacity()
    }

    /// The two integer coordinates used by the original Spreat geometry.
    fn coordinates(&self, field: FieldId) -> PyResult<(u8, u8)> {
        self.0
            .coordinates(field)
            .ok_or_else(|| invalid_field(field))
    }

    fn neighbors(&self, field: FieldId) -> PyResult<Vec<FieldId>> {
        self.0
            .neighbors(field)
            .map(<[FieldId]>::to_vec)
            .ok_or_else(|| invalid_field(field))
    }

    fn degree(&self, field: FieldId) -> PyResult<u16> {
        self.0.degree(field).ok_or_else(|| invalid_field(field))
    }
}

/// Immutable game state. Applying a move returns a new Position.
#[pyclass(name = "Position", module = "spreat", frozen)]
struct PyPosition(Position);

#[pymethods]
impl PyPosition {
    #[new]
    #[pyo3(signature = (radius=3, players=2))]
    fn new(radius: u8, players: u8) -> PyResult<Self> {
        let board = Board::new(radius).map_err(value_error)?;
        Position::new(board, players).map(Self).map_err(value_error)
    }

    /// Create a stable diagram from (atoms, owner) pairs in field-ID order.
    #[staticmethod]
    fn from_stable_cells(
        radius: u8,
        players: u8,
        current_player: PlayerId,
        cells: Vec<(u16, Option<PlayerId>)>,
    ) -> PyResult<Self> {
        let board = Board::new(radius).map_err(value_error)?;
        let cells = cells
            .into_iter()
            .map(|(atoms, owner)| Cell { atoms, owner })
            .collect();
        Position::from_stable_cells(board, players, current_player, cells)
            .map(Self)
            .map_err(value_error)
    }

    #[getter]
    fn board(&self) -> PyBoard {
        PyBoard(Arc::clone(self.0.board()))
    }

    #[getter]
    fn cells(&self) -> Vec<(u16, Option<PlayerId>)> {
        self.0.cells().iter().map(|c| (c.atoms, c.owner)).collect()
    }

    #[getter]
    fn player_count(&self) -> u8 {
        self.0.player_count()
    }

    #[getter]
    fn current_player(&self) -> PlayerId {
        self.0.current_player()
    }

    #[getter]
    fn move_count(&self) -> u32 {
        self.0.move_count()
    }

    #[getter]
    fn winner(&self) -> Option<PlayerId> {
        self.0.winner()
    }

    fn atom_total(&self, player: PlayerId) -> PyResult<u32> {
        self.0
            .atom_total(player)
            .ok_or_else(|| value_error(format!("invalid player {player}")))
    }

    fn is_eliminated(&self, player: PlayerId) -> PyResult<bool> {
        self.0
            .is_eliminated(player)
            .ok_or_else(|| value_error(format!("invalid player {player}")))
    }

    fn can_play(&self, field: FieldId) -> bool {
        self.0.can_play(field)
    }

    fn legal_moves(&self) -> Vec<FieldId> {
        self.0.legal_moves().collect()
    }

    /// Play a move using the FIFO evaluator, without returning its trace.
    fn play(&self, field: FieldId) -> PyResult<Self> {
        self.0.play(field).map(Self).map_err(value_error)
    }

    /// Play a move and return the actual FIFO events, in display order.
    fn play_with_trace(&self, field: FieldId) -> PyResult<PyMoveTrace> {
        self.0
            .play_with_trace(field)
            .map(PyMoveTrace)
            .map_err(value_error)
    }

    /// Choose a move with deterministic, budgeted search. Does not play it.
    /// Optional max_depth and node_budget override the difficulty preset.
    #[pyo3(signature = (difficulty="medium", *, max_depth=None, node_budget=None))]
    fn choose_move(
        &self,
        py: Python<'_>,
        difficulty: &str,
        max_depth: Option<u8>,
        node_budget: Option<u64>,
    ) -> PyResult<Option<PySearchResult>> {
        let mut limits = match difficulty {
            "weak" => Difficulty::Weak,
            "medium" => Difficulty::Medium,
            "strong" => Difficulty::Strong,
            other => return Err(value_error(format!("unknown difficulty {other:?}"))),
        }
        .limits();
        if let Some(depth) = max_depth {
            limits.max_depth = depth;
        }
        if let Some(budget) = node_budget {
            limits.node_budget = budget;
        }
        let result = py.detach(|| choose_move(&self.0, limits));
        result
            .map(|choice| choice.map(PySearchResult))
            .map_err(value_error)
    }
}

/// The placement, actual FIFO explosions and resulting state of a move.
#[pyclass(name = "MoveTrace", module = "spreat", frozen)]
struct PyMoveTrace(MoveTrace);

#[pymethods]
impl PyMoveTrace {
    #[getter]
    fn target(&self) -> FieldId {
        self.0.target
    }

    #[getter]
    fn explosions(&self) -> Vec<FieldId> {
        self.0.explosions.clone()
    }

    #[getter]
    fn position(&self) -> PyPosition {
        PyPosition(self.0.position.clone())
    }
}

/// A chosen field and deterministic search statistics.
#[pyclass(name = "SearchResult", module = "spreat", frozen)]
struct PySearchResult(SearchResult);

#[pymethods]
impl PySearchResult {
    #[getter]
    fn field(&self) -> FieldId {
        self.0.field
    }

    #[getter]
    fn score(&self) -> i32 {
        self.0.score
    }

    #[getter]
    fn completed_depth(&self) -> u8 {
        self.0.completed_depth
    }

    #[getter]
    fn evaluated(&self) -> u64 {
        self.0.evaluated
    }

    #[getter]
    fn transposition_hits(&self) -> u64 {
        self.0.transposition_hits
    }
}

#[pymodule]
fn spreat(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyBoard>()?;
    m.add_class::<PyPosition>()?;
    m.add_class::<PyMoveTrace>()?;
    m.add_class::<PySearchResult>()?;
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
