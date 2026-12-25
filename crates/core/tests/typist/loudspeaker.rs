//! A voice that takes as long as people do, and a loudspeaker that reports how far it is.

use std::collections::VecDeque;
use std::time::Duration;

use locutura_core::{
    Attribution, Follower, Happening, Look, Moment, Order, Pacing, PassageId, Profile, Reading, Ticket,
    Utterance,
};

/// How long the reader sleeps between two rounds.
const ROUND: Duration = Duration::from_millis(20);
/// How long an engine needs until there is sound.
const FIRST_SOUND: Duration = Duration::from_millis(200);

/// Plays what [`Pacing`] orders and remembers all of it.
pub struct Loudspeaker {
    pub pacing: Pacing,
    pub now: Moment,
    queue: VecDeque<Sound>,
    /// What has been heard to its end.
    pub said: Vec<Utterance>,
    /// What was being heard when it was cut off.
    pub interrupted: Vec<Utterance>,
    /// Every passage that was left out.
    pub left_out: Vec<PassageId>,
    /// When "next" was pressed, and for which passage.
    pub pressed: Vec<(Moment, PassageId)>,
    /// Every change of the pace.
    pub paces: Vec<(Moment, f32)>,
    /// When each piece began to be heard.
    pub began: Vec<(Moment, PassageId)>,
    /// When each passage was there to be read.
    pub shown: Vec<(Moment, PassageId)>,
    pub paused: bool,
}

struct Sound {
    ticket: Ticket,
    utterance: Utterance,
    length: Duration,
    heard: Duration,
    ready: Moment,
}

impl Loudspeaker {
    pub fn new(reading: Reading, pace: f32) -> Self {
        Self {
            pacing: Pacing::new(reading, pace),
            now: Moment::default(),
            queue: VecDeque::new(),
            said: Vec::new(),
            interrupted: Vec::new(),
            left_out: Vec::new(),
            pressed: Vec::new(),
            paces: vec![(Moment::default(), pace)],
            began: Vec::new(),
            shown: Vec::new(),
            paused: false,
        }
    }

    pub fn pace(&self) -> f32 {
        self.paces.last().map_or(1.0, |(_, pace)| *pace)
    }

    /// Lets time pass.
    pub fn run(&mut self, millis: u64) {
        let until = self.now + Duration::from_millis(millis);
        while self.now < until {
            self.now = self.now + ROUND;
            self.play();
            self.obey();
        }
    }

    fn play(&mut self) {
        let Some(sound) = self.queue.front_mut().filter(|sound| !self.paused && sound.ready <= self.now)
        else {
            return;
        };
        if sound.heard.is_zero() {
            self.began.push((self.now, sound.utterance.passage));
        }
        sound.heard += ROUND.mul_f32(self.paces[self.paces.len() - 1].1);
        self.pacing.heard(sound.ticket, sound.heard);
        if sound.heard >= sound.length {
            self.pacing.said(sound.ticket);
            self.said.extend(self.queue.pop_front().map(|sound| sound.utterance));
        }
    }

    pub fn obey(&mut self) {
        for order in self.pacing.orders(self.now) {
            match order {
                Order::Say { ticket, utterance } => {
                    let length = utterance.estimated_length();
                    let ready = self.now + FIRST_SOUND;
                    self.queue.push_back(Sound { ticket, utterance, length, heard: Duration::ZERO, ready });
                }
                Order::Cut { ticket } => {
                    let Some(at) = self.queue.iter().position(|sound| sound.ticket == ticket) else {
                        continue;
                    };
                    let cut = self.queue.remove(at).filter(|sound| !sound.heard.is_zero());
                    self.interrupted.extend(cut.map(|sound| sound.utterance));
                }
                Order::Pace { pace } => self.paces.push((self.now, pace)),
                Order::Press { passage } => self.pressed.push((self.now, passage)),
                Order::LeftOut { passage } => self.left_out.push(passage),
            }
        }
    }

    /// Reads a whole performance aloud, from the looks to the last word.
    pub fn read_aloud(&mut self, looks: &[Look]) {
        let (mut follower, mut attribution) = (Follower::default(), Attribution::default());
        let (mut profile, reading) = (Profile::default(), Reading::default());
        for look in looks {
            while self.now < look.at {
                self.run(1);
            }
            for happening in follower.look(look) {
                if let Happening::Began { passage, .. } = happening {
                    self.shown.push((look.at, passage));
                }
                let attributed = attribution.attribute(&happening, &profile, &reading);
                profile.cast.extend(attributed.newcomer);
                self.pacing.happened(&happening);
                attributed.utterances.into_iter().for_each(|utterance| self.pacing.add(utterance));
            }
            self.obey();
        }
        while !self.pacing.is_silent() {
            self.run(100);
        }
    }

    /// The longest time between a passage being there to be read and its first sound.
    pub fn longest_wait(&self) -> Duration {
        let first_sound = |id| self.began.iter().find(|(_, passage)| *passage == id).map(|(at, _)| *at);
        let waits = self.shown.iter().filter_map(|(at, id)| Some(first_sound(*id)?.since(*at)));
        waits.max().unwrap_or_default()
    }

    pub fn heard(&self) -> String {
        self.said.iter().map(|said| said.text.as_str()).collect::<Vec<_>>().join(" ")
    }
}

/// A clause that ends a sentence if it ends with a full stop.
pub fn clause(id: u64, text: &str) -> Happening {
    Happening::Clause {
        passage: PassageId(id),
        text: text.to_owned(),
        ends_sentence: text.ends_with(['.', '!', '?']),
        own_line: false,
        since: Moment::default(),
    }
}
