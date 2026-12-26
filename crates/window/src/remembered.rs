//! What only the window has to remember. Everything that matters for the reading is in the settings, which
//! belong to the reader.

use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};

/// What only the window has to remember.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Remembered {
    /// Whether the first steps have been taken, or left out.
    pub settled_in: bool,
    /// Whether the player has been told that closing the window does not end the reading.
    pub told_about_closing: bool,
    /// Where the panel was put, from the left and the top of all screens.
    pub panel: Option<(i32, i32)>,
    #[serde(skip)]
    file: Option<PathBuf>,
}

impl Remembered {
    /// Reads `window.json` in the folder. A file that is missing or broken is as good as an empty one: the
    /// worst that happens is that the panel appears where it did at first.
    pub fn load(folder: &Path) -> Self {
        let file = folder.join("window.json");
        let read = fs::read(&file).ok().and_then(|text| serde_json::from_slice(&text).ok());
        Self { file: Some(file), ..read.unwrap_or_default() }
    }

    /// The same, but it is not written down from now on.
    pub fn without_a_file(self) -> Self {
        Self { file: None, ..self }
    }

    /// Writes it down again.
    pub fn save(&self) -> io::Result<()> {
        let Some(file) = &self.file else { return Ok(()) };
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        // Whole or not at all, even if the computer is switched off now.
        let draft = file.with_extension("json.new");
        fs::write(&draft, serde_json::to_vec_pretty(self)?)?;
        fs::rename(draft, file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_remembered_is_there_the_next_time() {
        let folder = std::env::temp_dir().join(format!("locutura-window-{}", std::process::id()));
        let mut remembered = Remembered::load(&folder);
        assert!(!remembered.settled_in);
        remembered.settled_in = true;
        remembered.panel = Some((-40, 12));
        remembered.save().unwrap();
        assert_eq!(Remembered::load(&folder), remembered);
        fs::write(folder.join("window.json"), "{ torn").unwrap();
        assert!(!Remembered::load(&folder).settled_in);
        fs::remove_dir_all(folder).unwrap();
    }
}
