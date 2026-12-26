//! What engines there are, known without opening any of them.

use std::{path::Path, sync::LazyLock};

use locutura_core::VoiceCard;
use locutura_onnx::Runtime;

use crate::{
    Engine, SpeechError,
    engines::{chotu, phonon, system},
};

/// A file on Hugging Face, pinned to the last bit. Fetching it is not the business of this crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelFile {
    /// The repository, `owner/name`.
    pub repository: &'static str,
    /// The commit.
    pub revision: &'static str,
    /// The file in it, and where it has to lie in the folder of the engine.
    pub file: String,
    /// Its size in bytes.
    pub bytes: u64,
    /// Its SHA-256, in hexadecimal.
    pub sha256: String,
    /// The licence under which it may be used.
    pub licence: &'static str,
}

/// An engine, for people who have to choose one.
#[derive(Debug, Clone)]
pub struct EngineInfo {
    /// The name by which settings and profiles know it.
    pub id: &'static str,
    /// The name by which people know it.
    pub name: &'static str,
    /// What is good and what is bad about it, in a sentence or two.
    pub summary: &'static str,
    /// Whom to thank. Empty if that has nothing to do with us.
    pub credit: &'static str,
    /// Its voices. Those of the system are known only to the engine itself, once it is open.
    pub voices: Vec<VoiceCard>,
    /// What it needs before it can say anything. Nothing if it is part of the program.
    pub files: Vec<ModelFile>,
    /// A file for each voice, in the order of `voices`. Voices without theirs are silent, the others speak.
    pub voice_files: Vec<ModelFile>,
    /// Whether it needs ONNX Runtime. The voices of the system do not.
    pub needs_runtime: bool,
}

impl EngineInfo {
    /// The file that a voice needs, if it needs one of its own.
    pub fn file_of(&self, voice: &str) -> Option<&ModelFile> {
        let at = self.voices.iter().position(|card| card.id == voice)?;
        self.voice_files.get(at)
    }
}

/// All engines that there are on this system, the best first.
pub fn catalogue() -> &'static [EngineInfo] {
    static ALL: LazyLock<Vec<EngineInfo>> = LazyLock::new(|| {
        [Some(phonon::info()), Some(chotu::info()), system::info()].into_iter().flatten().collect()
    });
    &ALL
}

/// Opens an engine. `folder` is where its files lie, under the names in [`ModelFile::file`]. The `runtime` is
/// only needed by those that say so in [`EngineInfo::needs_runtime`].
pub fn open(id: &str, runtime: Option<&Runtime>, folder: &Path) -> Result<Box<dyn Engine>, SpeechError> {
    let runtime = || runtime.ok_or_else(|| SpeechError::NotFetched("onnxruntime".to_owned()));
    match id {
        phonon::ID => Ok(Box::new(phonon::Phonon::open(runtime()?, folder)?)),
        chotu::ID => Ok(Box::new(chotu::Chotu::open(runtime()?)?)),
        system::ID => system::open(),
        _ => Err(SpeechError::NoSuchEngine(id.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_that_is_fetched_is_pinned() {
        for info in catalogue() {
            for file in info.files.iter().chain(&info.voice_files) {
                assert_eq!((file.revision.len(), file.sha256.len()), (40, 64), "{file:?}");
                assert!(file.bytes > 0 && !file.licence.is_empty());
            }
        }
    }

    #[test]
    fn every_voice_has_its_own_file_or_none_has() {
        for info in catalogue() {
            assert!(info.voice_files.is_empty() || info.voice_files.len() == info.voices.len());
        }
        let phonon = &catalogue()[0];
        let voice = &phonon.voices[3].id;
        assert!(phonon.file_of(voice).unwrap().file.contains(voice.as_str()));
        assert_eq!(phonon.file_of("nobody"), None);
    }
}
