//! `--repl`: roll one expression per line until `quit`, `exit` or end of
//! input.

use std::io::Write as _;

use super::oneshot::{HandleOptions, handle_expression, report_parse_error};
use super::sims_from_env;

pub(crate) fn run(rng: &mut impl rand::Rng) {
    println!("Roll REPL — type a dice expression or 'quit' to exit.");
    let stdin = std::io::stdin();
    loop {
        print!("> ");
        std::io::stdout().flush().ok();
        let mut line = String::new();
        if stdin.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line == "quit" || line == "exit" {
            break;
        }
        let options = HandleOptions {
            dist: false,
            query: None,
            sims: sims_from_env(),
        };
        if let Err(e) = handle_expression(line, options, rng) {
            report_parse_error(line, &e);
        }
    }
}
