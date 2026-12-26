//! Files that are too large to come with the program: networks, voices, and on some systems the library that
//! runs them.
//!
//! | File | What it is about |
//! |---|---|
//! | `mod` | what is here and what is not |
//! | `list` | everything that can be fetched, pinned to the last bit |
//! | `fetch` | one file: going on where it stopped, checking, unpacking |
//! | `checked` | which files have been checked, and against which sum |
//! | `carrier` | the internet |
//!
//! A file has its name only after it has been checked, and a list beside it says what its sum was. So
//! a file that belongs to another version of Locutura is not taken for the right one.

mod carrier;
mod checked;
mod fetch;
mod list;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use locutura_protocol::{Download, Host};
use thiserror::Error;

pub use carrier::{Carrier, Web};
pub use list::{LIBRARY, READING, library_name, packages, reading_paths};

use self::checked::Checked;
use crate::world::{Failure, Shop};

/// Something that can be fetched, and is of use only as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    /// The name for commands, and of its folder.
    pub id: &'static str,
    /// The name for people.
    pub name: String,
    /// What it is needed for, in a sentence.
    pub purpose: String,
    /// Under which licence, and whom to credit.
    pub licence: String,
    /// Whether Locutura cannot do without it.
    pub essential: bool,
    /// What it consists of.
    pub files: Vec<PinnedFile>,
}

/// A file on the internet that never changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedFile {
    /// Where it is.
    pub address: String,
    /// Its place in the folder of the package.
    pub place: PathBuf,
    /// How many bytes have to be fetched.
    pub bytes: u64,
    /// The SHA-256 of the file as it will be used, in hexadecimal.
    pub sha256: String,
    /// If it lies packed inside a larger file: where it begins there.
    pub packed_at: Option<u64>,
}

/// Why a file could not be fetched.
#[derive(Debug, Error)]
pub enum FetchError {
    /// No such package.
    #[error("There is nothing called “{0}” to fetch.")]
    Unknown(String),
    /// No connection.
    #[error(
        "{host} could not be reached: {why}. Check the connection and try again; what is here already stays."
    )]
    Unreachable {
        /// Who.
        host: String,
        /// What is wrong.
        why: String,
    },
    /// The host has too much to do, or thinks that we have asked too often.
    #[error(
        "{host} has too much to do at the moment. Try again in a few minutes; what is here already stays."
    )]
    Busy {
        /// Who.
        host: String,
        /// How long it wants to be left alone, if it says so.
        wait: Option<Duration>,
    },
    /// The host does not want to.
    #[error("{host} refused the file ({status}). Try again later.")]
    Refused {
        /// Who.
        host: String,
        /// The number that says why.
        status: u16,
    },
    /// The host sends us to somebody we do not know.
    #[error(
        "{from} sent us to {to}, which is not on the list of hosts that Locutura contacts. Look for a new version."
    )]
    Strange {
        /// Who sent us.
        from: String,
        /// Where to.
        to: String,
    },
    /// The file is not the one that was ordered.
    #[error("What came from {0} is not the file that was expected, so it has been thrown away. Try again.")]
    Wrong(String),
    /// Somebody has changed their mind.
    #[error("Stopped. What is here already stays, and the rest can be fetched later.")]
    Stopped,
    /// The disk.
    #[error("The file could not be written: {0}. Is there enough room on the disk?")]
    Disk(#[from] io::Error),
}

/// Packages that came with the program, and those that were fetched.
pub struct Packages {
    /// Where fetched files lie, a folder for each package.
    folder: PathBuf,
    /// The same for files that came with the program. Nothing is ever written there.
    shipped: Option<PathBuf>,
    all: Vec<Package>,
    carrier: Box<dyn Carrier>,
}

impl Packages {
    /// These packages, each in a folder of its own: inside `shipped` if it came with the program, or else
    /// inside `folder`.
    pub fn new(
        folder: PathBuf,
        shipped: Option<PathBuf>,
        all: Vec<Package>,
        carrier: Box<dyn Carrier>,
    ) -> Self {
        Self { folder, shipped, all, carrier }
    }

    /// The folder of a package, if all of it is there.
    pub fn complete(&self, id: &str) -> Option<PathBuf> {
        let package = self.all.iter().find(|package| package.id == id)?;
        self.fetched(package).or_else(|| self.shipped(package))
    }

    /// Where it was fetched to. That comes first, because it may stand in for one that was damaged.
    fn fetched(&self, package: &Package) -> Option<PathBuf> {
        Some(self.folder.join(package.id)).filter(|folder| package.is_in(folder))
    }

    fn shipped(&self, package: &Package) -> Option<PathBuf> {
        self.shipped.as_ref().map(|shipped| shipped.join(package.id)).filter(|folder| package.is_in(folder))
    }

    fn find(&self, id: &str) -> Result<&Package, FetchError> {
        self.all.iter().find(|package| package.id == id).ok_or_else(|| FetchError::Unknown(id.to_owned()))
    }
}

impl Package {
    /// The bytes that have to be fetched for it.
    pub fn bytes(&self) -> u64 {
        self.files.iter().map(|file| file.bytes).sum()
    }

    fn is_in(&self, folder: &Path) -> bool {
        let checked = Checked::in_folder(folder);
        self.files.iter().all(|file| checked.has(file) && folder.join(&file.place).is_file())
    }

    /// Reads all of it to see whether it is as it should be.
    fn is_whole_in(&self, folder: &Path) -> bool {
        self.files.iter().all(|file| fetch::is_right(file, &folder.join(&file.place)))
    }

    fn host(&self) -> String {
        self.files.first().map(|file| host_of(&file.address)).unwrap_or_default()
    }
}

impl Shop for Packages {
    fn downloads(&self) -> Vec<Download> {
        let shown = |package: &Package| Download {
            id: package.id.to_owned(),
            name: package.name.clone(),
            purpose: package.purpose.clone(),
            from: package.host(),
            bytes: package.bytes(),
            licence: package.licence.clone(),
            here: self.complete(package.id).is_some(),
            shipped: self.fetched(package).is_none() && self.shipped(package).is_some(),
            essential: package.essential,
        };
        self.all.iter().map(shown).collect()
    }

    fn hosts(&self) -> Vec<Host> {
        list::hosts()
    }

    fn fetch(&self, id: &str, progress: &mut dyn FnMut(u64, u64) -> bool) -> Result<u64, Failure> {
        let package = self.find(id)?;
        let (folder, total) = (self.folder.join(id), package.bytes());
        // Whoever asks for something that is here has a reason. So everything is read again, and what is
        // damaged comes anew.
        if self.shipped(package).is_some_and(|folder| package.is_whole_in(&folder)) {
            return Ok(total);
        }
        let mut before = 0;
        for file in &package.files {
            fetch::fetch(&*self.carrier, file, &folder, &mut |here| progress(before + here, total))?;
            before += file.bytes;
        }
        Ok(total)
    }

    fn discard(&self, id: &str) -> Result<(), Failure> {
        let package = self.find(id)?;
        if self.fetched(package).is_none() && self.shipped(package).is_some() {
            return Err(
                format!("{} came with Locutura and goes when it is uninstalled.", package.name).into()
            );
        }
        let folder = self.folder.join(package.id);
        match fs::remove_dir_all(folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(format!(
                "The files could not be deleted: {error}. If they are in use, quit Locutura first."
            )
            .into()),
            _ => Ok(()),
        }
    }
}

/// The folder beside the program in which files may lie that came with it.
pub fn shipped_folder() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    Some(program.parent()?.join("files")).filter(|folder| folder.is_dir())
}

/// The name of the computer in an address, exactly as the connection will understand it.
fn host_of(address: &str) -> String {
    let address = address.parse::<ureq::http::Uri>().ok();
    address.and_then(|address| address.host().map(str::to_lowercase)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    /// An internet on which every file consists of its own address.
    struct Echo(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

    impl Carrier for Echo {
        fn bring(&self, address: &str, _: u64, _: u64) -> Result<(Box<dyn Read>, u64), FetchError> {
            self.0.lock().unwrap().push(address.to_owned());
            Ok((Box::new(io::Cursor::new(address.to_owned())), 0))
        }
    }

    fn file(address: &str, place: &str) -> PinnedFile {
        use sha2::{Digest, Sha256};
        PinnedFile {
            address: address.into(),
            place: place.into(),
            bytes: address.len() as u64,
            sha256: fetch::in_hexadecimal(&Sha256::digest(address)),
            packed_at: None,
        }
    }

    fn voice(version: &str) -> Package {
        Package {
            id: "voice",
            name: "A voice".into(),
            purpose: "Speaks.".into(),
            licence: "MIT".into(),
            essential: false,
            files: vec![file("letters", "all/letters.txt"), file(version, "all/network.onnx")],
        }
    }

    #[test]
    fn a_new_version_fetches_what_has_changed_and_whoever_asks_again_repairs() {
        let (own, asked) = (tempfile::tempdir().unwrap(), std::sync::Arc::default());
        let shop = |version: &str| {
            let web = Box::new(Echo(std::sync::Arc::clone(&asked)));
            Packages::new(own.path().to_owned(), None, vec![voice(version)], web)
        };
        let fetch = |shop: &Packages| {
            shop.fetch("voice", &mut |_, _| true).unwrap();
            std::mem::take(&mut *asked.lock().unwrap())
        };
        assert_eq!(fetch(&shop("network one")), ["letters", "network one"]);
        assert!(shop("network one").complete("voice").is_some());

        assert_eq!(shop("network two").complete("voice"), None, "that is the network of another version");
        assert_eq!(fetch(&shop("network two")), ["network two"], "the letters are still the same");
        assert_eq!(shop("network one").complete("voice"), None);

        let network = own.path().join("voice/all/network.onnx");
        fs::write(&network, "network tw").unwrap();
        assert_eq!(fetch(&shop("network two")), ["network two"]);
        assert_eq!(fs::read_to_string(&network).unwrap(), "network two");
        assert_eq!(fetch(&shop("network two")), [""; 0], "nothing is wrong any more");
        // Files without a list, from wherever they are, only have to be looked at.
        fs::remove_file(own.path().join("voice/SHA256SUMS")).unwrap();
        assert_eq!(shop("network two").complete("voice"), None);
        assert_eq!(fetch(&shop("network two")), [""; 0]);
        assert!(shop("network two").complete("voice").is_some());
    }

    #[test]
    fn what_came_with_the_program_is_used_and_stays() {
        let (own, program, asked) =
            (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), std::sync::Arc::default());
        let web = || Box::new(Echo(std::sync::Arc::clone(&asked)));
        let fill = Packages::new(program.path().to_owned(), None, vec![voice("network")], web());
        let shop = Packages::new(
            own.path().to_owned(),
            Some(program.path().to_owned()),
            vec![voice("network")],
            web(),
        );
        let state = || {
            let voice = shop.downloads().remove(0);
            (voice.here, voice.shipped)
        };
        let fetch = |shop: &Packages| shop.fetch("voice", &mut |_, _| true).unwrap();
        assert_eq!(state(), (false, false));
        fetch(&shop);
        assert_eq!(state(), (true, false));
        shop.discard("voice").unwrap();
        fetch(&fill);
        assert_eq!(state(), (true, true));
        assert_eq!(shop.complete("voice"), Some(program.path().join("voice")));
        asked.lock().unwrap().clear();
        fetch(&shop);
        assert!(asked.lock().unwrap().is_empty(), "it is here");
        assert!(shop.discard("voice").unwrap_err().to_string().contains("came with"));

        // Nothing is written beside the program, so a new one lies among the fetched files.
        fs::write(program.path().join("voice/all/network.onnx"), "nonsense").unwrap();
        fetch(&shop);
        assert_eq!(shop.complete("voice"), Some(own.path().join("voice")));
        shop.discard("voice").unwrap();
        assert_eq!(state(), (true, true));
    }
}
