//! Shared computer player for terminal, Python and mobile frontends.
//! Search always uses the core's grouped abelian-wave evaluator. Once the
//! chosen field is played, the caller uses Position::play_with_trace for the
//! original FIFO animation and precise terminal snapshot.
mod score;
mod search;

pub use search::{Difficulty, SearchError, SearchLimits, SearchResult, choose_move};
pub use spreat_core::{Board, Cell, Error as RulesError, FieldId, MoveTrace, PlayerId, Position};
