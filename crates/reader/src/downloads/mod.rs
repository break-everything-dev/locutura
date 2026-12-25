//! Files that are too large to come with the program: networks, voices, and on some systems the library that
//! runs them.
//!
//! | File | What it is about |
//! |---|---|
//! | `mod` | what is here and what is not |
//! | `list` | everything that can be fetched, pinned to the last bit |
//! | `fetch` | one file: going on where it stopped, checking, unpacking |
//! | `carrier` | the internet |
//!
//! A file has its name only after it has been checked. So whatever has its name can be used.

mod carrier;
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
        self.shipped(package).or_else(|| Some(self.folder.join(id)).filter(|folder| package.is_in(folder)))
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
        self.files.iter().all(|file| folder.join(&file.place).is_file())
    }

    fn host(&self) -> &str {
        self.files.first().map_or("", |file| host_of(&file.address))
    }
}

impl Shop for Packages {
    fn downloads(&self) -> Vec<Download> {
        let shown = |package: &Package| Download {
            id: package.id.to_owned(),
            name: package.name.clone(),
            purpose: package.purpose.clone(),
            from: package.host().to_owned(),
            bytes: package.bytes(),
            licence: package.licence.clone(),
            here: self.complete(package.id).is_some(),
            shipped: self.shipped(package).is_some(),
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
        if self.complete(id).is_some() {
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
        if self.shipped(package).is_some() {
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

/// The name of the computer in an address.
fn host_of(address: &str) -> &str {
    let rest = address.split_once("://").map_or(address, |(_, rest)| rest);
    rest.split(['/', '?']).next().unwrap_or(rest)
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    struct NoCarrier;

    impl Carrier for NoCarrier {
        fn bring(&self, _: &str, _: u64, _: u64) -> Result<(Box<dyn Read>, u64), FetchError> {
            Err(FetchError::Stopped)
        }
    }

    #[test]
    fn what_came_with_the_program_is_used_and_stays() {
        let (own, program) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let shop = Packages::new(
            own.path().to_owned(),
            Some(program.path().to_owned()),
            packages(),
            Box::new(NoCarrier),
        );
        let state = |shop: &Packages| {
            let reading = shop.downloads().into_iter().find(|download| download.id == READING).unwrap();
            (reading.here, reading.shipped)
        };
        let put = |folder: &Path| {
            for file in &shop.find(READING).unwrap().files {
                let place = folder.join(READING).join(&file.place);
                fs::create_dir_all(place.parent().unwrap()).unwrap();
                fs::write(place, "").unwrap();
            }
        };
        assert_eq!(state(&shop), (false, false));
        put(own.path());
        assert_eq!(state(&shop), (true, false));
        shop.discard(READING).unwrap();
        assert!(shop.fetch(READING, &mut |_, _| true).is_err(), "there is nobody who could bring it");
        put(program.path());
        assert_eq!(state(&shop), (true, true));
        assert_eq!(shop.complete(READING), Some(program.path().join(READING)));
        assert!(shop.fetch(READING, &mut |_, _| true).is_ok(), "it is here");
        assert!(shop.discard(READING).unwrap_err().to_string().contains("came with"));
        assert_eq!(state(&shop), (true, true));
    }
}
