//! The desk: where everything comes together and everything is decided.
//!
//! It owns all that changes, so nothing here needs a lock. It never does anything that takes long: that is
//! what the other threads and the [`Runner`]s are for, whose results come back as [`Message`]s.
//!
//! | File | What it is about |
//! |---|---|
//! | `mod` | messages in, the clock, how things are |
//! | `reading` | from looks to orders |
//! | `speaking` | from orders to sound, and what is heard |
//! | `surroundings` | the second pass, descriptions, the search for the text box |
//! | `watching` | the life of a window |
//! | `voices` | engines, and who has which voice |
//! | `games` | profiles and research |
//! | `settings` | what the player changes while it runs, shortcuts |
//! | `requests` | who deals with which request |
//! | `delay`, `mouth`, `scenery`, `search`, `shown`, `troubles` | rules of their own, without the desk |

mod delay;
mod games;
mod mouth;
mod reading;
mod requests;
mod scenery;
mod search;
mod settings;
mod shown;
mod speaking;
mod surroundings;
mod troubles;
mod voices;
mod watching;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, at, never, select};
use locutura_audio::Sounding;
use locutura_casting::Folders;
use locutura_core::{CharacterId, Moment, Settings};
use locutura_protocol::{News, Request, Status};

use self::delay::Delay;
use self::mouth::Mouth;
use self::shown::Shown;
use self::troubles::{Place, Troubles};
use self::voices::Duty;
use self::watching::Game;
use crate::client::{Client, Question};
use crate::clock::Clock;
use crate::eyes::{EyesNews, EyesOrder};
use crate::guard::{guarded, has_stumbled};
use crate::runner::Runner;
use crate::scene::{SceneNews, SceneOrder};
use crate::sound::{SoundNews, SoundOrder};
use crate::voice::{VoiceNews, VoiceOrder};
use crate::world::{Key, Keys, World};

/// How often clients are told that something has changed, at most.
const TELL: Duration = Duration::from_millis(100);
/// How often to see how far the sound is while somebody speaks.
const LISTEN: Duration = Duration::from_millis(50);
/// After so much silence the sound card may sleep.
const REST: Duration = Duration::from_secs(5);

/// Whatever is told to the desk.
pub enum Message {
    /// By the eyes, about the window with that number.
    Eyes(u64, EyesNews),
    /// By whoever looks at the whole picture, likewise.
    Scene(u64, SceneNews),
    /// By the voice.
    Voice(VoiceNews),
    /// By the thread with the loudspeaker.
    Sound(SoundNews),
    /// By a client.
    Asked(Question, Request),
    /// Some work is done, and this is what follows from it.
    Then(Box<dyn FnOnce(&mut Desk) + Send>),
}

/// The ways from the desk to everybody else.
#[derive(Clone)]
pub struct Ways {
    /// To the thread that looks at the text box.
    pub eyes: Sender<EyesOrder>,
    /// To the thread that speaks.
    pub voice: Sender<VoiceOrder>,
    /// To the thread with the loudspeaker.
    pub sound: Sender<SoundOrder>,
    /// To the thread that looks at the whole picture.
    pub scene: Sender<SceneOrder>,
    /// Back to the desk.
    pub desk: Sender<Message>,
    /// For shortcuts.
    pub keys: Sender<Key>,
    /// Does what may take minutes.
    pub errands: Runner,
    /// Reads and writes files, one after the other.
    pub clerk: Runner,
    /// Everything outside.
    pub world: World,
    /// Where files are.
    pub folders: Folders,
}

/// What comes in.
pub struct Inbox {
    /// Messages.
    pub messages: Receiver<Message>,
    /// What is being heard, straight from the sound card.
    pub soundings: Receiver<Sounding>,
    /// Shortcuts that were pressed.
    pub keys: Receiver<Key>,
}

/// Everything that is known and decided while the reader runs.
pub struct Desk {
    ways: Ways,
    now: Moment,
    settings: Settings,
    /// When the settings have to be written to the disk, if they were changed in passing.
    save_settings_at: Option<Moment>,
    game: Option<Game>,
    games: u64,
    paused: bool,

    engine: Option<Duty>,
    /// Engines that could not be opened or failed.
    refused: Vec<String>,
    /// Whether the files for reading are missing.
    is_blind: bool,
    /// Voices that the player did not want for somebody, by profile and character.
    unwanted: HashMap<(String, Option<CharacterId>), Vec<String>>,
    mouth: Mouth,
    shown: Shown,
    delay: Delay,
    /// Whether the sound card is awake, and since when there has been nothing for it to do.
    awake: bool,
    silent_since: Option<Moment>,

    troubles: Troubles,
    keys: Option<Keys>,
    /// What is being fetched, and how to stop it.
    fetching: HashMap<String, Arc<AtomicBool>>,

    followers: Vec<Client>,
    told: Status,
    told_at: Moment,
    told_word: Option<(usize, usize)>,
    over: bool,
}

impl Desk {
    /// Takes its place. `remarks` is what is wrong with the settings, if anything.
    pub fn new(ways: Ways, settings: Settings, remarks: &str) -> Self {
        let mouth = Mouth::new(ways.voice.clone());
        let mut desk = Self {
            ways,
            now: Moment::default(),
            settings,
            save_settings_at: None,
            game: None,
            games: 0,
            paused: false,
            engine: None,
            refused: Vec::new(),
            is_blind: false,
            unwanted: HashMap::new(),
            mouth,
            shown: Shown::default(),
            delay: Delay::default(),
            awake: true,
            silent_since: None,
            troubles: Troubles::default(),
            keys: None,
            fetching: HashMap::new(),
            followers: Vec::new(),
            told: Status::default(),
            told_at: Moment::default(),
            told_word: None,
            over: false,
        };
        desk.troubles.set(Place::Settings, Some(remarks.to_owned()));
        desk.order_sound(SoundOrder::Device(desk.settings.speech.device.clone()));
        desk.choose_engine();
        desk.listen_for_shortcuts();
        desk
    }

    /// Works until somebody asks it to end. Sleeps whenever there is nothing to do.
    pub fn run(mut self, inbox: &Inbox, clock: Clock) {
        while !self.over {
            let alarm = self.due().map_or_else(never, |due| at(clock.instant(due)));
            select! {
                recv(inbox.messages) -> message => match message {
                    Ok(message) => self.receive(message, clock.now()),
                    Err(_) => break,
                },
                recv(inbox.soundings) -> sounding => if let Ok(sounding) = sounding {
                    self.hear(sounding, clock.now());
                },
                recv(inbox.keys) -> key => if let Ok(key) = key {
                    self.press(key, clock.now());
                },
                recv(alarm) -> _ => {}
            }
            // Whatever else has come in belongs to the same moment.
            while !self.over
                && let Ok(message) = inbox.messages.try_recv()
            {
                self.receive(message, clock.now());
            }
            inbox.soundings.try_iter().for_each(|sounding| self.hear(sounding, clock.now()));
            self.settle(clock.now());
        }
        self.end();
    }

    /// Takes a message in. Nothing is done about it before [`Self::settle`].
    pub fn receive(&mut self, message: Message, now: Moment) {
        self.now = now;
        match message {
            Message::Eyes(game, news) if self.is_current(game) => self.see(news),
            Message::Scene(game, news) if self.is_current(game) => self.see_surroundings(news),
            // About a window that is not read any more.
            Message::Eyes(..) | Message::Scene(..) => {}
            Message::Voice(news) => self.hear_from_voice(news),
            Message::Sound(news) => self.change_loudspeaker(news),
            Message::Asked(question, request) => self.deal_with(question, request),
            Message::Then(what) => what(self),
        }
    }

    /// Decides what follows from everything that has come in, gives orders and tells the clients.
    pub fn settle(&mut self, now: Moment) {
        self.now = now;
        self.wait_for_text();
        self.give_orders();
        self.enlarge_box();
        self.look_around();
        self.press_next();
        self.let_loudspeaker_rest();
        if self.save_settings_at.is_some_and(|at| at <= now) {
            self.save_settings();
        }
        self.tell_followers();
    }

    /// When to [`Self::settle`] again if nothing comes in until then.
    pub fn due(&self) -> Option<Moment> {
        let listen = self.mouth.being_heard().filter(|_| !self.paused).map(|_| self.now + LISTEN);
        let rest = self.silent_since.filter(|_| self.awake).map(|since| since + REST);
        let tell = self.has_news().then(|| self.told_at + TELL);
        let looks_around = self.looks_around();
        let game = self.game.as_ref().and_then(|game| game.due(looks_around));
        [listen, rest, tell, game, self.save_settings_at].into_iter().flatten().min()
    }

    fn is_current(&self, game: u64) -> bool {
        self.game.as_ref().is_some_and(|current| current.number == game)
    }

    /// Has some work done elsewhere, and goes on with its result.
    fn later<T: Send + 'static>(
        &self,
        by: &Runner,
        work: impl FnOnce(&Ways) -> T + Send + 'static,
        then: impl FnOnce(&mut Self, T) + Send + 'static,
    ) {
        let ways = self.ways.clone();
        by.run(move || {
            let what: Box<dyn FnOnce(&mut Self) + Send> = match guarded(|| work(&ways)) {
                Some(result) => Box::new(|desk| {
                    desk.troubles.set(Place::Errands, None);
                    then(desk, result);
                }),
                // If somebody waits for an answer, their question says itself that nothing came of it.
                None => Box::new(|desk| desk.troubles.set(Place::Errands, Some(has_stumbled("An errand")))),
            };
            // If there is no desk any more, nothing follows.
            let _ = ways.desk.send(Message::Then(what));
        });
    }

    fn status(&self) -> Status {
        let game = self.game.as_ref();
        Status {
            target: game.map(|game| game.target.clone()),
            profile: game.map(|game| game.profile.id.clone()),
            paused: self.paused,
            has_text_box: game.is_some_and(|game| game.profile.areas.text.is_some()),
            // Without a loudspeaker the words only wait for one.
            speaking: !self.paused && !self.mouth.is_empty() && self.mouth.feed().is_some(),
            line: self.shown.line().cloned(),
            pace: game.map_or(self.settings.speech.pace, |game| game.pacing.pace()),
            trouble: self.troubles.worst().to_owned(),
            delay_ms: self.delay.middle(),
        }
    }

    fn has_news(&self) -> bool {
        !self.followers.is_empty() && self.told != self.status()
    }

    fn follow(&mut self, client: Client) {
        client.tell(News::Status { status: Box::new(self.status()) });
        if !self.followers.contains(&client) {
            self.followers.push(client);
        }
    }

    fn tell(&mut self, news: &News) {
        self.followers.retain(|client| {
            client.tell(news.clone());
            !client.is_lost()
        });
    }

    fn tell_followers(&mut self) {
        if self.followers.is_empty() {
            return;
        }
        let status = self.status();
        if status != self.told {
            if self.now < self.told_at + TELL && self.told_at != Moment::default() {
                return;
            }
            (self.told, self.told_at) = (status.clone(), self.now);
            self.tell(&News::Status { status: Box::new(status) });
        }
        let word = self.mouth.progress().and_then(|(open, heard)| {
            let length = open.length.unwrap_or_else(|| open.utterance.estimated_length());
            self.shown.word(open.tag, heard, length)
        });
        if word != self.told_word {
            self.told_word = word;
            if let Some((from, to)) = word {
                self.tell(&News::Saying { from, to });
            }
        }
    }

    fn end(&mut self) {
        self.leave();
        if self.save_settings_at.is_some() {
            self.save_settings();
        }
        self.tell(&News::Bye);
    }
}
