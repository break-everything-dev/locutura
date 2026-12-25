use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};
use locutura_audio::{Feed, Mixer, Sounding, mixer};
use locutura_casting::{Folders, Http};
use locutura_core::{Areas, Moment, Profile, Settings};
use locutura_protocol::{Answer, News, Reply, Request, Status};
use locutura_testkit::Playthrough;

use super::{MadeUpGame, NoInternet, NobodyListens, world};
use crate::client::{Client, Outgoing, Question};
use crate::desk::{Desk, Inbox, Message, Ways};
use crate::eyes::{Eyes, EyesOrder};
use crate::runner::Runner;
use crate::scene::{Scene, SceneOrder};
use crate::sound::{SoundNews, SoundOrder};
use crate::voice::{Voice, VoiceOrder};
use crate::world::{Key, Windows as _, World};

const RATE: u32 = 48_000;
/// One step of the clock: as much sound as a sound card asks for at once.
const STEP: Duration = Duration::from_millis(10);
const SAMPLES: usize = RATE as usize / 100;

/// Something that was heard.
#[derive(Debug, Clone, PartialEq)]
pub struct Heard {
    /// Its number.
    tag: u64,
    /// The engine's name for the voice.
    pub voice: String,
    /// The words.
    pub text: String,
    /// When its first sound came.
    pub began: Moment,
    /// When it had been said to its end. Nothing if it was cut.
    pub ended: Option<Moment>,
}

/// The whole chain from the picture to the loudspeaker, on one thread and in simulated time.
pub struct Rehearsal {
    /// The game that is read.
    pub game: Arc<MadeUpGame>,
    clock: Arc<AtomicU64>,
    ways: Ways,
    inbox: Inbox,
    desk: Desk,
    eyes: (Eyes, Receiver<EyesOrder>),
    voice: (Voice, Receiver<VoiceOrder>),
    scene: (Scene, Receiver<SceneOrder>),
    sound: Receiver<SoundOrder>,
    soundings: Sender<Sounding>,
    feed: Option<Feed>,
    mixer: Option<Mixer>,
    awake: bool,
    client: Client,
    replies: Receiver<Outgoing>,
    questions: u64,
    /// Whatever the voice was told to say, by number: voice and words.
    ordered: Vec<(u64, String, String)>,
    /// Everything that was heard, in order.
    pub heard: Vec<Heard>,
    /// The loudest sample in each step of 10 ms.
    pub loudness: Vec<f32>,
    /// The last that the desk has told its clients.
    pub status: Status,
    /// Everything else that it has told them.
    pub news: Vec<News>,
}

/// A rehearsal of this play. Files go into `home`. It begins as soon as somebody asks for the window to be read.
pub fn rehearse(play: Playthrough, settings: Settings, home: &std::path::Path) -> Rehearsal {
    rehearse_with(play, settings, home, Arc::new(NoInternet))
}

/// The same with somebody who answers questions to the internet and to the assistant.
pub fn rehearse_with(
    play: Playthrough,
    settings: Settings,
    home: &std::path::Path,
    web: Arc<dyn Http>,
) -> Rehearsal {
    let clock = Arc::new(AtomicU64::new(0));
    let time = clock.clone();
    let time = Arc::new(move || Duration::from_micros(time.load(Relaxed)));
    let game = MadeUpGame::new(play, (1280, 720), time);
    let (eyes, eyes_orders) = unbounded();
    let (voice, voice_orders) = unbounded();
    let (scene, scene_orders) = unbounded();
    let (sound, sound_orders) = unbounded();
    let (desk, messages) = unbounded();
    let (keys, pressed) = unbounded();
    let (soundings_in, soundings) = unbounded();
    let ways = Ways {
        eyes,
        voice,
        sound,
        scene,
        desk: desk.clone(),
        keys,
        errands: Runner::at_once(),
        clerk: Runner::at_once(),
        world: World { web, ..world(&game, Arc::new(NobodyListens)) },
        folders: Folders::within(home),
    };
    let (client, replies) = Client::new();
    let mut rehearsal = Rehearsal {
        eyes: (Eyes::new(ways.world.sight.clone(), desk.clone()), eyes_orders),
        voice: (Voice::new(ways.world.speech.clone(), desk.clone()), voice_orders),
        scene: (Scene::new(ways.world.sight.clone(), desk), scene_orders),
        sound: sound_orders,
        desk: Desk::new(ways.clone(), settings, ""),
        inbox: Inbox { messages, soundings, keys: pressed },
        soundings: soundings_in,
        ways,
        game,
        clock,
        feed: None,
        mixer: None,
        awake: true,
        client,
        replies,
        questions: 0,
        ordered: Vec::new(),
        heard: Vec::new(),
        loudness: Vec::new(),
        status: Status::default(),
        news: Vec::new(),
    };
    rehearsal.ask(Request::Follow);
    rehearsal
}

impl Rehearsal {
    /// What the clock shows.
    pub fn now(&self) -> Duration {
        Duration::from_micros(self.clock.load(Relaxed))
    }

    /// Has the game read, with these areas and this profile's cast.
    ///
    /// # Panics
    /// If the profile cannot be kept.
    pub fn watch(&mut self, profile: Profile, approved: Option<Areas>) {
        let mut profile = Profile { areas: approved.unwrap_or_default(), ..profile };
        profile.programs = vec!["lamp.exe".to_owned()];
        if profile.title.is_empty() {
            "The Last Lamp of Averley".clone_into(&mut profile.title);
        }
        let saved = self.ways.profiles().save(&mut profile);
        assert!(saved.is_ok(), "{saved:?}");
        self.ask(Request::Watch { target: MadeUpGame::WINDOW, profile: None });
    }

    /// Asks the desk for something and returns what it has answered by now, if it has.
    pub fn ask(&mut self, request: Request) -> Option<Result<Answer, String>> {
        self.questions += 1;
        let (asked, now) = (self.questions, self.moment());
        self.desk.receive(Message::Asked(Question::new(self.client.clone(), asked), request), now);
        self.settle();
        let mut answer = None;
        for reply in self.replies.try_iter().collect::<Vec<_>>() {
            let Outgoing::Reply(reply) = reply else { continue };
            match reply {
                Reply::Ok { id, ok } if id == asked => answer = Some(Ok(*ok)),
                Reply::Failed { id, failed } if id == asked => answer = Some(Err(failed)),
                Reply::News { news } => self.note(*news),
                Reply::Ok { .. } | Reply::Failed { .. } => {}
            }
        }
        answer
    }

    /// Presses a shortcut.
    pub fn press(&mut self, key: Key) {
        let now = self.moment();
        self.desk.press(key, now);
        self.settle();
    }

    /// Unplugs the loudspeaker, or plugs one in.
    pub fn plug(&mut self, there: bool) {
        (self.feed, self.mixer) = (None, None);
        let news = if there { self.open_mixer() } else { SoundNews::Silent("No loudspeaker.".to_owned()) };
        let now = self.moment();
        self.desk.receive(Message::Sound(news), now);
        self.settle();
    }

    /// Lets time pass.
    pub fn play(&mut self, for_how_long: Duration) {
        let end = self.now() + for_how_long;
        while self.now() < end {
            self.clock.fetch_add(STEP.as_micros() as u64, Relaxed);
            self.step();
        }
    }

    /// Lets time pass until something is so, but no longer than that. Returns whether it is.
    pub fn play_until(&mut self, longest: Duration, is_so: impl Fn(&Self) -> bool) -> bool {
        let end = self.now() + longest;
        while !is_so(self) {
            if self.now() >= end {
                return false;
            }
            self.play(STEP);
        }
        true
    }

    /// Everything that was said to its end or not, joined: who with which voice, one after the other.
    pub fn words(&self) -> String {
        self.heard.iter().map(|heard| heard.text.as_str()).collect::<Vec<_>>().join(" ")
    }

    /// Whether the voice is silent and nothing more is on its way.
    pub fn is_silent(&self) -> bool {
        self.loudness.iter().rev().take(60).all(|&loudness| loudness < 0.01)
    }

    /// Whether the sound card is awake.
    pub const fn is_awake(&self) -> bool {
        self.awake
    }

    /// Lets time pass and counts how often the eyes look and how often the desk is woken.
    pub fn work_in(&mut self, for_how_long: Duration) -> (u32, u32) {
        let end = self.now() + for_how_long;
        let (mut looks, mut wakes) = (0, 0);
        while self.now() < end {
            let next = self.moment() + STEP;
            looks += u32::from(self.eyes.0.due().is_some_and(|due| due <= next));
            wakes +=
                u32::from(self.desk.due().is_some_and(|due| due <= next) || !self.inbox.messages.is_empty());
            self.play(STEP);
        }
        (looks, wakes)
    }

    fn moment(&self) -> Moment {
        Moment(self.now())
    }

    fn step(&mut self) {
        let now = self.moment();
        while self.eyes.0.due().is_some_and(|due| due <= now) {
            self.eyes.0.step(now);
        }
        self.settle();
        let mut out = [0.0; SAMPLES];
        if let Some(mixer) = self.mixer.as_mut().filter(|_| self.awake) {
            mixer.fill(&mut out);
        }
        self.loudness.push(out.iter().fold(0.0, |loudest: f32, sample| sample.abs().max(loudest)));
        for sounding in self.inbox.soundings.try_iter().collect::<Vec<_>>() {
            self.note_sound(sounding);
            self.desk.hear(sounding, now);
        }
        self.settle();
        for reply in self.replies.try_iter().collect::<Vec<_>>() {
            if let Outgoing::Reply(Reply::News { news }) = reply {
                self.note(*news);
            }
        }
    }

    /// Lets everybody do what they have been told, until nobody has anything more to do.
    fn settle(&mut self) {
        let now = self.moment();
        loop {
            self.desk.settle(now);
            let mut quiet = true;
            for order in self.eyes.1.try_iter() {
                self.eyes.0.obey(order, now);
                quiet = false;
            }
            for order in self.voice.1.try_iter() {
                if let VoiceOrder::Say(speaking) = &order {
                    let (voice, text) = (speaking.voice.voice.clone(), speaking.text.clone());
                    self.ordered.push((speaking.tag, voice, text));
                }
                self.voice.0.obey(order);
                quiet = false;
            }
            for order in self.scene.1.try_iter() {
                self.scene.0.obey(order);
                quiet = false;
            }
            for order in self.sound.try_iter().collect::<Vec<_>>() {
                match order {
                    SoundOrder::Wake => self.awake = true,
                    SoundOrder::Rest => self.awake = false,
                    SoundOrder::Device(_) => {
                        let news = self.open_mixer();
                        self.desk.receive(Message::Sound(news), now);
                    }
                }
                quiet = false;
            }
            for message in self.inbox.messages.try_iter() {
                self.desk.receive(message, now);
                quiet = false;
            }
            if quiet {
                return;
            }
        }
    }

    fn open_mixer(&mut self) -> SoundNews {
        let (feed, mixer) = mixer(RATE, self.soundings.clone());
        (self.feed, self.mixer, self.awake) = (Some(feed.clone()), Some(mixer), true);
        SoundNews::Open(feed)
    }

    fn note(&mut self, news: News) {
        match news {
            News::Status { status } => self.status = *status,
            other => self.news.push(other),
        }
    }

    fn note_sound(&mut self, sounding: Sounding) {
        let now = self.moment();
        match sounding {
            Sounding::Started(tag) => {
                let ordered = self.ordered.iter().find(|(ordered, ..)| *ordered == tag);
                self.heard.extend(ordered.map(|(tag, voice, text)| Heard {
                    tag: *tag,
                    voice: voice.clone(),
                    text: text.clone(),
                    began: now,
                    ended: None,
                }));
            }
            Sounding::Ended(tag) => {
                if let Some(heard) = self.heard.iter_mut().rfind(|heard| heard.tag == tag) {
                    heard.ended = Some(now);
                }
            }
        }
    }

    /// The target of the game, for those who look at the desktop.
    pub fn window(&self) -> Option<locutura_platform::Target> {
        self.game.targets().ok()?.pop()
    }
}
