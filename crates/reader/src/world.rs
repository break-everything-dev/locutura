//! What the reader needs from outside. The real things are put in by `real.rs`; tests bring a
//! made-up game, a reader that knows what is written on it, and a voice that hums.

use std::any::Any;
use std::error::Error;
use std::sync::Arc;

use crossbeam_channel::Sender;
use locutura_audio::{AudioError, Output, Sounding};
use locutura_casting::Http;
use locutura_core::{Area, Areas, Kind, Look, Moment, Picture, VoiceCard};
use locutura_platform::{Camera, OnScreen, PlatformError, Shortcut, Target};
use locutura_protocol::{Download, Host};
use locutura_speech::{Engine, SpeechError};

/// Why something did not work, as sentences for people.
pub type Failure = Box<dyn Error + Send + Sync>;

/// Everything that the reader has to do with but did not make itself.
#[derive(Clone)]
pub struct World {
    /// Games.
    pub windows: Arc<dyn Windows>,
    /// Reading.
    pub sight: Arc<dyn Sight>,
    /// Speaking.
    pub speech: Arc<dyn Speech>,
    /// Being heard.
    pub sound: Arc<dyn Sound>,
    /// Asking the sources of research and the player's assistant.
    pub web: Arc<dyn Http>,
    /// Files that have to be fetched.
    pub shop: Arc<dyn Shop>,
}

/// The windows of other programs.
pub trait Windows: Send + Sync {
    /// Those that could be read, the most likely games first.
    fn targets(&self) -> Result<Vec<Target>, PlatformError>;

    /// Opens a camera on one of them.
    fn open(&self, target: &Target) -> Result<Box<dyn Camera>, PlatformError>;

    /// Presses "next" in it, if it has the keyboard. Returns whether it had.
    fn press_next(&self, target: &Target) -> Result<bool, PlatformError>;

    /// Where on the screen the picture of the window is.
    fn place(&self, target: &Target) -> Result<OnScreen, PlatformError>;

    /// Waits for shortcuts from now on, until what is returned is dropped. The sentences say which ones
    /// could not be had and why.
    fn listen(&self, wanted: &[(Shortcut, Key)], pressed: Sender<Key>) -> (Keys, Vec<String>);
}

/// Shortcuts work as long as this exists.
pub type Keys = Box<dyn Any>;

/// What a shortcut does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Shows or hides the panel over the game.
    Panel,
    /// Be quiet, or go on.
    Pause,
    /// Say the last line again.
    Repeat,
    /// Skip the rest of the line.
    Skip,
    /// Speak more slowly.
    Slower,
    /// Speak faster.
    Faster,
    /// Describe the picture.
    Describe,
}

/// Everything that turns pixels into text. `Ok(None)` means that the files for it have not been fetched.
pub trait Sight: Send + Sync {
    /// Somebody who reads the text box of one game. `light` is for weak computers: it takes a fifth of the time
    /// and makes three times the mistakes.
    fn box_reader(&self, light: bool) -> Result<Option<Box<dyn BoxReader>>, Failure>;

    /// Somebody who finds text box and name plate.
    fn area_finder(&self) -> Result<Option<Box<dyn AreaFinder>>, Failure>;

    /// Somebody who reads words outside the text box.
    fn scene_reader(&self) -> Result<Option<Box<dyn SceneReader>>, Failure>;
}

/// Reads the text box, picture by picture.
pub trait BoxReader: Send {
    /// What is new in the picture, or nothing if that is nothing.
    fn look(&mut self, text: &Picture, name: Option<&Picture>, at: Moment) -> Result<Option<Look>, Failure>;

    /// When to look again although the picture stays the same.
    fn due(&self) -> Option<Moment>;

    /// Why nothing can be read, if that is so.
    fn trouble(&self) -> Option<String>;

    /// The text box to look at from now on, if the text of the last page ran over the edges of this one.
    fn wider(&self, now: Area) -> Option<Area>;
}

/// Finds text box and name plate on a picture of the whole game.
pub trait AreaFinder: Send {
    /// What seems to be them. If some are known already, nothing as long as those are right.
    fn find(&mut self, picture: &Picture, known: Option<&Areas>) -> Result<Option<Places>, Failure>;
}

/// Where the text stands, as far as one can see.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Places {
    /// The text box and the name plate.
    pub areas: Areas,
    /// How sure that is, from 0 to 1.
    pub sure: f32,
    /// Whether the text fills the whole picture for a while, like the page of a book.
    pub is_page: bool,
}

/// Reads words outside the text box.
pub trait SceneReader: Send {
    /// Words that two looks have seen and that are new. `waits` says that the text in the box is complete.
    fn look(&mut self, picture: &Picture, areas: &Areas, waits: bool)
    -> Result<Vec<(Kind, String)>, Failure>;
}

/// The engines that can speak.
pub trait Speech: Send + Sync {
    /// All of them, the best first, whether they are ready or not.
    fn engines(&self) -> Vec<EngineCard>;

    /// Opens one. Takes up to half a second.
    fn open(&self, id: &str) -> Result<Box<dyn Engine>, SpeechError>;
}

/// What is known about an engine without opening it.
#[derive(Debug, Clone, PartialEq)]
pub struct EngineCard {
    /// The name for settings and profiles.
    pub id: String,
    /// The name for people.
    pub name: String,
    /// What it is good for, in a sentence.
    pub summary: String,
    /// Its voices. Empty if only the engine itself knows them.
    pub voices: Vec<VoiceCard>,
    /// What has to be fetched before it can speak, or nothing if it can.
    pub needs: Option<String>,
}

/// Loudspeakers.
pub trait Sound: Send + Sync {
    /// Opens the device of that name, or the one that the system uses.
    fn open(&self, device: Option<&str>, news: Sender<Sounding>) -> Result<Box<dyn Output>, AudioError>;

    /// The names of all devices.
    fn devices(&self) -> Result<Vec<String>, AudioError>;
}

/// Files that can be fetched from the internet.
pub trait Shop: Send + Sync {
    /// All of them, and whether they are here.
    fn downloads(&self) -> Vec<Download>;

    /// Where they come from.
    fn hosts(&self) -> Vec<Host>;

    /// Fetches one of them and returns how many bytes it has. `progress` is told now and then how many bytes
    /// are there and how many there will be, and says whether to go on. What is there stays there and is not
    /// fetched again the next time.
    fn fetch(&self, id: &str, progress: &mut dyn FnMut(u64, u64) -> bool) -> Result<u64, Failure>;

    /// Deletes one of them.
    fn discard(&self, id: &str) -> Result<(), Failure>;
}
