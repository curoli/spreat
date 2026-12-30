//! Compact terminal view; geometry and move IDs remain owned by the core.
use spreat_engine::{Board, Cell, FieldId, PlayerId};
use std::io::{self, Write};

type Rgb = (u8, u8, u8);
const TILE: [Rgb; 3] = [(217, 224, 206), (235, 220, 191), (193, 214, 231)];
const INK: Rgb = (43, 48, 52);
const PLAYERS: [Rgb; 6] = [
    (173, 25, 38),
    (20, 67, 169),
    (16, 105, 59),
    (121, 38, 148),
    (145, 71, 0),
    (32, 32, 32),
];

pub fn coordinate(board: &Board, field: FieldId) -> String {
    let (x, y) = board.coordinates(field).expect("known field");
    format!("{}{}", char::from(b'a' + x), y + 1)
}

/// Human coordinate names and legacy integer field IDs share the same mapping.
/// Coordinates are case-insensitive; positions outside the hexagon are rejected.
pub fn field_id(board: &Board, value: &str) -> Option<FieldId> {
    if let Ok(id) = value.parse::<FieldId>() {
        return (id < board.len()).then_some(id);
    }
    let bytes = value.as_bytes();
    let x = bytes.first()?.to_ascii_lowercase().checked_sub(b'a')?;
    if x > 2 * board.radius() {
        return None;
    }
    let row = value.get(1..)?;
    if row.is_empty() || !row.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let y = row.parse::<u8>().ok()?.checked_sub(1)?;
    if y > 2 * board.radius() {
        return None;
    }
    (0..board.len()).find(|&id| board.coordinates(id) == Some((x, y)))
}

fn tile_index(x: u8, y: u8) -> usize {
    (i16::from(x) - i16::from(y)).rem_euclid(3) as usize
}

fn foreground(out: &mut impl Write, (r, g, b): Rgb) -> io::Result<()> {
    write!(out, "\x1b[38;2;{r};{g};{b}m")
}

fn background(out: &mut impl Write, (r, g, b): Rgb) -> io::Result<()> {
    write!(out, "\x1b[48;2;{r};{g};{b}m")
}

pub fn player_color(out: &mut impl Write, player: PlayerId) -> io::Result<()> {
    foreground(out, PLAYERS[usize::from(player)])
}

fn tile_at(radius: u8, x: i16, y: i16) -> Option<Rgb> {
    let r = i16::from(radius);
    if (0..=2 * r).contains(&x) && (0..=2 * r).contains(&y) && (r..=3 * r).contains(&(x + y)) {
        Some(TILE[tile_index(x as u8, y as u8)])
    } else {
        None
    }
}

fn corner(out: &mut impl Write, fill: Rgb, adjacent: Option<Rgb>, top: bool) -> io::Result<()> {
    foreground(out, fill)?;
    if let Some(bg) = adjacent {
        background(out, bg)?;
    }
    write!(out, "{}\x1b[0m", if top { '▄' } else { '▀' })
}

fn atoms(cell: &Cell) -> String {
    match cell.atoms {
        0 => "·".into(),
        1..=4 => "●".repeat(usize::from(cell.atoms)),
        n => format!("●{n}"),
    }
}

/// Two terminal lines and six columns per tile. The half-blocks at the
/// corners create sloped edges without requiring a third line per row.
/// Coordinates remain visible above the dots. Large temporary atom counts
/// are explicitly printed rather than clipped.
pub fn board(out: &mut impl Write, board: &Board, cells: &[Cell]) -> io::Result<()> {
    let radius = usize::from(board.radius());
    let mut rows = vec![Vec::new(); 2 * radius + 1];
    for (field, cell) in cells.iter().enumerate() {
        let (x, y) = board.coordinates(field).expect("known field");
        rows[usize::from(y)].push((field, cell, TILE[tile_index(x, y)]));
    }
    for (y, row) in rows.iter().enumerate() {
        for top in [true, false] {
            write!(out, "{}", " ".repeat(3 * y.abs_diff(radius)))?;
            for &(field, cell, bg) in row {
                let (x, y) = board.coordinates(field).expect("known field");
                let (x, y) = (i16::from(x), i16::from(y));
                let (left, right) = if top {
                    ((x, y - 1), (x + 1, y - 1))
                } else {
                    ((x - 1, y + 1), (x, y + 1))
                };
                corner(out, bg, tile_at(board.radius(), left.0, left.1), top)?;
                background(out, bg)?;
                let (label, fg) = if top {
                    (coordinate(board, field), INK)
                } else {
                    (
                        atoms(cell),
                        cell.owner.map_or(INK, |p| PLAYERS[usize::from(p)]),
                    )
                };
                foreground(out, fg)?;
                write!(out, "{label:^4}\x1b[0m")?;
                corner(out, bg, tile_at(board.radius(), right.0, right.1), top)?;
            }
            writeln!(out)?;
        }
    }
    Ok(())
}

pub fn redraw(
    out: &mut impl Write,
    board_ref: &Board,
    cells: &[Cell],
    status: &str,
) -> io::Result<()> {
    write!(out, "\x1b[0m\x1b[H\x1b[J")?;
    writeln!(out, "Spreat | {status}")?;
    board(out, board_ref, cells)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_roundtrip_and_every_neighbor_differs_in_color() {
        for radius in 3..=7 {
            let b = Board::new(radius).unwrap();
            for id in 0..b.len() {
                let name = coordinate(&b, id);
                assert_eq!(field_id(&b, &name), Some(id));
                assert_eq!(field_id(&b, &name.to_ascii_uppercase()), Some(id));
                assert_eq!(field_id(&b, &id.to_string()), Some(id));
                let (x, y) = b.coordinates(id).unwrap();
                for &neighbor in b.neighbors(id).unwrap() {
                    let (nx, ny) = b.coordinates(neighbor).unwrap();
                    assert_ne!(tile_index(x, y), tile_index(nx, ny));
                }
            }
            for invalid in ["a0", "a1", "z1", "a99", "ä1", "a-1", "a", "", "9999"] {
                assert_eq!(field_id(&b, invalid), None, "{invalid}");
            }
            assert_eq!(coordinate(&b, 0), format!("a{}", radius + 1));
        }
    }

    #[test]
    fn compact_board_has_two_lines_per_row() {
        for radius in 3..=7 {
            let b = Board::new(radius).unwrap();
            let p = spreat_engine::Position::new(b, 6).unwrap();
            let mut out = vec![];
            board(&mut out, p.board(), p.cells()).unwrap();
            let text = String::from_utf8(out).unwrap();
            assert_eq!(text.lines().count(), 2 * (2 * usize::from(radius) + 1));
            // Remove SGR sequences and count display characters for the chosen
            // single-cell glyphs in Western monospaced terminals.
            for line in text.lines() {
                let mut count = 0;
                let mut escape = false;
                for ch in line.chars() {
                    if ch == '\x1b' {
                        escape = true;
                    } else if escape {
                        if ch == 'm' {
                            escape = false;
                        }
                    } else {
                        count += 1;
                    }
                }
                assert!(count <= 6 * (2 * usize::from(radius) + 1));
            }
        }
        assert_eq!(atoms(&Cell::occupied(5, 0)), "●5");
        assert_eq!(atoms(&Cell::occupied(123, 0)), "●123");
    }
}
