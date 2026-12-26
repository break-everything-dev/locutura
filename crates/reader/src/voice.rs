//! The thread that speaks.
//!
//! It makes the sound of one line after the other and puts it into the [`Feed`]. If a line is not wanted
//! any more, the feed says so, and the engine stops in the middle. While nobody waits for a line, voices are
//! made ready that will probably be needed.

use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, TryRecvError};
use locutura_audio::Feed;
use locutura_core::{Pronunciation, VoiceCard, VoiceChoice};
use locutura_platform::Work;
use locutura_speech::{Engine, Line, SpeechError};

use crate::desk::Message;
use crate::guard::{guarded, has_stumbled};
use crate::runner::yield_to_game;
use crate::world::Speech;

/// What the voice is told.
#[derive(Clone)]
pub enum VoiceOrder {
    /// Speak with this engine from now on.
    Engine(String),
    /// Pronounce words like this from now on.
    Learn(Vec<Pronunciation>),
    /// These voices will be needed, the first one soonest. Forget those that were named before.
    Prepare(Vec<String>),
    /// Say something.
    Say(Speaking),
}

/// Something to be said.
#[derive(Clone)]
pub struct Speaking {
    /// Comes back in all reports. No two have the same.
    pub tag: u64,
    /// The words.
    pub text: String,
    /// Who says them.
    pub voice: VoiceChoice,
    /// Whether the voice falls at the end.
    pub ends_sentence: bool,
    /// How loud, 1 being usual: thoughts are quieter.
    pub gain: f32,
    /// Silence before it.
    pub before: Duration,
    /// Silence after it.
    pub after: Duration,
    /// Where the sound goes.
    pub feed: Feed,
}

/// What the voice has to say about its work.
#[derive(Debug, Clone, PartialEq)]
pub enum VoiceNews {
    /// The engine can speak, with these voices.
    Ready {
        /// Which engine.
        engine: String,
        /// Its voices.
        voices: Vec<VoiceCard>,
    },
    /// The engine cannot be used.
    NotReady {
        /// Which engine.
        engine: String,
        /// Why, for people.
        why: String,
    },
    /// The sound of this one is complete and this long.
    Made {
        /// [`Speaking::tag`].
        tag: u64,
        /// At the pace 1, without the silence around it.
        length: Duration,
    },
    /// This one could not be said.
    Failed {
        /// [`Speaking::tag`].
        tag: u64,
        /// Why, for people.
        why: String,
    },
}

/// Speaks with one engine, and now and then with another.
pub struct Voice {
    speech: Arc<dyn Speech>,
    news: Sender<Message>,
    /// The name of the engine that should speak.
    id: String,
    engine: Option<Box<dyn Engine>>,
    words: Vec<Pronunciation>,
    to_prepare: VecDeque<String>,
}

impl Voice {
    /// A voice without an engine.
    pub fn new(speech: Arc<dyn Speech>, news: Sender<Message>) -> Self {
        Self { speech, news, id: String::new(), engine: None, words: Vec::new(), to_prepare: VecDeque::new() }
    }

    /// Follows orders until nobody can give any more.
    pub fn run(mut self, orders: &Receiver<VoiceOrder>) {
        yield_to_game(Work::Punctual);
        loop {
            let order = match orders.try_recv() {
                Err(TryRecvError::Empty) if self.prepare_one() => continue,
                Err(TryRecvError::Empty) => orders.recv().ok(),
                order => order.ok(),
            };
            let Some(order) = order else { return };
            self.obey(order);
        }
    }

    /// Does what it is told. A line that brings the engine down is reported as one that could not be said, and
    /// the engine is opened again for the next one.
    pub fn obey(&mut self, order: VoiceOrder) {
        let tag = if let VoiceOrder::Say(speaking) = &order { Some(speaking.tag) } else { None };
        if guarded(|| self.do_as_told(order)).is_none() {
            self.begin_anew(tag);
        }
    }

    fn begin_anew(&mut self, tag: Option<u64>) {
        let why = has_stumbled("The voice");
        if let Some(tag) = tag {
            self.tell(VoiceNews::Failed { tag, why: why.clone() });
        }
        let broken = self.engine.take();
        // Whatever is broken may break once more when it is put away.
        guarded(|| drop(broken));
        let id = self.id.clone();
        if guarded(|| self.change_engine(id.clone())).is_none() {
            self.engine = None;
            self.tell(VoiceNews::NotReady { engine: id, why });
        }
    }

    fn do_as_told(&mut self, order: VoiceOrder) {
        match order {
            VoiceOrder::Engine(id) => self.change_engine(id),
            VoiceOrder::Learn(words) => {
                if let Some(engine) = &mut self.engine {
                    engine.learn(&words);
                }
                self.words = words;
            }
            VoiceOrder::Prepare(voices) => self.to_prepare = voices.into(),
            VoiceOrder::Say(speaking) => self.say(&speaking),
        }
    }

    /// Makes the next voice ready. Returns whether there was one.
    pub fn prepare_one(&mut self) -> bool {
        guarded(|| self.prepare_next()).unwrap_or_else(|| {
            self.begin_anew(None);
            false
        })
    }

    fn prepare_next(&mut self) -> bool {
        let Some(voice) = self.to_prepare.pop_front() else { return false };
        if let Some(engine) = &mut self.engine
            && let Err(error) = engine.prepare(&voice)
        {
            // It will be reported when the voice has something to say.
            tracing::debug!(%error, "a voice could not be made ready");
        }
        true
    }

    fn change_engine(&mut self, id: String) {
        if self.engine.as_ref().is_some_and(|engine| engine.id() == id) {
            return;
        }
        self.id.clone_from(&id);
        // First the old one goes, so that the two are never in memory together.
        (self.engine, self.to_prepare) = (None, VecDeque::new());
        match self.open(&id) {
            Ok(engine) => {
                self.tell(VoiceNews::Ready { engine: id, voices: engine.voices().to_vec() });
                self.engine = Some(engine);
            }
            Err(error) => self.tell(VoiceNews::NotReady { engine: id, why: error.to_string() }),
        }
    }

    fn open(&self, id: &str) -> Result<Box<dyn Engine>, SpeechError> {
        let mut engine = self.speech.open(id)?;
        engine.learn(&self.words);
        Ok(engine)
    }

    fn say(&mut self, speaking: &Speaking) {
        let tag = speaking.tag;
        let said = match &mut self.engine {
            Some(engine) if engine.id() == speaking.voice.engine => speak(engine.as_mut(), speaking),
            // Somebody wants to hear what a voice of another engine is like.
            _ => self.open(&speaking.voice.engine).and_then(|mut guest| speak(guest.as_mut(), speaking)),
        };
        match said {
            Ok(Some(length)) => self.tell(VoiceNews::Made { tag, length }),
            Ok(None) => {}
            Err(error) => self.tell(VoiceNews::Failed { tag, why: error.to_string() }),
        }
    }

    fn tell(&self, news: VoiceNews) {
        // If nobody listens, the program is about to end.
        let _ = self.news.send(Message::Voice(news));
    }
}

/// Says a line and returns how long it is, or nothing if it was cut.
fn speak(engine: &mut dyn Engine, speaking: &Speaking) -> Result<Option<Duration>, SpeechError> {
    let rate = engine.sample_rate();
    let mut piece = speaking.feed.begin(speaking.tag, rate, speaking.voice.shift);
    // Without sound this only asks whether anybody still wants to hear it.
    let silence = vec![0.0; (speaking.before.as_secs_f32() * rate as f32) as usize];
    let mut flow = piece.push(&silence);
    if flow.is_break() {
        return Ok(None);
    }
    let line = Line {
        text: &speaking.text,
        voice: &speaking.voice.voice,
        pace: speaking.voice.pace,
        ends_sentence: speaking.ends_sentence,
    };
    let (mut samples, mut scaled) = (0, Vec::new());
    engine.speak(&line, &mut |sound| {
        samples += sound.len();
        scaled.clear();
        scaled.extend(sound.iter().map(|sample| sample * speaking.gain));
        flow = piece.push(&scaled);
        flow
    })?;
    if flow == ControlFlow::Break(()) || piece.finish(speaking.after).is_break() {
        return Ok(None);
    }
    Ok(Some(Duration::from_secs_f64(samples as f64 / f64::from(rate))))
}
