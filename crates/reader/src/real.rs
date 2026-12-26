//! The real world: the windows of this computer, its loudspeakers, the internet, and the engines.

use std::path::PathBuf;
use std::sync::Arc;

use crossbeam_channel::Sender;
use locutura_audio::{AudioError, Loudspeaker, Output, Sounding};
use locutura_casting::Web;
use locutura_core::{Area, Areas, Kind, Look, Moment, Picture};
use locutura_onnx::Runtime;
use locutura_platform::{Camera, OnScreen, PlatformError, Shortcut, Target};
use locutura_sight::{ModelPaths, SceneWords};
use locutura_speech::{Engine, EngineInfo, SpeechError, catalogue};

use crate::downloads::{self, Packages, library_name, packages, shipped_folder};
use crate::rehearsal::NobodyListens;
use crate::world::{
    AreaFinder, BoxReader, EngineCard, Failure, Key, Keys, Places, SceneReader, Sight, Sound, Speech,
    Windows, World,
};

/// The world as it is. Files are fetched into `models`. If it is `silent`, nothing is played, but everything
/// takes as long as if it were.
pub fn world(models: PathBuf, silent: bool) -> World {
    let web = Box::new(downloads::Web::new());
    let shop = Arc::new(Packages::new(models, shipped_folder(), packages(), web));
    let files = Arc::new(Files(shop.clone()));
    World {
        windows: Arc::new(Desktop),
        sight: files.clone(),
        speech: files,
        sound: if silent { Arc::new(NobodyListens) } else { Arc::new(Loudspeakers) },
        web: Arc::new(Web::new()),
        shop,
    }
}

/// The windows on the screen.
struct Desktop;

impl Windows for Desktop {
    fn targets(&self) -> Result<Vec<Target>, PlatformError> {
        locutura_platform::targets()
    }

    fn open(&self, target: &Target) -> Result<Box<dyn Camera>, PlatformError> {
        locutura_platform::open(target)
    }

    fn press_next(&self, target: &Target) -> Result<bool, PlatformError> {
        locutura_platform::press_next(target)
    }

    fn place(&self, target: &Target) -> Result<OnScreen, PlatformError> {
        locutura_platform::place(target)
    }

    fn listen(&self, wanted: &[(Shortcut, Key)], pressed: Sender<Key>) -> (Keys, Vec<String>) {
        let (listening, refused) = locutura_platform::listen(wanted, pressed);
        (Box::new(listening), refused.iter().map(ToString::to_string).collect())
    }
}

struct Loudspeakers;

impl Sound for Loudspeakers {
    fn open(&self, device: Option<&str>, news: Sender<Sounding>) -> Result<Box<dyn Output>, AudioError> {
        Ok(Box::new(Loudspeaker::open(device, news)?))
    }

    fn devices(&self) -> Result<Vec<String>, AudioError> {
        locutura_audio::devices()
    }
}

/// Everything that needs files: the library, the networks for reading and the voices.
struct Files(Arc<Packages>);

impl Files {
    /// ONNX Runtime, wherever it is.
    fn library(&self) -> Option<PathBuf> {
        Some(self.0.complete(downloads::LIBRARY)?.join(library_name()))
    }

    /// The folder of an engine and the library, or what has to be fetched before it can speak.
    fn parts(&self, engine: &EngineInfo) -> Result<(PathBuf, Option<PathBuf>), &'static str> {
        // Its own files first. The library is essential, so clients offer it in any case.
        let folder = if engine.files.is_empty() {
            PathBuf::new()
        } else {
            self.0.complete(engine.id).ok_or(engine.id)?
        };
        let library = engine.needs_runtime.then(|| self.library().ok_or(downloads::LIBRARY)).transpose()?;
        Ok((folder, library))
    }
}

impl Speech for Files {
    fn engines(&self) -> Vec<EngineCard> {
        let card = |info: &EngineInfo| EngineCard {
            id: info.id.to_owned(),
            name: info.name.to_owned(),
            summary: info.summary.to_owned(),
            voices: info.voices.clone(),
            needs: self.parts(info).err().map(ToOwned::to_owned),
        };
        catalogue().iter().map(card).collect()
    }

    fn open(&self, id: &str) -> Result<Box<dyn Engine>, SpeechError> {
        let known = catalogue().iter().find(|info| info.id == id);
        let info = known.ok_or_else(|| SpeechError::NoSuchEngine(id.to_owned()))?;
        let (folder, library) =
            self.parts(info).map_err(|missing| SpeechError::NotFetched(missing.to_owned()))?;
        let runtime = library.map(|library| Runtime::open(&library)).transpose()?;
        locutura_speech::open(id, runtime.as_ref(), &folder)
    }
}

impl Files {
    /// The library and the networks for reading, if they are here.
    fn sight(&self, light: bool) -> Result<Option<(Runtime, ModelPaths)>, Failure> {
        let (Some(library), Some(folder)) = (self.library(), self.0.complete(downloads::READING)) else {
            return Ok(None);
        };
        // The network that finds text needs 150 MB for a moment, once in a while. They must not be kept.
        Ok(Some((Runtime::open(&library)?.frugal(), downloads::reading_paths(&folder, light))))
    }
}

impl Sight for Files {
    fn box_reader(&self, light: bool) -> Result<Option<Box<dyn BoxReader>>, Failure> {
        let Some((runtime, paths)) = self.sight(light)? else { return Ok(None) };
        Ok(Some(Box::new(locutura_sight::BoxReader::open(&runtime, &paths)?)))
    }

    fn area_finder(&self) -> Result<Option<Box<dyn AreaFinder>>, Failure> {
        let Some((runtime, paths)) = self.sight(true)? else { return Ok(None) };
        Ok(Some(Box::new(locutura_sight::AreaFinder::open(&runtime, &paths.detector)?)))
    }

    fn scene_reader(&self) -> Result<Option<Box<dyn SceneReader>>, Failure> {
        // What is written on a picture is large and short. The small network does for that.
        let Some((runtime, paths)) = self.sight(true)? else { return Ok(None) };
        Ok(Some(Box::new(SceneWords::open(&runtime, &paths)?)))
    }
}

impl BoxReader for locutura_sight::BoxReader {
    fn look(&mut self, text: &Picture, name: Option<&Picture>, at: Moment) -> Result<Option<Look>, Failure> {
        Ok(self.look(text, name, at)?)
    }

    fn due(&self) -> Option<Moment> {
        self.due()
    }

    fn trouble(&self) -> Option<String> {
        self.trouble().map(|trouble| trouble.to_string())
    }

    fn wider(&self, now: Area) -> Option<Area> {
        self.wider(now)
    }
}

impl AreaFinder for locutura_sight::AreaFinder {
    fn find(&mut self, picture: &Picture, known: Option<&Areas>) -> Result<Option<Places>, Failure> {
        let proposal = match known {
            Some(known) => self.find_better(picture, known)?,
            None => self.find(picture)?,
        };
        Ok(proposal.map(|it| Places { areas: it.areas, sure: it.confidence, is_page: it.is_page }))
    }
}

impl SceneReader for SceneWords {
    fn look(
        &mut self,
        picture: &Picture,
        areas: &Areas,
        waits: bool,
    ) -> Result<Vec<(Kind, String)>, Failure> {
        let words = self.look(picture, areas, waits)?;
        Ok(words.into_iter().map(|word| (word.kind, word.text)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_voices_of_the_system_need_nothing_that_has_to_be_fetched() {
        let nowhere = tempfile::tempdir().unwrap();
        let web = Box::new(downloads::Web::new());
        let files = Files(Arc::new(Packages::new(nowhere.path().to_owned(), None, packages(), web)));
        let info = |needs_runtime| EngineInfo {
            id: "any",
            name: "Any",
            summary: "",
            credit: "",
            voices: Vec::new(),
            files: Vec::new(),
            voice_files: Vec::new(),
            needs_runtime,
        };
        assert_eq!(files.parts(&info(false)), Ok((PathBuf::new(), None)));
        assert_eq!(files.parts(&info(true)), Err(downloads::LIBRARY));
        for card in files.engines() {
            assert_eq!(card.needs.is_none(), card.id == "system", "{}", card.id);
        }
    }
}
