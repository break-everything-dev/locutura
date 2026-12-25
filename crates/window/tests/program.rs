//! Starts the program itself, as people do, next to a pretend reader.

use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs, thread};

use locutura_window::testing::{Scene, Stage};

fn main() -> ExitCode {
    let home = env::temp_dir().join(format!("locutura-program-{}", std::process::id()));
    // SAFETY: there is only this thread so far.
    #[allow(unsafe_code)]
    unsafe {
        env::set_var("LOCUTURA_HOME", &home);
    }
    let result = it_opens_and_there_is_only_one_of_it(&home);
    let _ = fs::remove_dir_all(home);
    #[allow(clippy::print_stderr)]
    if let Err(why) = result {
        eprintln!("The program does not start as it should: {why}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn it_opens_and_there_is_only_one_of_it(home: &Path) -> Result<(), String> {
    let stage = Stage::open(Scene::Playing).map_err(|why| why.to_string())?;
    let said = home.join("said.txt");
    let file = fs::File::create(&said).map_err(|why| why.to_string())?;
    let mut first = start(Stdio::from(file))?;
    // Only a window with pages in it asks for the games.
    let opened = within(Duration::from_secs(60), || stage.letters().contains(r#""do":"profiles""#));
    let second = start(Stdio::null())?.wait().map_err(|why| why.to_string())?;
    let still_there = first.try_wait().is_ok_and(|end| end.is_none());
    let _ = first.kill();
    let _ = first.wait();
    let said = fs::read_to_string(said).unwrap_or_default();
    let complaints: Vec<_> =
        said.lines().filter(|line| line.contains(".qml") || line.contains("failed to load")).collect();
    match () {
        () if !complaints.is_empty() => Err(complaints.join("\n")),
        () if !opened => Err(format!("no page has asked for anything. It said: {said}")),
        () if !second.success() || !still_there => {
            Err("a second start has to bring the first one forward".into())
        }
        () => Ok(()),
    }
}

fn start(says: Stdio) -> Result<std::process::Child, String> {
    let mut program = Command::new(env!("CARGO_BIN_EXE_locutura-window"));
    program.env("QT_FORCE_STDERR_LOGGING", "1").stderr(says).spawn().map_err(|why| why.to_string())
}

fn within(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let begun = Instant::now();
    while begun.elapsed() < limit {
        if done() {
            return true;
        }
        thread::sleep(Duration::from_millis(50));
    }
    false
}
