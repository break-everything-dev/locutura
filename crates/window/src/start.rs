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
