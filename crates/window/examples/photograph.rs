//! Takes pictures of every page, of the panel and of the marking, without a screen.
//!
//! ```bash
//! QT_QPA_PLATFORM=offscreen cargo run -p locutura-window --example photograph -- /tmp/pictures
//! ```
//!
//! After the folder a part of a name, such as `cast`, takes only those.

use std::path::Path;
use std::process::ExitCode;
use std::{env, fs};

fn main() -> ExitCode {
    let mut arguments = env::args().skip(1);
    let pictures = arguments.next().unwrap_or_else(|| "pictures".into());
    if let Err(why) = fs::create_dir_all(&pictures) {
        #[allow(clippy::print_stderr)]
        {
            eprintln!("The folder {pictures} cannot be made: {why}.");
        }
        return ExitCode::FAILURE;
    }
    let home = env::temp_dir().join(format!("locutura-photographs-{}", std::process::id()));
    // SAFETY: there is only this thread so far.
    #[allow(unsafe_code)]
    unsafe {
        env::set_var("LOCUTURA_HOME", &home);
        env::set_var("LOCUTURA_PICTURES", fs::canonicalize(&pictures).unwrap_or(pictures.into()));
        env::set_var("LOCUTURA_PICTURES_OF", arguments.next().unwrap_or_default());
    }
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/photos");
    let code = locutura_window::testing::run_qml_tests(&folder, env::args().take(1));
    let _ = fs::remove_dir_all(home);
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
