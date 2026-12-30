//! Stateless JSON ABI: no native game handles or ownership shared over FFI.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use spreat_core::{Board, Cell, Position};
use spreat_engine::{Difficulty, choose_move};
use std::ffi::{CStr, CString, c_char};

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
struct WireCell {
    atoms: u16,
    owner: Option<u8>,
}
impl From<Cell> for WireCell {
    fn from(c: Cell) -> Self {
        Self {
            atoms: c.atoms,
            owner: c.owner,
        }
    }
}
#[derive(Deserialize)]
struct WirePosition {
    radius: u8,
    players: u8,
    current: u8,
    cells: Vec<WireCell>,
}
impl WirePosition {
    fn into_position(self) -> Result<Position, String> {
        let board = Board::new(self.radius).map_err(|e| e.to_string())?;
        Position::from_stable_cells(
            board,
            self.players,
            self.current,
            self.cells
                .into_iter()
                .map(|c| Cell {
                    atoms: c.atoms,
                    owner: c.owner,
                })
                .collect(),
        )
        .map_err(|e| e.to_string())
    }
}
fn snapshot(p: &Position) -> Value {
    json!({"radius":p.board().radius(),"players":p.player_count(),"current":p.current_player(),
        "cells":p.cells().iter().copied().map(WireCell::from).collect::<Vec<_>>(),
        "winner":p.winner(),"moves":p.move_count(),"legal":p.legal_moves().collect::<Vec<_>>(),
        "totals": (0..p.player_count()).map(|player| p.atom_total(player)).collect::<Vec<_>>(),
        "coordinates": (0..p.board().len()).map(|i| p.board().coordinates(i)).collect::<Vec<_>>(),
        "degrees": (0..p.board().len()).map(|i| p.board().degree(i)).collect::<Vec<_>>()})
}
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Request {
    New {
        radius: u8,
        players: u8,
    },
    Play {
        position: WirePosition,
        field: usize,
    },
    Choose {
        position: WirePosition,
        difficulty: u8,
    },
}
#[derive(Serialize)]
struct Change {
    field: usize,
    cell: WireCell,
}
#[derive(Serialize)]
struct Frame {
    source: usize,
    changes: Vec<Change>,
}
fn command(req: Request) -> Result<Value, String> {
    match req {
        Request::New { radius, players } => {
            let board = Board::new(radius).map_err(|e| e.to_string())?;
            let p = Position::new(board, players).map_err(|e| e.to_string())?;
            Ok(json!({"position": snapshot(&p)}))
        }
        Request::Choose {
            position,
            difficulty,
        } => {
            let p = position.into_position()?;
            let mode = match difficulty {
                0 => Difficulty::Weak,
                1 => Difficulty::Medium,
                2 => Difficulty::Strong,
                _ => return Err("invalid difficulty".into()),
            };
            let result = choose_move(&p, mode.limits()).map_err(|e| e.to_string())?;
            Ok(json!({"field":result.map(|r| r.field)}))
        }
        Request::Play { position, field } => {
            let p = position.into_position()?;
            let trace = p.play_with_trace(field).map_err(|e| e.to_string())?;
            // Replay ONLY the authoritative ordered trace to create compact
            // visual deltas; no scheduling, win detection or move decisions.
            let mut cells = p.cells().to_vec();
            let player = p.current_player();
            cells[field] = Cell::occupied(cells[field].atoms + 1, player);
            let mut frames = vec![Frame {
                source: field,
                changes: vec![Change {
                    field,
                    cell: cells[field].into(),
                }],
            }];
            for source in trace.explosions {
                let neighbors = p.board().neighbors(source).ok_or("invalid trace field")?;
                let remaining = cells[source]
                    .atoms
                    .checked_sub(neighbors.len() as u16)
                    .ok_or("invalid trace count")?;
                cells[source] = Cell::occupied(remaining, player);
                let mut changes = vec![Change {
                    field: source,
                    cell: cells[source].into(),
                }];
                for &n in neighbors {
                    cells[n] = Cell::occupied(cells[n].atoms + 1, player);
                    changes.push(Change {
                        field: n,
                        cell: cells[n].into(),
                    });
                }
                frames.push(Frame { source, changes });
            }
            if cells != trace.position.cells() {
                return Err("animation does not match FIFO result".into());
            }
            Ok(json!({"frames":frames,"position":snapshot(&trace.position)}))
        }
    }
}
fn run(request: &str) -> Value {
    match serde_json::from_str::<Request>(request)
        .map_err(|e| e.to_string())
        .and_then(command)
    {
        Ok(result) => result,
        Err(error) => json!({"error":error}),
    }
}
/// # Safety
/// `request` must point to a readable, NUL-terminated UTF-8 string for this call.
/// The result must be released exactly once with `spreat_free`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spreat_request(request: *const c_char) -> *mut c_char {
    let result = std::panic::catch_unwind(|| {
        if request.is_null() {
            return json!({"error":"null request"});
        }
        // SAFETY: enforced by the caller contract.
        match unsafe { CStr::from_ptr(request) }.to_str() {
            Ok(req) => run(req),
            Err(_) => json!({"error":"invalid UTF-8"}),
        }
    })
    .unwrap_or_else(|_| json!({"error":"native operation failed"}));
    CString::new(result.to_string())
        .expect("JSON contains no literal NUL")
        .into_raw()
}
/// # Safety
/// `reply` must be null or a not-yet-released pointer from `spreat_request`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn spreat_free(reply: *mut c_char) {
    if !reply.is_null() {
        drop(unsafe { CString::from_raw(reply) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_wire_game_and_fifo() {
        let mut position = run(r#"{"kind":"new","radius":3,"players":2}"#)["position"].clone();
        let mut exploded = false;
        for _ in 0..250 {
            if !position["winner"].is_null() {
                break;
            }
            let chosen =
                run(&json!({"kind":"choose","position":position,"difficulty":0}).to_string());
            assert!(chosen["error"].is_null(), "{chosen}");
            let played = run(
                &json!({"kind":"play","position":position,"field":chosen["field"]}).to_string(),
            );
            assert!(played["error"].is_null(), "{played}");
            exploded |= played["frames"].as_array().unwrap().len() > 1;
            position = played["position"].clone();
        }
        assert!(exploded);
    }
    #[test]
    fn c_abi_valid_and_invalid_requests() {
        unsafe fn response(input: *const c_char) -> Value {
            // SAFETY: test callers provide null or an in-scope CString.
            let ptr = unsafe { spreat_request(input) };
            assert!(!ptr.is_null());
            let result = serde_json::from_slice(unsafe { CStr::from_ptr(ptr) }.to_bytes()).unwrap();
            unsafe { spreat_free(ptr) };
            result
        }
        let valid = CString::new(r#"{"kind":"new","radius":3,"players":2}"#).unwrap();
        let invalid = CString::new("{").unwrap();
        let utf8 = CString::new(vec![255]).unwrap();
        let invalid_rules = CString::new(r#"{"kind":"new","radius":3,"players":1}"#).unwrap();
        unsafe {
            assert_eq!(
                response(valid.as_ptr())["position"]["cells"]
                    .as_array()
                    .unwrap()
                    .len(),
                37
            );
            for ptr in [
                std::ptr::null(),
                invalid.as_ptr(),
                utf8.as_ptr(),
                invalid_rules.as_ptr(),
            ] {
                assert!(response(ptr)["error"].is_string());
            }
            spreat_free(std::ptr::null_mut());
        }
    }
    #[test]
    fn errors_return_without_panicking() {
        assert!(run("{}")["error"].is_string());
        assert!(run(r#"{"kind":"new","radius":255,"players":2}"#)["error"].is_string());
    }
}
