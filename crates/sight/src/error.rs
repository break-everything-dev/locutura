use std::path::PathBuf;

use locutura_onnx::OnnxError;
use thiserror::Error;

/// Why nothing can be read.
#[derive(Debug, Error)]
pub enum SightError {
    /// One of the networks is missing, damaged or failed.
    #[error(transparent)]
    Network(#[from] OnnxError),
    /// The list of letters that belongs to a network.
    #[error("The letters that a network knows could not be read from {}: {why} Fetch the file again in the settings.", path.display())]
    Letters {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        why: String,
    },
}
