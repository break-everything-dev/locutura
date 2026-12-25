//! Leaving nothing behind.

use std::fs;
use std::io;
use std::path::PathBuf;

use locutura_casting::{Folders, StoreError, save_assistant_key};

/// Everything that Locutura ever writes, inside its folders for data and settings.
const FILES: [&str; 5] = ["settings.toml", "window.json", "locutura.log", "locutura.old.log", "reader.lock"];
const MODELS: &str = "models";
const PROFILES: &str = "profiles";

/// What there is on this computer because of Locutura, but for the program itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Belongings {
    /// The profiles: what you know about your games, and who has which voice.
    pub profiles: Option<PathBuf>,
    /// Everything else that is there.
    pub others: Vec<PathBuf>,
    folders: Vec<PathBuf>,
}

impl Belongings {
    /// Looks for them.
    pub fn find() -> Result<Self, StoreError> {
        Ok(Self::inside(&Folders::usual()?))
    }

    fn inside(folders: &Folders) -> Self {
        let mut places = vec![folders.data().to_owned()];
        places.extend(folders.settings().parent().map(ToOwned::to_owned));
        places.dedup();
        let names = || FILES.into_iter().chain([MODELS]);
        let others = places.iter().flat_map(|place| names().map(|name| place.join(name)));
        Self {
            profiles: Some(folders.data().join(PROFILES)).filter(|profiles| profiles.exists()),
            others: others.filter(|path| path.exists()).collect(),
            folders: places,
        }
    }

    /// Deletes all of them, and the key of the assistant. The folders go as well if nothing else is in them.
    pub fn delete(&self, with_profiles: bool) -> io::Result<()> {
        // Whoever has no credential store has no key in it.
        let _ = save_assistant_key(None);
        self.delete_files(with_profiles)
    }

    fn delete_files(&self, with_profiles: bool) -> io::Result<()> {
        for path in self.others.iter().chain(self.profiles.as_ref().filter(|_| with_profiles)) {
            if path.is_dir() { fs::remove_dir_all(path)? } else { fs::remove_file(path)? }
        }
        for folder in &self.folders {
            // Somebody else's files are none of our business.
            let _ = fs::remove_dir(folder);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_left_but_what_is_not_ours() {
        let home = tempfile::tempdir().unwrap();
        let ours = home.path().join("locutura");
        fs::create_dir_all(ours.join("models/phonon")).unwrap();
        fs::create_dir_all(ours.join("profiles")).unwrap();
        fs::write(ours.join("settings.toml"), "").unwrap();
        fs::write(ours.join("profiles/game.toml"), "").unwrap();
        let folders = Folders::within(&ours);

        Belongings::inside(&folders).delete_files(false).unwrap();
        assert!(ours.join("profiles/game.toml").exists() && !ours.join("models").exists());
        fs::write(ours.join("holiday.txt"), "").unwrap();
        let rest = Belongings::inside(&folders);
        assert!(rest.others.is_empty() && rest.profiles.is_some());
        rest.delete_files(true).unwrap();
        assert!(ours.join("holiday.txt").exists() && !ours.join("profiles").exists());
        fs::remove_file(ours.join("holiday.txt")).unwrap();
        Belongings::inside(&folders).delete_files(true).unwrap();
        assert!(!ours.exists());
    }
}
