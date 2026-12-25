//! What is written down for whoever looks for a mistake.
//!
//! Never the text of the game, the title of a window or a path, unless somebody has asked for `debug`: people
//! send these files to strangers.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tracing_subscriber::filter::LevelFilter;

/// The variable that says how much is written: off, error, warn, info or debug.
pub const VARIABLE: &str = "LOCUTURA_LOG";
/// Bytes. When a file has reached this size, it takes the place of the old one, and a new one begins.
const LARGEST: u64 = 512 * 1024;

/// Begins to write into that folder. `level` is what [`VARIABLE`] says; without it, only warnings are written.
/// The file is made with the first line, so usually there is none.
pub fn begin(folder: &Path, level: Option<&str>) {
    let level = level.and_then(|level| level.parse().ok()).unwrap_or(LevelFilter::WARN);
    let book = Book { file: folder.join("locutura.log"), open: None };
    let log = tracing_subscriber::fmt()
        .with_max_level(level)
        .with_ansi(false)
        .with_target(false)
        .with_writer(Mutex::new(book))
        .try_init();
    if log.is_err() {
        // Somebody has begun already, as happens in tests.
    }
}

/// A file that never becomes too large.
struct Book {
    file: PathBuf,
    open: Option<(File, u64)>,
}

impl Write for Book {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.open.as_ref().is_some_and(|(_, length)| *length > LARGEST) {
            self.open = None;
            fs::rename(&self.file, self.file.with_extension("old.log"))?;
        }
        if self.open.is_none() {
            if let Some(folder) = self.file.parent() {
                fs::create_dir_all(folder)?;
            }
            let file = OpenOptions::new().create(true).append(true).open(&self.file)?;
            let length = file.metadata()?.len();
            self.open = Some((file, length));
        }
        let Some((file, length)) = &mut self.open else { return Ok(0) };
        let count = file.write(bytes)?;
        *length += count as u64;
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.open.as_mut().map_or(Ok(()), |(file, _)| file.flush())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_made_when_it_is_needed_and_never_becomes_too_large() {
        let home = tempfile::tempdir().unwrap();
        let mut book = Book { file: home.path().join("locutura.log"), open: None };
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
        for _ in 0..3000 {
            book.write_all(&[b'x'; 1000]).unwrap();
        }
        let sizes: Vec<u64> =
            fs::read_dir(home.path()).unwrap().map(|file| file.unwrap().metadata().unwrap().len()).collect();
        assert_eq!(sizes.len(), 2);
        assert!(sizes.iter().all(|&size| size <= LARGEST + 1000), "{sizes:?}");
    }
}
