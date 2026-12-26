//! Starting the reader, which lies next to the window.

use std::env;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Starts `locutura service` and leaves it to itself: it goes on when the window ends.
pub fn start_reader() -> Result<(), String> {
    let program = beside_us().ok_or_else(|| {
        "The reader is missing: there is no program “locutura” next to this one. Install Locutura again."
            .to_owned()
    })?;
    let mut command = Command::new(program);
    command.arg("service").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    apart(&mut command);
    command.spawn().map(drop).map_err(|why| format!("The reader could not be started: {why}."))
}

/// Has the program that knows how to do it delete everything that Locutura has stored, and waits for that. This
/// window stays, to say how it went.
pub fn remove_everything(keep_profiles: bool) -> Result<(), String> {
    let program = beside_us().ok_or_else(|| {
        "Nothing has been deleted: there is no program “locutura” next to this one, which knows what there is."
            .to_owned()
    })?;
    let mut command = Command::new(program);
    command.args(["uninstall", "--yes", "--asked-by-window"]).stdin(Stdio::null());
    if keep_profiles {
        command.arg("--keep-profiles");
    }
    apart(&mut command);
    let done = command.output().map_err(|why| format!("Nothing has been deleted: {why}."))?;
    if done.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&done.stderr).trim().to_owned();
    Err(if why.is_empty() { "Not everything could be deleted.".to_owned() } else { why })
}

fn beside_us() -> Option<PathBuf> {
    let name = format!("locutura{}", env::consts::EXE_SUFFIX);
    let program = env::current_exe().ok()?.with_file_name(name);
    program.is_file().then_some(program)
}

#[cfg(windows)]
fn apart(command: &mut Command) {
    use std::os::windows::process::CommandExt as _;
    /// Without it, a black window of the console would appear over the game.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn apart(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;
    // A group of its own, so that Ctrl+C in a terminal that started the window does not end the reading.
    command.process_group(0);
}
