//! From orders to sound, and what is heard.

use locutura_audio::Sounding;
use locutura_core::{Kind, PassageId, Speaker, Utterance, VoiceChoice};

use super::troubles::Place;
use super::watching::Game;
use super::{Desk, REST};
use crate::sound::{SoundNews, SoundOrder};

/// What is said to try out a voice. It has a question, a pause and a name in it.
const SAMPLE: &str =
    "The harbour is quiet tonight. Shall we go, before somebody asks what we are doing here?";

impl Desk {
    /// Hands to the voice whatever it does not have yet.
    pub(super) fn speak(&mut self) {
        if self.mouth.is_empty() {
            return;
        }
        self.wake_loudspeaker();
        let profile = self.game.as_ref().map(|game| &game.profile);
        let engine = self.engine.as_ref().map(|engine| engine.id.as_str());
        self.mouth.send(|speaker| {
            let (profile, engine) = (profile?, engine?);
            let voices = match speaker {
                Speaker::Narrator => None,
                Speaker::Character(id) => profile.cast.iter().find(|somebody| somebody.id == *id),
            };
            // If the cast is full, whoever is not in it speaks with the voice of the narrator.
            let own = voices.and_then(|somebody| somebody.voices.on(engine));
            own.or_else(|| profile.narrator.on(engine)).cloned()
        });
    }

    /// Takes note of what the player hears at this moment.
    pub fn hear(&mut self, sounding: Sounding, now: locutura_core::Moment) {
        self.now = now;
        match sounding {
            Sounding::Started(tag) => {
                let Some(open) = self.mouth.begin(tag) else { return };
                if let Some(since) = open.since {
                    self.delay.note(now.since(since));
                }
                let name = name_of(&open.utterance.speaker, self.game.as_ref());
                self.shown.begin(tag, &open.utterance, &name);
            }
            Sounding::Ended(tag) => self.has_been_said(tag),
        }
    }

    pub(super) fn has_been_said(&mut self, tag: u64) {
        let Some(open) = self.mouth.end(tag) else { return };
        match (open.ticket, &mut self.game) {
            (Some(ticket), Some(game)) => game.pacing.said(ticket),
            // Somebody has tried out a voice during a pause.
            _ => self.hold_sound(self.paused),
        }
    }

    pub(super) fn change_loudspeaker(&mut self, news: SoundNews) {
        match news {
            SoundNews::Open(feed) => {
                feed.controls().set_volume(self.settings.speech.volume);
                feed.controls().set_pace(self.pace());
                feed.controls().set_paused(self.paused);
                self.mouth.connect(Some(feed));
                self.shown.close();
                (self.awake, self.silent_since) = (true, None);
                self.troubles.set(Place::Sound, None);
            }
            SoundNews::Silent(why) => {
                self.mouth.connect(None);
                self.troubles.set(Place::Sound, Some(why));
            }
        }
    }

    pub(super) fn pause(&mut self, paused: bool) {
        self.paused = paused;
        if let Some(game) = &mut self.game {
            if paused { game.pacing.pause() } else { game.pacing.resume() }
        }
        self.hold_sound(paused);
        if !paused {
            self.wake_loudspeaker();
        }
    }

    fn hold_sound(&self, hold: bool) {
        self.mouth.feed().inspect(|feed| feed.controls().set_paused(hold));
    }

    pub(super) fn repeat(&mut self) {
        if let Some(game) = &mut self.game {
            game.pacing.repeat();
            self.shown.close();
        }
    }

    pub(super) fn skip(&mut self) {
        if let Some(game) = &mut self.game {
            game.pacing.skip();
        }
    }

    /// Lets the player hear a voice. Whatever is being said has to give way.
    pub(super) fn try_out(&mut self, voice: VoiceChoice, text: Option<String>) {
        if let Some(game) = &mut self.game {
            game.pacing.skip();
        }
        self.give_orders();
        self.hold_sound(false);
        self.shown.close();
        let text = text.filter(|text| !text.trim().is_empty()).unwrap_or_else(|| SAMPLE.to_owned());
        let utterance = Utterance {
            passage: PassageId::default(),
            speaker: Speaker::Narrator,
            kind: Kind::Narration,
            text,
            ends_sentence: true,
        };
        self.mouth.try_out(utterance, voice);
        self.wake_loudspeaker_in_any_case();
    }

    fn wake_loudspeaker_in_any_case(&mut self) {
        self.silent_since = None;
        if !self.awake {
            self.awake = true;
            self.order_sound(SoundOrder::Wake);
        }
    }

    /// A sound card that plays silence keeps the processor awake as well.
    pub(super) fn let_loudspeaker_rest(&mut self) {
        let is_idle = self.mouth.is_empty()
            || (self.paused && self.mouth.being_heard().is_none_or(|open| open.ticket.is_some()));
        if !is_idle {
            self.silent_since = None;
            return;
        }
        let since = *self.silent_since.get_or_insert(self.now);
        if self.awake && self.now.since(since) >= REST {
            self.awake = false;
            self.order_sound(SoundOrder::Rest);
        }
    }

    pub(super) fn order_sound(&self, order: SoundOrder) {
        // Without that thread, the program is about to end.
        let _ = self.ways.sound.send(order);
    }

    /// The pace that is to be heard at the moment.
    pub(super) fn pace(&self) -> f32 {
        self.game.as_ref().map_or(self.settings.speech.pace, |game| game.pacing.pace())
    }
}

/// The name of whoever says something, for people. The narrator has none.
pub(super) fn name_of(speaker: &Speaker, game: Option<&Game>) -> String {
    let Speaker::Character(id) = speaker else { return String::new() };
    let mut cast = game.into_iter().flat_map(|game| &game.profile.cast);
    cast.find(|person| person.id == *id).map_or_else(String::new, |person| person.name.clone())
}
