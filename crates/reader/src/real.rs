//! The real world: the windows of this computer, its loudspeakers, the internet, and the engines.

use std::env;
use std::path::PathBuf;
use std::sync::Arc;

use crossbeam_channel::Sender;
use locutura_audio::{AudioError, Loudspeaker, Output, Sounding};
use locutura_casting::Web;
use locutura_onnx::Runtime;
use locutura_platform::{Camera, OnScreen, PlatformError, Shortcut, Target};
use locutura_speech::{Engine, SpeechError, catalogue};

use crate::downloads::{self, Packages, library_name, packages};
use crate::rehearsal::NobodyListens;
use crate::world::{
    AreaFinder, BoxReader, EngineCard, Failure, Key, Keys, SceneReader, Sight, Sound, Speech, Windows, World,
};

/// The world as it is. Files are fetched into `models`. If it is `silent`, nothing is played, but everything
/// takes as long as if it were.
pub fn world(models: PathBuf, silent: bool) -> World {
    let beside = env::current_exe().ok().map(|program| program.with_file_name(library_name()));
    let library = beside.filter(|library| library.is_file());
    let shop = Packages::new(models, packages(library.is_some()), Box::new(downloads::Web::new()));
    let shop = Arc::new(shop);
    let files = Arc::new(Files { library, shop: shop.clone() });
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
struct Files {
    /// ONNX Runtime, if it lies beside the program, as it does after an installation.
    library: Option<PathBuf>,
    shop: Arc<Packages>,
}

impl Files {
    /// ONNX Runtime, wherever it is.
    fn library(&self) -> Option<PathBuf> {
        let fetched = || Some(self.shop.complete(downloads::LIBRARY)?.join(library_name()));
        self.library.clone().or_else(fetched)
    }

    /// The folder of an engine, or what has to be fetched before it can speak.
    fn folder(&self, engine: &str, needs_files: bool) -> Result<PathBuf, &'static str> {
        if self.library().is_none() {
            return Err(downloads::LIBRARY);
        }
        if !needs_files {
            return Ok(PathBuf::new());
        }
        let known = catalogue().iter().find(|info| info.id == engine).map_or("", |info| info.id);
        self.shop.complete(known).ok_or(known)
    }
}

impl Speech for Files {
    fn engines(&self) -> Vec<EngineCard> {
        let card = |info: &locutura_speech::EngineInfo| EngineCard {
            id: info.id.to_owned(),
            name: info.name.to_owned(),
            summary: info.summary.to_owned(),
            voices: info.voices.clone(),
            needs: self.folder(info.id, !info.files.is_empty()).err().map(ToOwned::to_owned),
        };
        catalogue().iter().map(card).collect()
    }

    fn open(&self, id: &str) -> Result<Box<dyn Engine>, SpeechError> {
        let needs_files = catalogue().iter().any(|info| info.id == id && !info.files.is_empty());
        let folder =
            self.folder(id, needs_files).map_err(|missing| SpeechError::NotFetched(missing.to_owned()))?;
        let library = self.library().ok_or_else(|| SpeechError::NotFetched(id.to_owned()))?;
        locutura_speech::open(id, &Runtime::open(&library)?, &folder)
    }
}

impl Sight for Files {
    fn box_reader(&self) -> Result<Option<Box<dyn BoxReader>>, Failure> {
        Ok(None)
    }

    fn area_finder(&self) -> Result<Option<Box<dyn AreaFinder>>, Failure> {
        Ok(None)
    }

    fn scene_reader(&self) -> Result<Option<Box<dyn SceneReader>>, Failure> {
        Ok(None)
    }
}
