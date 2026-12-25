//! A reader that only pretends, to work on the window without a game and without voices.
//!
//! ```bash
//! export LOCUTURA_HOME=/tmp/pretend
//! cargo run -p locutura-window --example pretend_reader &      # or with `fresh` or `unmarked` at the end
//! cargo run -p locutura-window
//! ```
//!
//! Every Enter in its terminal is the shortcut for the panel.

use std::process::ExitCode;
use std::{io, thread};

use locutura_protocol::News;
use locutura_window::testing::{Scene, Stage};

fn main() -> ExitCode {
    let scene = Scene::named(&std::env::args().nth(1).unwrap_or_default());
    let stage = match Stage::open(scene) {
        Ok(stage) => stage,
        #[allow(clippy::print_stderr)]
        Err(why) => {
            eprintln!("The pretend reader could not start: {why}.");
            return ExitCode::FAILURE;
        }
    };
    let keyboard = stage.clone();
    thread::spawn(move || {
        for _ in io::stdin().lines() {
            keyboard.tell(News::TogglePanel);
        }
    });
    if scene == Scene::Playing {
        stage.play();
    } else {
        stage.wait();
    }
    ExitCode::SUCCESS
}
