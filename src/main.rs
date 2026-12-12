//! The `roll` executable: reads the flags and starts the command line, the
//! REPL, the TUI or the 3D window.

#[allow(clippy::pedantic)]
mod cli;
#[allow(clippy::pedantic)]
mod gui;
#[allow(clippy::pedantic)]
mod shared;
#[allow(clippy::pedantic)]
mod tui;

use clap::Parser;
use cli::Cli;
use cli::oneshot::{HandleOptions, handle_expression, report_parse_error};

fn run_gui(input: &str) {
    let initial = (!input.is_empty()).then(|| input.to_string());
    if let Err(e) = gui::run(initial) {
        eprintln!("3D dice error: {e}");
        std::process::exit(1);
    }
}

fn main() {
    let cli = Cli::parse();
    let mut rng = rand::rng();
    let sims = cli::sims_from_env();
    let query = cli.query();

    // -- REPL mode --

    if cli.repl {
        cli::repl::run(&mut rng);
        return;
    }

    let input = cli.expression.join(" ");

    // -- TUI mode --

    if cli.tui {
        let expr = if input.is_empty() {
            None
        } else {
            Some(input.as_str())
        };
        if let Err(e) = tui::run(expr) {
            eprintln!("TUI error: {e}");
            std::process::exit(1);
        }
        return;
    }

    // -- 3D dice window --

    if cli.gui {
        run_gui(&input);
        return;
    }

    if input.is_empty() {
        eprintln!("Provide a dice expression. Use --help for usage.");
        std::process::exit(1);
    }

    let options = HandleOptions {
        dist: cli.dist,
        query,
        sims,
    };
    if let Err(e) = handle_expression(&input, options, &mut rng) {
        report_parse_error(&input, &e);
        std::process::exit(1);
    }
}
