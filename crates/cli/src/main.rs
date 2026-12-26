//! The program `locutura`: everything that the reader can do, in plain words.

mod arguments;
mod client;
mod commands;
mod show;

use std::io::{self, Write as _};
use std::process::ExitCode;

use arguments::{Arguments, Command};
use clap::Parser as _;
use client::Trouble;

fn main() -> ExitCode {
    // If this ever fails, so does whatever needs the library, and says why.
    let _ = locutura_reader::silence_libraries();
    let arguments = Arguments::parse();
    let done = match arguments.command {
        Command::Service { silent } => locutura_reader::run(silent).map_err(|error| error.to_string().into()),
        Command::Bench(options) => commands::bench(options, arguments.json),
        Command::Quit => commands::quit(),
        Command::Uninstall { keep_profiles, yes, asked_by_window } => {
            commands::uninstall(keep_profiles, yes, asked_by_window)
        }
        command => commands::run(command, arguments.json),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(trouble) => {
            let _ = writeln!(io::stderr(), "{trouble}");
            // 2 is what a command that makes no sense ends with.
            ExitCode::from(if matches!(trouble, Trouble::NotRunning) { 3 } else { 1 })
        }
    }
}
