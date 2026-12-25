//! Runs `tests/qml`: the real window without a screen, against the pretend reader.
//!
//! `cargo test -p locutura-window --test window -- Cast` runs what is about the cast.

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

fn main() -> ExitCode {
    let home = env::temp_dir().join(format!("locutura-window-tests-{}", std::process::id()));
    // SAFETY: there is only this thread so far.
    #[allow(unsafe_code)]
    unsafe {
        env::set_var("LOCUTURA_HOME", &home);
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/qml");
    let code = locutura_window::testing::run_qml_tests(&folder, env::args());
    let _ = fs::remove_dir_all(home);
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
