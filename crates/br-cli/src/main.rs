//! `br`: headless front end to the engine. Commands are added as the engine
//! gains the matching capability (`probe`, then `record` and `export`).

#![forbid(unsafe_code)]
// A CLI reports to the terminal.
#![allow(clippy::print_stdout, clippy::print_stderr)]

mod probe;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "br", version, about = "Better Record command line")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Show the clock, DPI awareness, displays and capturable windows.
    Probe {
        /// Print machine-readable JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Probe { json } => probe::run(json),
    }
}
