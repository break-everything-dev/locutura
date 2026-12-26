//! The voices of Windows. They need nothing, and every computer has other ones.

// Tested everywhere, but only Windows needs it.
#[cfg(any(windows, test))]
mod wav;
#[cfg(windows)]
mod windows;

use crate::{Engine, EngineInfo, SpeechError};

pub(crate) const ID: &str = "system";

/// Nothing where the system has no voices that we know how to use.
pub(crate) fn info() -> Option<EngineInfo> {
    cfg!(windows).then(|| EngineInfo {
        id: ID,
        name: "Windows",
        summary: "The voices that Windows has installed, in the languages it has them for. Few, but they need no \
                  download.",
        credit: "",
        voices: Vec::new(),
        files: Vec::new(),
        voice_files: Vec::new(),
        needs_runtime: false,
    })
}

#[cfg(windows)]
pub(crate) fn open() -> Result<Box<dyn Engine>, SpeechError> {
    Ok(Box::new(windows::System::open()?))
}

#[cfg(not(windows))]
pub(crate) fn open() -> Result<Box<dyn Engine>, SpeechError> {
    Err(SpeechError::NoSuchEngine(ID.to_owned()))
}
