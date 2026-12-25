//! The program as players have it, on the window of the made-up game: real capture, real networks, real
//! voices. Only nobody listens.
//!
//! `scripts/check-whole.sh` fetches what it needs and runs it.
#![allow(clippy::unwrap_used)] // Everything in here is a test.

use std::env;
use std::io::{BufRead as _, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use locutura_protocol::News;
use locutura_testkit::Story;

/// Long enough for the whole story.
const LONGEST: Duration = Duration::from_secs(180);

fn locutura(arguments: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_locutura"));
    command.args(arguments);
    command
}

/// Runs a command to its end.
fn run(arguments: &[&str]) {
    let output = locutura(arguments).output().unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "locutura {}: {said}", arguments.join(" "));
}

/// A program that is ended together with the test, whatever happens.
struct Running(Child);

impl Running {
    fn start(command: &mut Command) -> Self {
        Self(command.stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::piped()).spawn().unwrap())
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The letters alone, as an ear hears them.
fn plain(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// Follows until that has been said, and returns every line with whoever said it.
fn follow_until(last: &str) -> Vec<(String, String)> {
    let mut follower = Running::start(&mut locutura(&["--json", "status", "--follow"]));
    let begun = Instant::now();
    let mut said: Vec<(String, String)> = Vec::new();
    for line in BufReader::new(follower.0.stdout.take().unwrap()).lines() {
        let Ok(News::Status { status }) = serde_json::from_str(&line.unwrap()) else { continue };
        let Some(line) = status.line else { continue };
        match said.last_mut() {
            Some((who, text)) if *who == line.who && line.text.starts_with(text.as_str()) => {
                *text = line.text;
            }
            _ => said.push((line.who, line.text)),
        }
        if said.last().is_some_and(|(_, text)| plain(text).ends_with(last)) || begun.elapsed() > LONGEST {
            break;
        }
    }
    said
}

#[test]
#[ignore = "needs a screen and the models"]
fn a_game_is_read_from_its_window_to_the_end() {
    let home = env::var("LOCUTURA_HOME").unwrap();
    let _ = std::fs::remove_dir_all(Path::new(&home).join("profiles"));
    let _ = std::fs::remove_file(Path::new(&home).join("settings.toml"));
    let program = Path::new(env!("CARGO_BIN_EXE_locutura"));
    let game = program.with_file_name(format!("mock-game{}", env::consts::EXE_SUFFIX));
    let _game = Running::start(Command::new(game).args(["--auto", "1500"]));
    let _reader = Running::start(&mut locutura(&["service", "--silent"]));
    thread::sleep(Duration::from_secs(2));
    run(&["settings", "reading.on_next", "finish_all"]);
    run(&["play", "--window", "Last Lamp"]);

    let story = Story::sample();
    let said = follow_until(&plain(&story.beats.last().unwrap().text));
    run(&["status"]);
    run(&["quit"]);

    // Where the text is, and how its letters look, is only found out while the first lines go by.
    let spoken: Vec<_> = story.beats.iter().filter(|beat| !plain(&beat.text).is_empty()).skip(3).collect();
    let is_said = |who: &str, text: &str| {
        said.iter().any(|(speaker, line)| speaker == who && plain(line) == plain(text))
    };
    let missing: Vec<&str> = spoken
        .iter()
        .filter(|beat| !is_said(beat.plate.as_deref().unwrap_or(""), &beat.text))
        .map(|beat| beat.text.as_str())
        .collect();
    println!(
        "{} of {} lines were said word for word by the right person",
        spoken.len() - missing.len(),
        spoken.len()
    );
    assert!(missing.len() * 10 <= spoken.len(), "not said: {missing:#?}\nsaid: {said:#?}");
}
