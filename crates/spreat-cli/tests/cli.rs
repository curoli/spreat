use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn run(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_spreat"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn successful(output: Output) -> String {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn actual_human_game_preserves_fifo_winning_snapshot() {
    // At the winning explosion field 1 reaches its threshold, but the game
    // must stop there rather than continue until the board stabilizes.
    let output = successful(run(
        &["--size", "3", "--players", "human,human", "--delay-ms", "0"],
        "0\n1\n36\n1\n0\n1\n0\n",
    ));
    assert!(output.contains("Explosion 1: field 0 spreads to [1, 4, 5]."));
    assert!(!output.contains("Explosion 2:"));
    assert!(output.contains("0:1/3")); // intermediate board before explosion
    assert!(output.contains("1:1/4")); // exact FIFO terminal board
    assert!(output.contains("Atoms: P1=7 P2=0 (out)"));
    assert!(output.contains("Player 1 wins after 7 moves!"));
    assert!(!output.contains('\x1b')); // redirected output must not clear screens
}

#[test]
fn invalid_moves_stay_on_same_turn_and_quit() {
    let output = successful(run(
        &["--players", "human,human", "--no-animate"],
        "abc\n999\n?\n0\n0\n1\nq\n",
    ));
    assert!(output.contains("Enter a valid field number shown on the board."));
    assert!(output.contains("Legal fields: 0 1"));
    assert!(output.contains("Field 0 belongs to an opponent; try again."));
    assert!(output.contains("Player 2 places an atom on field 1."));
    assert!(output.contains("Game ended."));
    assert!(!output.contains("Player 2 places an atom on field 0."));
}

#[test]
fn eof_is_safe_and_all_six_player_types_are_accepted() {
    let output = successful(run(
        &[
            "--size",
            "7",
            "--players",
            "human,weak,medium,strong,human,human",
        ],
        "",
    ));
    assert!(output.contains("radius 7 | 6 players"));
    assert!(output.contains("Player 2: Weak"));
    assert!(output.contains("Player 3: Medium"));
    assert!(output.contains("Player 4: Strong"));
    assert!(output.contains("168:  -"));
    assert!(output.contains("End of input. Game ended."));
}

#[test]
fn real_computer_turn_and_safe_eof() {
    let output = successful(run(
        &["--size", "3", "--players", "weak,human", "--no-animate"],
        "",
    ));
    assert!(output.contains("Player 1 (Weak) chooses field"));
    assert!(output.contains("Player 1 places an atom on field"));
    assert!(output.contains("Player 2: field number"));
    assert!(output.contains("End of input."));
}

#[test]
fn two_computers_play_to_completion_with_ordered_fifo_events() {
    let output = successful(run(
        &["--size", "3", "--players", "weak,weak", "--no-animate"],
        "",
    ));
    assert!(output.contains("Explosion 1:"));
    assert!(output.contains("Explosion 2:"));
    assert!(output.contains("FIFO explosion(s)."));
    assert!(output.contains(" wins after "));
}

#[test]
fn invalid_config_rejected_without_game() {
    for args in [
        vec!["--size", "2"],
        vec!["--size", "8"],
        vec!["--players", "human"],
        vec!["--players", "human,weak,medium,strong,human,human,human"],
        vec!["--players", "human,random"],
        vec!["--delay-ms", "5001"],
        vec!["--size"],
        vec!["--unknown"],
    ] {
        let output = run(&args, "");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
        assert!(String::from_utf8_lossy(&output.stderr).contains("Use --help"));
    }
    let output = successful(run(&["--help"], ""));
    assert!(output.contains("Usage: spreat"));
}

#[test]
fn coordinate_input_preserves_numeric_fifo_trace() {
    // Field IDs 0, 1 and 36 on radius 3 are a4, a5 and g4.
    let output = successful(run(
        &["--size", "3", "--players", "human,human", "--delay-ms", "0"],
        "A4\na5\ng4\na5\na4\na5\na4\n",
    ));
    assert!(output.contains("Explosion 1: field 0 spreads to [1, 4, 5]."));
    assert!(!output.contains("Explosion 2:"));
    assert!(output.contains("1:1/4"));
    assert!(output.contains("Player 1 wins after 7 moves!"));
}
