//! What is kept on disk: a file for each game, and the settings.
//!
//! Three promises. A file is replaced in one step, so that a power cut leaves the old one or the new one
//! and never half of both. A file that cannot be read is reported and never written over. And a profile
//! from a stranger can do no harm, whatever is in it.

mod file_names;
mod files;
mod folders;
mod layout;
mod limits;
mod profiles;
mod settings;

use std::{io, path::PathBuf};

use thiserror::Error;

pub use file_names::numbered;
pub use folders::Folders;
pub use limits::{LONGEST_NAME, MOST_CHARACTERS, MOST_MANNERS};
pub use profiles::{Profiles, Shelf};
pub use settings::{LoadedSettings, SettingsFile};

pub(crate) use file_names::from_title;

/// Why something could not be read or kept.
#[derive(Debug, Error)]
pub enum StoreError {
    /// The system does not say where files belong.
    #[error("The system does not say where your files belong. Set LOCUTURA_HOME to a folder for them.")]
    NoHome,
    /// There is no such profile.
    #[error("There is no profile ‘{0}’.")]
    NoSuchProfile(String),
    /// A name that leads somewhere else or that a file cannot have.
    #[error("‘{0}’ cannot be the name of a profile, because no file can be called that.")]
    BadName(String),
    /// The disk or the rights to it.
    #[error("Could not {doing} {}: {why}.", .file.display())]
    Disk {
        /// "read", "write" and so on.
        doing: &'static str,
        /// Which file or folder.
        file: PathBuf,
        /// What the system says.
        #[source]
        why: io::Error,
    },
    /// Far more than a profile or settings can need.
    #[error("{} is larger than {limit} KB and has not been read. It can hardly be a file of Locutura.", .file.display())]
    TooLarge {
        /// Which file.
        file: PathBuf,
        /// What is allowed.
        limit: u64,
    },
    /// Something is written wrongly.
    #[error("{} has a mistake. {what} It has been left as it is: correct it, or delete it.", .file.display())]
    Broken {
        /// Which file.
        file: PathBuf,
        /// Where, and what is wrong, as sentences.
        what: String,
    },
    /// Something that was to be kept makes no sense.
    #[error("This cannot be kept. {0}")]
    Nonsense(String),
}

/// Reads a file's text and says in which line a mistake is.
fn parse<T: serde::de::DeserializeOwned>(text: &str, file: &std::path::Path) -> Result<T, StoreError> {
    toml_edit::de::from_str(text).map_err(|mistake| {
        let line = mistake.span().map(|span| text[..span.start.min(text.len())].matches('\n').count() + 1);
        let place = line.map(|line| format!("Line {line}: ")).unwrap_or_default();
        StoreError::Broken { file: file.to_owned(), what: format!("{place}{}.", mistake.message().trim()) }
    })
}
