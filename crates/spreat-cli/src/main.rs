mod graphic;

use spreat_engine::{Board, Cell, Difficulty, FieldId, MoveTrace, Position, choose_move};
use std::{
    error::Error,
    fmt,
    io::{self, BufRead, IsTerminal, Write},
    process::ExitCode,
    thread,
    time::Duration,
};

const HELP: &str = "\
Spreat – a hexagonal chain-reaction game

Usage: spreat [--size 3..7] [--players HUMAN,WEAK,...] [--delay-ms N] [--no-animate] [--plain]

  --size N        Board radius (default: 3).
  --players LIST  2–6 comma-separated human, weak, medium or strong players
                  in turn order (default: human,medium).
  --delay-ms N    Pause after each explosion (default: 120 in a terminal,
                  0 when redirected; max: 5000).
  --no-animate    Skip intermediate board frames.
  --plain         Use the original numeric, uncolored board.
  -h, --help      Show this help.

Enter a coordinate (e.g. d1) or field number on your turn; enter q to quit, ? to list legal fields.
Choose an empty field or one you own. Each added atom can trigger a chain
of explosions that captures adjacent atoms. The last active player wins.
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Controller {
    Human,
    Computer(Difficulty),
}
impl fmt::Display for Controller {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Human => write!(f, "human"),
            Self::Computer(difficulty) => write!(f, "{difficulty:?}"),
        }
    }
}

#[derive(Debug)]
struct Config {
    radius: u8,
    players: Vec<Controller>,
    delay_ms: Option<u64>,
    animate: bool,
    plain: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            radius: 3,
            players: vec![Controller::Human, Controller::Computer(Difficulty::Medium)],
            delay_ms: None,
            animate: true,
            plain: false,
        }
    }
}
impl Config {
    fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Self>, String> {
        let mut cfg = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} requires a value"));
            match arg.as_str() {
                "-h" | "--help" => return Ok(None),
                "--size" => {
                    let v = value()?.parse().map_err(|_| "size must be 3–7")?;
                    if !(3..=7).contains(&v) {
                        return Err("size must be 3–7".into());
                    }
                    cfg.radius = v;
                }
                "--players" => {
                    let v = value()?;
                    let players: Result<Vec<_>, _> = v
                        .split(',')
                        .map(|s| match s.trim().to_ascii_lowercase().as_str() {
                            "human" => Ok(Controller::Human),
                            "weak" => Ok(Controller::Computer(Difficulty::Weak)),
                            "medium" => Ok(Controller::Computer(Difficulty::Medium)),
                            "strong" => Ok(Controller::Computer(Difficulty::Strong)),
                            _ => Err(format!("unknown player type: {s}")),
                        })
                        .collect();
                    cfg.players = players?;
                    if !(2..=6).contains(&cfg.players.len()) {
                        return Err("choose 2–6 players".into());
                    }
                }
                "--delay-ms" => {
                    let v = value()?
                        .parse()
                        .map_err(|_| "delay must be 0–5000 milliseconds")?;
                    if v > 5000 {
                        return Err("delay must be 0–5000 milliseconds".into());
                    }
                    cfg.delay_ms = Some(v);
                }
                "--no-animate" => cfg.animate = false,
                "--plain" => cfg.plain = true,
                _ => return Err(format!("unknown option: {arg}")),
            }
        }
        Ok(Some(cfg))
    }
}

/// Axial rows of increasing y, with fields arranged by increasing x.
/// A fixed eight-column cell accommodates every radius and ordinary stable
/// cells; larger intermediate counts remain visible without truncation.
fn render_board(out: &mut impl Write, board: &Board, cells: &[Cell]) -> io::Result<()> {
    let radius = usize::from(board.radius());
    let mut rows = vec![Vec::new(); 2 * radius + 1];
    for (field, cell) in cells.iter().enumerate() {
        let (_, y) = board.coordinates(field).expect("known field");
        rows[usize::from(y)].push((field, cell));
    }
    for (y, row) in rows.iter().enumerate() {
        write!(out, "{}", " ".repeat(4 * y.abs_diff(radius)))?;
        for (field, cell) in row {
            match cell.owner {
                Some(owner) => {
                    write!(out, "{field:>3}:{:>1}/{:<2} ", owner + 1, cell.atoms)?;
                }
                None => write!(out, "{field:>3}:  - ")?,
            }
        }
        writeln!(out)?;
    }
    Ok(())
}

fn render_position(
    out: &mut impl Write,
    p: &Position,
    graphical: bool,
    status: &str,
) -> io::Result<()> {
    if graphical {
        graphic::redraw(out, p.board(), p.cells(), status)?;
    } else {
        render_board(out, p.board(), p.cells())?;
    }
    write!(out, "Atoms:")?;
    for player in 0..p.player_count() {
        let total = p.atom_total(player).expect("known player");
        if graphical {
            // Light neutral swatch makes every player color legible even on dark terminals.
            write!(out, " \x1b[48;2;235;235;235m")?;
            graphic::player_color(out, player)?;
        }
        write!(out, " P{}={total}", player + 1)?;
        if graphical {
            write!(out, "\x1b[0m")?;
        }
        if p.is_eliminated(player) == Some(true) {
            write!(out, " (out)")?;
        }
    }
    writeln!(out)?;
    Ok(())
}

/// Replay only the explosion IDs provided by the authoritative core FIFO
/// trace. This is display state, never fed back into the rules or search.
/// Compare the full replay with the real terminal snapshot, which may still
/// have critical fields as Spreat ends immediately on capture of all rivals.
fn render_trace(
    out: &mut impl Write,
    before: &Position,
    trace: &MoveTrace,
    animate: bool,
    delay: Duration,
    graphical: bool,
) -> Result<(), Box<dyn Error>> {
    let board = before.board();
    let player = before.current_player();
    let mut cells = before.cells().to_vec();
    cells[trace.target] = Cell::occupied(cells[trace.target].atoms + 1, player);
    let coord = graphic::coordinate(board, trace.target);
    if !graphical {
        writeln!(
            out,
            "Player {} places an atom on field {}.",
            player + 1,
            trace.target
        )?;
    }
    if animate && !trace.explosions.is_empty() {
        if graphical {
            graphic::redraw(
                out,
                board,
                &cells,
                &format!("Player {} places on {coord}", player + 1),
            )?;
        } else {
            render_board(out, board, &cells)?;
        }
        out.flush()?;
        thread::sleep(delay);
    }
    for (i, &field) in trace.explosions.iter().enumerate() {
        let degree = board.degree(field).expect("trace field");
        cells[field] = Cell::occupied(
            cells[field]
                .atoms
                .checked_sub(degree)
                .ok_or("invalid FIFO trace")?,
            player,
        );
        let neighbors = board.neighbors(field).expect("trace field");
        for &neighbor in neighbors {
            cells[neighbor] = Cell::occupied(cells[neighbor].atoms + 1, player);
        }
        if graphical {
            if animate {
                let exploded = graphic::coordinate(board, field);
                graphic::redraw(
                    out,
                    board,
                    &cells,
                    &format!(
                        "Player {} placed on {coord} | explosion {}/{} on {exploded}",
                        player + 1,
                        i + 1,
                        trace.explosions.len()
                    ),
                )?;
                out.flush()?;
                thread::sleep(delay);
            }
        } else {
            writeln!(
                out,
                "Explosion {}: field {field} spreads to {neighbors:?}.",
                i + 1
            )?;
            if animate {
                render_board(out, board, &cells)?;
                out.flush()?;
                thread::sleep(delay);
            }
        }
    }
    if cells != trace.position.cells() {
        return Err("FIFO trace replay differs from rules result".into());
    }
    if !graphical && !trace.explosions.is_empty() {
        writeln!(out, "{} FIFO explosion(s).", trace.explosions.len())?;
    }
    Ok(())
}

fn human_turn(
    input: &mut impl BufRead,
    out: &mut impl Write,
    position: &Position,
    graphical: bool,
) -> io::Result<Option<FieldId>> {
    loop {
        write!(
            out,
            "Player {}: {} (q to quit, ? for legal fields)> ",
            position.current_player() + 1,
            if graphical {
                "coordinate or field number"
            } else {
                "field number or coordinate"
            }
        )?;
        out.flush()?;
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            writeln!(out, "\nEnd of input. Game ended.")?;
            return Ok(None);
        }
        match line.trim().to_ascii_lowercase().as_str() {
            "q" | "quit" | "exit" => {
                writeln!(out, "Game ended.")?;
                return Ok(None);
            }
            "?" | "help" => {
                let legal = position
                    .legal_moves()
                    .map(|f| f.to_string())
                    .collect::<Vec<_>>();
                if !graphical {
                    writeln!(out, "Legal fields: {}", legal.join(" "))?;
                }
                let names = position
                    .legal_moves()
                    .map(|id| graphic::coordinate(position.board(), id))
                    .collect::<Vec<_>>();
                writeln!(out, "Legal coordinates: {}", names.join(" "))?;
            }
            value => match graphic::field_id(position.board(), value) {
                Some(field) if position.can_play(field) => return Ok(Some(field)),
                Some(field) => {
                    if graphical {
                        writeln!(
                            out,
                            "Field {} belongs to an opponent; try again.",
                            graphic::coordinate(position.board(), field)
                        )?;
                    } else {
                        writeln!(out, "Field {field} belongs to an opponent; try again.")?;
                    }
                }
                None => {
                    if graphical {
                        writeln!(out, "Enter a valid coordinate shown on the board.")?;
                    } else {
                        writeln!(out, "Enter a valid field number shown on the board.")?;
                    }
                }
            },
        }
    }
}

fn play(
    cfg: Config,
    mut input: impl BufRead,
    mut out: impl Write,
    terminal: bool,
) -> Result<(), Box<dyn Error>> {
    let board = Board::new(cfg.radius)?;
    let mut position = Position::new(board, cfg.players.len() as u8)?;
    let graphical = terminal
        && !cfg.plain
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var("TERM").as_deref() != Ok("dumb");
    let delay = Duration::from_millis(cfg.delay_ms.unwrap_or(if terminal { 120 } else { 0 }));
    if !graphical {
        writeln!(
            out,
            "Spreat | radius {} | {} players",
            cfg.radius,
            cfg.players.len()
        )?;
        for (i, controller) in cfg.players.iter().enumerate() {
            writeln!(out, "Player {}: {controller}", i + 1)?;
        }
        writeln!(
            out,
            "Board labels: field:player/atoms (e.g. 12:2/3); - = empty."
        )?;
    }
    let controllers = cfg
        .players
        .iter()
        .enumerate()
        .map(|(i, c)| format!("P{} {c}", i + 1))
        .collect::<Vec<_>>()
        .join(" | ");
    render_position(&mut out, &position, graphical, &controllers)?;
    loop {
        let player = position.current_player();
        let controller = cfg.players[usize::from(player)];
        let field = match controller {
            Controller::Human => match human_turn(&mut input, &mut out, &position, graphical)? {
                Some(field) => field,
                None => return Ok(()),
            },
            Controller::Computer(difficulty) => {
                writeln!(out, "Player {} ({controller}) thinking…", player + 1)?;
                out.flush()?;
                let choice = choose_move(&position, difficulty.limits())?
                    .ok_or("computer has no move in a nonterminal position")?;
                if !graphical {
                    writeln!(
                        out,
                        "Player {} ({controller}) chooses field {} (depth {}, {} evaluated).",
                        player + 1,
                        choice.field,
                        choice.completed_depth,
                        choice.evaluated
                    )?;
                }
                choice.field
            }
        };
        let trace = position.play_with_trace(field)?;
        render_trace(&mut out, &position, &trace, cfg.animate, delay, graphical)?;
        let status = format!(
            "Player {} ({controller}) placed on {} | {} explosion(s)",
            player + 1,
            graphic::coordinate(position.board(), field),
            trace.explosions.len()
        );
        position = trace.position;
        render_position(&mut out, &position, graphical, &status)?;
        if let Some(winner) = position.winner() {
            writeln!(
                out,
                "Player {} wins after {} moves!",
                winner + 1,
                position.move_count()
            )?;
            return Ok(());
        }
    }
}

fn main() -> ExitCode {
    let cfg = match Config::parse(std::env::args().skip(1)) {
        Ok(Some(cfg)) => cfg,
        Ok(None) => {
            print!("{HELP}");
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("{message}\nUse --help for options.");
            return ExitCode::from(2);
        }
    };
    let stdout = io::stdout();
    let terminal = stdout.is_terminal();
    match play(cfg, io::stdin().lock(), stdout.lock(), terminal) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err)
            if err
                .downcast_ref::<io::Error>()
                .is_some_and(|e| e.kind() == io::ErrorKind::BrokenPipe) =>
        {
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("Spreat: {err}");
            ExitCode::FAILURE
        }
    }
}
