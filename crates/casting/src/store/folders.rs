use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

use super::StoreError;

/// Where Locutura keeps what it has to keep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    data: PathBuf,
    config: PathBuf,
}

impl Folders {
    /// `LOCUTURA_HOME` if it is set, for everything. Otherwise what is usual: `%LOCALAPPDATA%\locutura`
    /// on Windows, `~/.local/share/locutura` and `~/.config/locutura` elsewhere.
    pub fn usual() -> Result<Self, StoreError> {
        Self::told_by(|name| std::env::var_os(name), cfg!(windows))
    }

    /// Everything in one folder.
    pub fn within(home: &Path) -> Self {
        Self { data: home.to_owned(), config: home.to_owned() }
    }

    /// Profiles, voices and models.
    pub fn data(&self) -> &Path {
        &self.data
    }

    /// One file for each game.
    pub fn profiles(&self) -> PathBuf {
        self.data.join("profiles")
    }

    /// The file with the settings.
    pub fn settings(&self) -> PathBuf {
        self.config.join("settings.toml")
    }

    fn told_by(variable: impl Fn(&str) -> Option<OsString>, windows: bool) -> Result<Self, StoreError> {
        // A path that is not complete would mean another folder each time.
        let folder = |name: &str| variable(name).map(PathBuf::from).filter(|path| path.is_absolute());
        if let Some(home) = variable("LOCUTURA_HOME").filter(|home| !home.is_empty()) {
            let home = std::path::absolute(&home).map_err(|_| StoreError::NoHome)?;
            return Ok(Self::within(&home));
        }
        if windows {
            return folder("LOCALAPPDATA")
                .map(|local| Self::within(&local.join("locutura")))
                .ok_or(StoreError::NoHome);
        }
        let usual = |name: &str, in_home: &str| {
            let folder = folder(name).or_else(|| Some(folder("HOME")?.join(in_home)));
            folder.map(|folder| folder.join("locutura")).ok_or(StoreError::NoHome)
        };
        Ok(Self {
            data: usual("XDG_DATA_HOME", ".local/share")?,
            config: usual("XDG_CONFIG_HOME", ".config")?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A complete path on the system that runs the test.
    fn root(rest: &str) -> String {
        format!("{}{rest}", if cfg!(windows) { "C:/" } else { "/" })
    }

    fn folders(variables: &[(&str, String)], windows: bool) -> Result<Folders, StoreError> {
        let find =
            |name: &str| variables.iter().find(|(known, _)| *known == name).map(|(_, value)| value.into());
        Folders::told_by(find, windows)
    }

    #[test]
    fn one_variable_moves_everything() {
        let folders = folders(&[("LOCUTURA_HOME", root("stick")), ("HOME", root("home"))], false).unwrap();
        assert_eq!(folders.profiles(), Path::new(&root("stick")).join("profiles"));
        assert_eq!(folders.settings(), Path::new(&root("stick")).join("settings.toml"));
    }

    #[test]
    fn otherwise_files_go_where_the_system_wants_them() {
        let on_windows = folders(&[("LOCALAPPDATA", root("local"))], true).unwrap();
        assert_eq!(on_windows, Folders::within(&Path::new(&root("local")).join("locutura")));
        let on_linux = folders(&[("HOME", root("home")), ("XDG_CONFIG_HOME", root("conf"))], false).unwrap();
        assert_eq!(on_linux.data(), Path::new(&root("home")).join(".local/share/locutura"));
        assert_eq!(on_linux.settings(), Path::new(&root("conf")).join("locutura/settings.toml"));
    }

    #[test]
    fn a_system_that_says_nothing_is_an_error() {
        assert!(matches!(folders(&[], false), Err(StoreError::NoHome)));
        assert!(matches!(folders(&[("LOCALAPPDATA", "relative".into())], true), Err(StoreError::NoHome)));
    }
}
