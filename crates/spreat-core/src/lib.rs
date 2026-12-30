//! Pure game rules, separate from rendering and search policy.
//!
//! Use `Position::play` (or `play_with_trace`) for an actual move, including
//! the legacy FIFO explosion order and exact terminal diagram. Search can
//! instead use `evaluate_all`, which shares abelian explosion waves. Its
//! stable successors are identical; a winning outcome is represented only by
//! the winner, because stopping immediately at victory is order-sensitive.

mod board;
mod position;
mod waves;

pub use board::{Board, FieldId, MAX_RADIUS, MIN_RADIUS};
pub use position::{Cell, Error, MAX_PLAYERS, MIN_PLAYERS, MoveTrace, PlayerId, Position};
pub use waves::{Evaluation, EvaluationStats, Outcome};
