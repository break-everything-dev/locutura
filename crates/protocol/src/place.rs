//! Where the reader keeps its things, and where its clients find it.

use std::env;
use std::path::{Path, PathBuf};

/// The folder with everything that Locutura keeps: settings, profiles, voices.
///
/// `LOCUTURA_HOME` moves it, for instance onto a stick, and gives tests one of their own.
pub fn home() -> PathBuf {
    folder("LOCUTURA_HOME").or_else(usual_home).unwrap_or_else(|| env::temp_dir().join("locutura"))
}

/// Where the reader listens: a named pipe on Windows, a socket in the file system elsewhere.
///
/// It is made from [`home`], which every user has to themselves. So two users never meet, and a reader
/// with another home is another reader.
pub fn address() -> PathBuf {
    address_for(&home())
}

fn address_for(home: &Path) -> PathBuf {
    let name = format!("locutura-{:08x}", checksum(home));
    if cfg!(windows) {
        return PathBuf::from(format!(r"\\.\pipe\{name}"));
    }
    // The system empties this folder when the user logs out, and nobody else may look into it.
    folder("XDG_RUNTIME_DIR").unwrap_or_else(|| home.to_owned()).join(name + ".sock")
}

#[cfg(windows)]
fn usual_home() -> Option<PathBuf> {
    folder("LOCALAPPDATA").map(|local| local.join("Locutura"))
}

#[cfg(not(windows))]
fn usual_home() -> Option<PathBuf> {
    folder("XDG_DATA_HOME")
        .or_else(|| folder("HOME").map(|home| home.join(".local/share")))
        .map(|data| data.join("locutura"))
}

fn folder(variable: &str) -> Option<PathBuf> {
    env::var_os(variable).filter(|value| !value.is_empty()).map(PathBuf::from)
}

/// FNV-1a. The standard library's hasher may change between compilers, and reader and window have to
/// come to the same result.
fn checksum(path: &Path) -> u32 {
    let bytes = path.as_os_str().as_encoded_bytes();
    bytes.iter().fold(0x811c_9dc5, |sum, byte| (sum ^ u32::from(*byte)).wrapping_mul(0x0100_0193))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_an_address_of_their_own_that_does_not_change() {
        let (ada, ben) = (address_for(Path::new("/home/ada")), address_for(Path::new("/home/ben")));
        assert_ne!(ada, ben);
        assert_eq!(ada, address_for(Path::new("/home/ada")));
    }

    #[test]
    fn the_address_fits_into_what_systems_allow() {
        // A socket's path may have 104 bytes on some systems.
        let name = address_for(Path::new("/a/very/long/home"));
        assert!(name.file_name().unwrap().len() < 30, "{name:?}");
    }
}
