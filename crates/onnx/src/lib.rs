//! ONNX Runtime, opened once for the whole program.
//!
//! Reading and speaking both run small networks. The library that does it is a file that is opened while
//! the program runs, and it can be opened only once in a process. So neither of the two owns it: whoever
//! starts the program opens the [`Runtime`] and hands a copy to each.
//!
//! ```no_run
//! use std::path::Path;
//! use locutura_onnx::Runtime;
//!
//! let runtime = Runtime::open(Path::new("onnxruntime.dll"))?;
//! let network = runtime.network(Path::new("reader.onnx"), 1)?;
//! # Ok::<(), locutura_onnx::OnnxError>(())
//! ```

use std::{
    fmt,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

pub use ort;
use ort::{
    environment::Environment,
    ep::CPU,
    logging::LogLevel,
    session::{
        Session,
        builder::{GraphOptimizationLevel, SessionBuilder},
    },
};
use thiserror::Error;

/// ONNX Runtime lets a process make its environment once and never again.
static OPENED: Mutex<Option<Runtime>> = Mutex::new(None);

/// The opened library. Copies are cheap and all mean the same one.
#[derive(Clone)]
pub struct Runtime {
    environment: Environment,
    hoards: bool,
}

/// Why a network cannot be used.
#[derive(Debug, Error)]
pub enum OnnxError {
    /// The library itself.
    #[error("ONNX Runtime could not be opened from {}: {why} Fetch it again in the settings.", path.display())]
    Library {
        /// The file.
        path: PathBuf,
        /// What the system or the library said.
        why: String,
    },
    /// A file with a network.
    #[error("{} is not a network that can be used: {why} Fetch it again in the settings.", path.display())]
    Network {
        /// The file.
        path: PathBuf,
        /// What ONNX Runtime said.
        why: String,
    },
    /// A network that is part of the program.
    #[error("The network of {name} cannot be used: {why} Another version of ONNX Runtime may help.")]
    Embedded {
        /// Whose network.
        name: String,
        /// What ONNX Runtime said.
        why: String,
    },
    /// Something went wrong while it was running.
    #[error("A network stopped while it was running: {0}")]
    Run(String),
}

impl Runtime {
    /// Opens the library. If that has been done before, by whomever, the path does not matter any more
    /// and the same one is returned.
    pub fn open(library: &Path) -> Result<Self, OnnxError> {
        let mut opened = OPENED.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(runtime) = &*opened {
            return Ok(runtime.clone());
        }
        let failed = |why: String| OnnxError::Library { path: library.to_owned(), why: sentence(&why) };
        let environment = ort::init_from(library)
            .map_err(|error| failed(error.to_string()))?
            .with_name("locutura")
            // On Windows the library reports to Microsoft unless it is told not to. We collect nothing.
            .with_telemetry(false)
            .build()
            .map_err(|error| failed(error.to_string()))?;
        Ok(opened.insert(Self { environment, hoards: true }).clone())
    }

    /// The same library, but networks that it loads from now on give memory back after each run. Usually
    /// they keep the most that they have ever needed, which is faster for some and useless for others.
    pub fn frugal(mut self) -> Self {
        self.hoards = false;
        self
    }

    /// Loads a network. `threads` is how many it may use at once; one is right for everything small,
    /// because threads have to wait for each other.
    pub fn network(&self, file: &Path, threads: usize) -> Result<Session, OnnxError> {
        let load = || self.settings(threads)?.commit_from_file(file).map_err(|error| error.to_string());
        load().map_err(|why| OnnxError::Network { path: file.to_owned(), why: sentence(&why) })
    }

    /// Loads a network that is part of the program. `name` is for the message if that fails.
    pub fn embedded(&self, name: &str, network: &[u8], threads: usize) -> Result<Session, OnnxError> {
        let load = || self.settings(threads)?.commit_from_memory(network).map_err(|error| error.to_string());
        load().map_err(|why| OnnxError::Embedded { name: name.to_owned(), why: sentence(&why) })
    }

    fn settings(&self, threads: usize) -> Result<SessionBuilder, String> {
        let text = |error: ort::Error<_>| error.to_string();
        Session::builder(&self.environment)
            .map_err(|error| error.to_string())?
            .with_intra_threads(threads.max(1))
            .map_err(text)?
            .with_inter_threads(1)
            .map_err(text)?
            // Threads that wait for work would otherwise run in circles and burn what the game needs:
            // measured, a second thread costs more than twice the computing time.
            .with_intra_op_spinning(false)
            .map_err(text)?
            .with_inter_op_spinning(false)
            .map_err(text)?
            .with_optimization_level(GraphOptimizationLevel::All)
            .map_err(text)?
            .with_execution_providers([CPU::default().with_arena_allocator(self.hoards).build()])
            .map_err(text)?
            // Many networks carry leftovers that ONNX Runtime complains about at length.
            .with_log_level(LogLevel::Error)
            .map_err(text)
    }
}

impl fmt::Debug for Runtime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Runtime")
    }
}

impl From<ort::Error> for OnnxError {
    fn from(error: ort::Error) -> Self {
        Self::Run(sentence(&error.to_string()))
    }
}

/// What others report begins and ends as it likes. We put it between sentences of our own.
fn sentence(text: &str) -> String {
    let text = text.trim().trim_end_matches('.');
    format!("{text}.")
}
