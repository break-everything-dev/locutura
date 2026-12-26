//! Puts everything together while a game runs.
//!
//! ```text
//! camera ─► eyes ─► desk ─► voice ─► loudspeaker
//!             ▲      │ ▲ └► scene (the whole picture, now and then)
//!             └──────┘ └── clients: the window, the command line
//! ```
//!
//! Each of them is a thread. What wakes whom, and the life of a game, is told in `docs/reader.md`.

mod bench;
mod client;
mod clock;
mod desk;
mod downloads;
mod eyes;
mod guard;
mod log;
mod photograph;
mod real;
pub mod rehearsal;
mod run;
mod runner;
mod scene;
mod service;
mod sound;
#[cfg(test)]
mod tests;
mod uninstall;
mod voice;
pub mod world;

pub use bench::{BenchError, Options as BenchOptions, Report, bench};
pub use run::{StartError, run, run_in};
pub use uninstall::{Belongings, Left};

/// Keeps ONNX Runtime from reporting to its maker. To be called as the first thing in every program that reads or
/// speaks, before there is a second thread. Without it the library is not opened.
pub fn silence_libraries() -> Result<(), locutura_platform::PlatformError> {
    locutura_platform::put_in_environment(&locutura_onnx::SILENCE)
}
