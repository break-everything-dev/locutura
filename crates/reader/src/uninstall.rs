//! Leaving nothing behind.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use locutura_casting::{Folders, StoreError, save_assistant_key};

use crate::downloads::packages;

/// Everything that Locutura ever writes, inside its folders for data and settings. Those may be folders that
/// somebody else uses too, if they come from `LOCUTURA_HOME`, so nothing goes that is not known by its name.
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
        let packages = || packages().into_iter().map(|package| Path::new(MODELS).join(package.id));
        let names = || FILES.into_iter().map(PathBuf::from).chain(packages());
        let others = places.iter().flat_map(|place| names().map(|name| place.join(name)));
        let others = others.filter(|path| path.exists()).collect();
        let mut emptied: Vec<PathBuf> = places.iter().map(|place| place.join(MODELS)).collect();
        emptied.extend(places);
        Self {
            profiles: Some(folders.data().join(PROFILES)).filter(|profiles| profiles.exists()),
            others,
            folders: emptied,
        }
    }

    /// Deletes all of them, and the key of the assistant. The folders go as well if nothing else is in them.
    pub fn delete(&self, with_profiles: bool) -> io::Result<()> {
        // Whoever has no credential store has no key in it.
        let _ = save_assistant_key(None);
        self.delete_files(with_profiles)
    }

    fn delete_files(&self, with_profiles: bool) -> io::Result<()> {
        for path in &self.others {
            if path.is_dir() { fs::remove_dir_all(path)? } else { fs::remove_file(path)? }
        }
        if let Some(profiles) = self.profiles.as_ref().filter(|_| with_profiles) {
            for file in fs::read_dir(profiles)? {
                let file = file?.path();
                if file.extension().is_some_and(|extension| extension == "toml") {
                    fs::remove_file(file)?;
                }
            }
            let _ = fs::remove_dir(profiles);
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
        fs::write(ours.join("profiles/notes.txt"), "").unwrap();
        fs::create_dir_all(ours.join("models/ships")).unwrap();
        let rest = Belongings::inside(&folders);
        assert!(rest.others.is_empty() && rest.profiles.is_some());
        rest.delete_files(true).unwrap();
        assert!(!ours.join("profiles/game.toml").exists());
        for foreign in ["holiday.txt", "profiles/notes.txt"] {
            fs::remove_file(ours.join(foreign)).unwrap();
        }
        fs::remove_dir(ours.join("models/ships")).unwrap();
        Belongings::inside(&folders).delete_files(true).unwrap();
        assert!(!ours.exists());
    }
}
