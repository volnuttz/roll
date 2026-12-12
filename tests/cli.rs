//! The `roll` executable's output and exit status.

use std::process::{Command, Output};

fn roll(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_roll"))
        .args(args)
        .output()
        .expect("run roll")
}

#[test]
fn a_roll_prints_the_breakdown_and_total() {
    let output = roll(&["2d6+3"]);
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.starts_with("2d6+3 => ["), "{stdout}");
}

#[test]
fn an_exact_probability_is_printed_as_a_percentage() {
    let output = roll(&["d20", "--prob-ge", "15"]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "P(1d20 >= 15) = 30.0000% (exact)\n"
    );
}

#[test]
fn a_bad_expression_fails() {
    let output = roll(&["2x9"]);
    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .starts_with("Error: ")
    );
}

#[test]
fn stats_and_json_are_not_options() {
    for flag in ["--stats", "--json"] {
        assert!(
            !roll(&["d20", flag]).status.success(),
            "{flag} was accepted"
        );
    }
}

#[test]
fn the_window_flag_is_gui() {
    let help = String::from_utf8(roll(&["--help"]).stdout).unwrap();
    assert!(help.contains("-g, --gui"), "{help}");

    // A conflicting flag stops before any window opens. An unknown flag would
    // fail with "unexpected argument" instead of a conflict.
    for flag in ["--gui", "-g"] {
        let output = roll(&[flag, "--repl"]);
        assert!(!output.status.success(), "{flag}");
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("cannot be used with"), "{flag}: {stderr}");
    }
}
