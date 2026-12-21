//! `br`: headless front end to the engine. Commands are added as the engine
//! gains the matching capability (`probe`, `record`, `export`).

#![forbid(unsafe_code)]
// A CLI reports to the terminal.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::process::ExitCode;

fn main() -> ExitCode {
    match std::env::args().nth(1).as_deref() {
        None | Some("--version" | "-V") => {
            println!("br {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("br: unknown command `{other}`");
            ExitCode::from(2)
        }
    }
}
