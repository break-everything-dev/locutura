//! Starting everything, and ending it.

use std::fs::{self, File, TryLockError};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use std::{io, thread};

use crossbeam_channel::{bounded, unbounded};
use locutura_casting::{Folders, LoadedSettings, SettingsFile, StoreError};
use locutura_core::Settings;
use thiserror::Error;

use crate::clock::Clock;
use crate::desk::{Desk, Inbox, Ways};
use crate::eyes::Eyes;
use crate::guard::write_failures_down;
use crate::runner::{Runner, in_thread};
use crate::scene::Scene;
use crate::service::Guests;
use crate::voice::Voice;
use crate::world::World;
use crate::{log, real, sound};

/// Reports from the sound card that may wait. The desk takes them out at once.
const SOUNDINGS: usize = 256;
/// How long the last files may take to be written.
const LAST_FILES: Duration = Duration::from_secs(3);

/// How long the reader before us may take to go, and how often we look whether it has.
const LEAVES: Duration = Duration::from_secs(2);
const KNOCK: Duration = Duration::from_millis(50);

/// Why the reader does not start.
#[derive(Debug, Error)]
pub enum StartError {
    /// One is enough.
    #[error("Locutura is running already.")]
    Running,
    /// Nowhere to keep anything.
    #[error(transparent)]
    Folders(#[from] StoreError),
    /// The folder for its files cannot be used.
    #[error("The folder {} cannot be used: {why}.", .folder.display())]
    Folder {
        /// Which one.
        folder: PathBuf,
        /// What the system says.
        why: io::Error,
    },
    /// Clients could not come in.
    #[error("Nobody could connect to the reader: {0}.")]
    Door(io::Error),
}

/// Runs the reader until a client asks it to end. If it is `silent`, it plays nothing, but takes as long as if it did.
pub fn run(silent: bool) -> Result<(), StartError> {
    let folders = Folders::usual()?;
    log::begin(folders.data(), std::env::var(log::VARIABLE).ok().as_deref());
    write_failures_down();
    if let Err(error) = locutura_platform::set_up_process() {
        tracing::warn!(%error, "sizes may be wrong on screens that are scaled");
    }
    let world = real::world(models(&folders), silent);
    run_in(world, &folders)
}

/// Where fetched files lie.
pub fn models(folders: &Folders) -> PathBuf {
    folders.data().join("models")
}

/// Runs the reader in some world, until a client asks it to end.
pub fn run_in(world: World, folders: &Folders) -> Result<(), StartError> {
    let _lock = lock(folders)?;
    let address = locutura_protocol::address();
    let door = locutura_protocol::open(&address).map_err(StartError::Door)?;
    let (settings, remarks) = match SettingsFile::at(folders.settings()).load() {
        Ok(LoadedSettings { settings, remarks }) => (settings, remarks.join(" ")),
        Err(error) => (Settings::default(), error.to_string()),
    };
    let house = House::furnish(world, folders);
    let guests = Guests::default();
    guests.receive(door, &address, house.ways.desk.clone());
    let clerk = house.ways.clerk.clone();
    house.live(settings, &remarks);

    clerk.finish(LAST_FILES);
    guests.say_goodbye();
    if cfg!(unix) {
        // The next one would overwrite it, but nobody likes leftovers.
        let _ = fs::remove_file(address);
    }
    Ok(())
}

/// All threads, and the desk between them.
pub struct House {
    /// The ways from the desk to everybody else.
    pub ways: Ways,
    inbox: Inbox,
    clock: Clock,
}

impl House {
    /// Starts all threads but that of the desk.
    pub fn furnish(world: World, folders: &Folders) -> Self {
        let clock = Clock::start();
        let (eyes, eyes_orders) = unbounded();
        let (voice, voice_orders) = unbounded();
        let (sound, sound_orders) = unbounded();
        let (scene, scene_orders) = unbounded();
        let (desk, messages) = unbounded();
        let (keys, pressed) = unbounded();
        let (soundings_in, soundings) = bounded(SOUNDINGS);
        in_thread("eyes", {
            let eyes = Eyes::new(world.sight.clone(), desk.clone());
            move || eyes.run(&eyes_orders, clock)
        });
        in_thread("voice", {
            let voice = Voice::new(world.speech.clone(), desk.clone());
            move || voice.run(&voice_orders)
        });
        in_thread("scene", {
            let scene = Scene::new(world.sight.clone(), desk.clone());
            move || scene.run(&scene_orders)
        });
        in_thread("sound", {
            let (output, news) = (world.sound.clone(), desk.clone());
            move || sound::run(&output, &sound_orders, &news, &soundings_in)
        });
        let ways = Ways {
            eyes,
            voice,
            sound,
            scene,
            desk,
            keys,
            errands: Runner::errands(),
            clerk: Runner::clerk(),
            world,
            folders: folders.clone(),
        };
        Self { ways, inbox: Inbox { messages, soundings, keys: pressed }, clock }
    }

    /// Lets the desk work on this thread until somebody asks it to end.
    pub fn live(self, settings: Settings, remarks: &str) {
        Desk::new(self.ways, settings, remarks).run(&self.inbox, self.clock);
    }
}

/// Makes sure that there is only one reader for these files.
fn lock(folders: &Folders) -> Result<File, StartError> {
    let folder = folders.data();
    let failed = |why| StartError::Folder { folder: folder.to_owned(), why };
    fs::create_dir_all(folder).map_err(failed)?;
    let file = File::create(folder.join("reader.lock")).map_err(failed)?;
    let begun = Instant::now();
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(file),
            // The one before us may be on its way out.
            Err(TryLockError::WouldBlock) if begun.elapsed() < LEAVES => thread::sleep(KNOCK),
            Err(TryLockError::WouldBlock) => return Err(StartError::Running),
            Err(TryLockError::Error(why)) => return Err(failed(why)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clients_look_for_the_reader_where_it_keeps_its_settings() {
        // Without a home there is no reader that anybody could look for.
        if let Ok(folders) = Folders::usual() {
            assert_eq!(folders.settings().parent(), Some(&*locutura_protocol::home()));
        }
    }
}
