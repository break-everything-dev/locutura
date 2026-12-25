//! `mock-game`: the made-up game in a window, or as pictures in a folder.

mod headless;
mod options;
mod puppet;
mod window;

use std::process::ExitCode;

use options::Options;

#[expect(clippy::print_stdout, reason = "somebody has asked for help")]
fn main() -> ExitCode {
    let outcome = Options::from_command_line().and_then(|options| match options {
        None => {
            print!("{}", options::HELP);
            Ok(())
        }
        Some(options) => match &options.headless {
            Some(folder) => headless::write(&options, folder),
            None => window::open(options),
        },
    });
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
