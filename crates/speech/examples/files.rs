//! Lists the files that an engine needs, for a script that fetches them: checksum, place in the folder of the
//! engine, address.
//!
//! ```text
//! cargo run -p locutura-speech --example files -- ENGINE [HOW MANY VOICES]
//! ```
#![allow(clippy::print_stdout, reason = "that is what it is for")]

use std::{env, error::Error};

use locutura_speech::catalogue;

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let id = arguments.next().unwrap_or_default();
    let voices = arguments.next().map_or(Ok(usize::MAX), |number| number.parse())?;
    let engine = catalogue().iter().find(|engine| engine.id == id).ok_or("There is no such engine.")?;
    for file in engine.files.iter().chain(engine.voice_files.iter().take(voices)) {
        let (repository, revision) = (file.repository, file.revision);
        println!(
            "{} {} https://huggingface.co/{repository}/resolve/{revision}/{}",
            file.sha256, file.file, file.file
        );
    }
    Ok(())
}
