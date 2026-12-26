//! The list of what has been checked. It lies in the folder of each package, in the format of `sha256sum`,
//! and says which file of which version is there without reading hundreds of megabytes again.

use std::fs;
use std::io;
use std::path::Path;

use super::PinnedFile;

const LIST: &str = "SHA256SUMS";

/// The files of a folder that had the right sum when they came.
pub struct Checked(Vec<String>);

impl Checked {
    /// The list of that folder. Without one, nothing has been checked.
    pub fn in_folder(folder: &Path) -> Self {
        let list = fs::read_to_string(folder.join(LIST)).unwrap_or_default();
        Self(list.lines().map(ToOwned::to_owned).collect())
    }

    /// Whether exactly this version of the file came.
    pub fn has(&self, file: &PinnedFile) -> bool {
        self.0.contains(&line_of(file))
    }

    /// Adds a file, instead of another version of it.
    pub fn add(folder: &Path, file: &PinnedFile) -> io::Result<()> {
        let Self(mut lines) = Self::in_folder(folder);
        let line = line_of(file);
        let place = &line[file.sha256.len()..];
        lines.retain(|known| !known.ends_with(place));
        lines.push(line);
        lines.sort();
        let new = folder.join(format!("{LIST}.new"));
        fs::write(&new, lines.join("\n") + "\n")?;
        fs::rename(new, folder.join(LIST))
    }
}

fn line_of(file: &PinnedFile) -> String {
    // The same on every system, so that a folder can be passed on.
    format!("{}  {}", file.sha256, file.place.to_string_lossy().replace('\\', "/"))
}
