//! Where clients find the reader, and where the window keeps what only it has to remember.

use std::env;
use std::path::{self, Path, PathBuf};

/// The folder with the settings.
///
/// `LOCUTURA_HOME` moves it, for instance onto a stick, and gives tests one of their own.
pub fn home() -> PathBuf {
    told_by(|name| env::var_os(name).map(PathBuf::from), cfg!(windows))
}

/// Where the reader listens: a named pipe on Windows, a socket in the file system elsewhere.
///
/// It is made from [`home`], which every user has to themselves. So two users never meet, and a reader
/// with another home is another reader.
pub fn address() -> PathBuf {
    address_for(&home())
}

fn told_by(variable: impl Fn(&str) -> Option<PathBuf>, windows: bool) -> PathBuf {
    if let Some(home) = variable("LOCUTURA_HOME").filter(|home| !home.as_os_str().is_empty()) {
        // Reader and window may be started from different folders.
        return path::absolute(&home).unwrap_or(home);
    }
    let folder = |name: &str| variable(name).filter(|folder| folder.is_absolute());
    let usual = if windows {
        folder("LOCALAPPDATA")
    } else {
        folder("XDG_CONFIG_HOME").or_else(|| folder("HOME").map(|home| home.join(".config")))
    };
    // Without any of them the reader has nowhere to keep things, and will say so itself. This stands for a folder
    // that is not there: one that everybody can write to would be no place to meet.
    usual
        .unwrap_or_else(|| PathBuf::from(if windows { r"C:\nonexistent" } else { "/nonexistent" }))
        .join("locutura")
}

fn address_for(home: &Path) -> PathBuf {
    let name = format!("locutura-{:08x}", checksum(home));
    if cfg!(windows) {
        return PathBuf::from(format!(r"\\.\pipe\{name}"));
    }
    // The system empties this folder when the user logs out, and nobody else may look into it.
    let own = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).filter(|folder| folder.is_absolute());
    own.unwrap_or_else(|| home.to_owned()).join(name + ".sock")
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

    /// A complete path on the system that runs the test.
    fn root(rest: &str) -> PathBuf {
        PathBuf::from(if cfg!(windows) { "C:/" } else { "/" }).join(rest)
    }

    #[test]
    fn one_variable_moves_everything() {
        let home = told_by(|name| Some(root(if name == "LOCUTURA_HOME" { "stick" } else { "home" })), false);
        assert_eq!(home, root("stick"));
    }

    #[test]
    fn the_settings_are_where_people_look_for_them() {
        let only = |wanted: &'static str| move |name: &str| (name == wanted).then(|| root("ada"));
        assert_eq!(told_by(only("HOME"), false), root("ada").join(".config").join("locutura"));
        assert_eq!(told_by(only("LOCALAPPDATA"), true), root("ada").join("locutura"));
    }

    #[test]
    fn without_a_home_nobody_meets_where_everybody_can_write() {
        for windows in [false, true] {
            let nowhere = told_by(|_| None, windows);
            assert!(!nowhere.starts_with(env::temp_dir()) && !nowhere.exists(), "{nowhere:?}");
        }
    }

    #[test]
    fn everybody_has_an_address_of_their_own_that_does_not_change() {
        let (ada, ben) = (address_for(&root("ada")), address_for(&root("ben")));
        assert_ne!(ada, ben);
        assert_eq!(ada, address_for(&root("ada")));
    }

    #[test]
    fn the_address_fits_into_what_systems_allow() {
        // A socket's path may have 104 bytes on some systems.
        let name = address_for(&root("a/very/long/home"));
        assert!(name.file_name().unwrap().len() < 30, "{name:?}");
    }
}
