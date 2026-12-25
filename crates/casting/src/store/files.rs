//! Reading with a limit, writing in one step.

use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};

use tempfile::NamedTempFile;

use super::StoreError;

/// The text of a file, unless it is larger than `limit` kilobytes.
pub fn read(file: &Path, limit: u64) -> Result<String, StoreError> {
    let disk = |why| StoreError::Disk { doing: "read", file: file.to_owned(), why };
    let mut text = Vec::new();
    let most = limit * 1024;
    // The size that the system claims is not asked for: the file may grow, or not be a file at all.
    File::open(file).and_then(|opened| opened.take(most + 1).read_to_end(&mut text)).map_err(disk)?;
    if text.len() as u64 > most {
        return Err(StoreError::TooLarge { file: file.to_owned(), limit });
    }
    // Windows' editor used to put a mark in front of the text.
    let text = text.strip_prefix(b"\xef\xbb\xbf").map(<[u8]>::to_vec).unwrap_or(text);
    String::from_utf8(text).map_err(|_| StoreError::Broken {
        file: file.to_owned(),
        what: "It is not text in UTF-8.".to_owned(),
    })
}

/// Puts the text in place of whatever is there.
pub fn replace(file: &Path, text: &str) -> Result<(), StoreError> {
    let disk = |why| StoreError::Disk { doing: "write", file: file.to_owned(), why };
    prepared(file, text).and_then(|new| new.persist(file).map_err(|failed| failed.error)).map_err(disk)?;
    Ok(())
}

/// Puts the text into a new file. Says `false`, and changes nothing, if there is one already.
pub fn create(file: &Path, text: &str) -> Result<bool, StoreError> {
    let disk = |why| StoreError::Disk { doing: "write", file: file.to_owned(), why };
    match prepared(file, text).map_err(disk)?.persist_noclobber(file) {
        Ok(_) => Ok(true),
        Err(taken) if taken.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(failed) => Err(disk(failed.error)),
    }
}

/// The text, safely on the disk in a file next to the one that it is meant for.
fn prepared(file: &Path, text: &str) -> std::io::Result<NamedTempFile> {
    let folder = file.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let mut new = tempfile::Builder::new().prefix(".locutura-").suffix(".tmp").tempfile_in(folder)?;
    new.write_all(text.as_bytes())?;
    new.as_file().sync_all()?;
    Ok(new)
}
