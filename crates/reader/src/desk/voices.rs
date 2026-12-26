//! Engines, and who has which voice.

use locutura_casting::{cast, recast, welcome};
use locutura_core::{Character, CharacterId, Profile, VoiceCard, Wanted};

use super::Desk;
use super::troubles::Place;
use crate::voice::{VoiceNews, VoiceOrder};
use crate::world::EngineCard;

/// So many voices are made ready before anybody speaks. More would cost memory for people who may never
/// appear.
const READY: usize = 8;

/// The engine that speaks.
#[derive(Debug, Clone, PartialEq)]
pub struct Duty {
    pub id: String,
    pub voices: Vec<VoiceCard>,
}

impl Desk {
    /// Finds out which engine is to speak: the one from the settings, or else the best one that can.
    pub(super) fn choose_engine(&mut self) {
        self.later(
            &self.ways.clerk,
            |ways| ways.world.speech.engines(),
            |desk, engines| desk.employ(&engines),
        );
    }

    fn employ(&mut self, engines: &[EngineCard]) {
        let wanted = &self.settings.speech.engine;
        let can = |engine: &&EngineCard| engine.needs.is_none() && !self.refused.contains(&engine.id);
        let chosen = engines.iter().filter(can).find(|engine| engine.id == *wanted);
        let Some(engine) = chosen.or_else(|| engines.iter().find(can)) else {
            // If something only has to be fetched, `Engines` says so, and clients offer to do it.
            let hopeless = engines.iter().all(|engine| engine.needs.is_none());
            let trouble = hopeless.then(|| "No voice can speak on this computer.".to_owned());
            return trouble.into_iter().for_each(|trouble| self.troubles.set(Place::Speech, Some(trouble)));
        };
        if self.engine.as_ref().is_some_and(|duty| duty.id == engine.id) {
            return;
        }
        self.engine = None;
        self.order_voice(VoiceOrder::Engine(engine.id.clone()));
    }

    pub(super) fn hear_from_voice(&mut self, news: VoiceNews) {
        match news {
            VoiceNews::Ready { engine, voices } => {
                tracing::info!(engine, voices = voices.len(), "an engine is ready");
                self.engine = Some(Duty { id: engine, voices });
                self.cast();
            }
            VoiceNews::NotReady { engine, why } => self.dismiss(engine, why),
            VoiceNews::Made { tag, length } => {
                // Whatever was wrong with an earlier line is over.
                self.troubles.set(Place::Speech, None);
                if let Some(ticket) = self.mouth.lasts(tag, length)
                    && let Some(game) = &mut self.game
                {
                    game.pacing.lasts(ticket, length);
                }
            }
            VoiceNews::Failed { tag, why } => {
                tracing::warn!("a line could not be said");
                tracing::debug!(why);
                self.troubles.set(Place::Speech, Some(why));
                self.has_been_said(tag);
            }
        }
    }

    /// Somebody else has to speak instead.
    fn dismiss(&mut self, engine: String, why: String) {
        tracing::warn!(engine, "an engine cannot be used");
        tracing::debug!(why);
        self.troubles.set(Place::Speech, Some(why));
        self.refused.push(engine);
        self.choose_engine();
    }

    /// Whoever could not speak gets another chance, because files have come or the player wants it.
    pub(super) fn forgive_engines(&mut self) {
        self.refused.clear();
        self.troubles.set(Place::Speech, None);
        self.choose_engine();
    }

    /// Gives a voice to everybody in the profile who has none.
    pub(super) fn give_voices(&self, profile: &mut Profile) -> bool {
        self.engine.as_ref().is_some_and(|engine| cast(profile, &engine.id, &engine.voices))
    }

    /// Gives a voice to everybody in the game, and has them made ready.
    pub(super) fn cast(&mut self) {
        let (Some(game), Some(engine)) = (&mut self.game, &self.engine) else { return };
        let changed = cast(&mut game.profile, &engine.id, &engine.voices);
        self.order_voice(VoiceOrder::Learn(self.game_words()));
        self.prepare_voices(None);
        if changed {
            self.save_profile();
            self.tell_profile();
        }
    }

    fn game_words(&self) -> Vec<locutura_core::Pronunciation> {
        self.game.as_ref().map(|game| game.profile.words.clone()).unwrap_or_default()
    }

    /// Somebody speaks who is not in the profile. They get a voice at once, but the profile is only saved
    /// when it is certain that they are somebody.
    pub(super) fn welcome(&mut self, mut newcomer: Character) {
        let Some(game) = &mut self.game else { return };
        let id = newcomer.id.clone();
        if let Some(gender) = game.introductions.of(&newcomer.name) {
            newcomer.gender = gender;
        }
        let (engine, voices) = self.engine.as_ref().map_or(("", &[][..]), |duty| (&duty.id, &duty.voices));
        if welcome(&mut game.profile, newcomer, engine, voices) {
            game.strangers.insert(id.clone());
            self.prepare_voices(Some(&id));
        }
    }

    /// Somebody who was new has turned out to be somebody.
    pub(super) fn remember(&mut self, somebody: &CharacterId) {
        if self.game.as_mut().is_some_and(|game| game.strangers.remove(somebody)) {
            self.save_profile();
            self.tell_profile();
        }
    }

    /// Has the voices made ready that will be needed soonest: that of `first`, of the narrator, and of
    /// those who matter most.
    fn prepare_voices(&self, first: Option<&CharacterId>) {
        let (Some(game), Some(engine)) = (&self.game, &self.engine) else { return };
        let mut cast: Vec<&Character> = game.profile.cast.iter().collect();
        cast.sort_by_key(|somebody| std::cmp::Reverse(somebody.weight));
        let (now, later): (Vec<_>, Vec<_>) =
            cast.into_iter().partition(|somebody| Some(&somebody.id) == first);
        let voices = now.iter().map(|somebody| &somebody.voices);
        let voices =
            voices.chain([&game.profile.narrator]).chain(later.iter().map(|somebody| &somebody.voices));
        let mut wanted: Vec<String> = Vec::new();
        for choice in voices.filter_map(|voices| voices.on(&engine.id)) {
            if !wanted.contains(&choice.voice) {
                wanted.push(choice.voice.clone());
            }
        }
        wanted.truncate(READY);
        self.order_voice(VoiceOrder::Prepare(wanted));
    }

    /// Gives somebody another voice, because the player does not like the one they have.
    pub(super) fn recast(
        &mut self,
        profile: &mut Profile,
        who: Option<&CharacterId>,
        wanted: Wanted,
    ) -> Result<(), &'static str> {
        let engine =
            self.engine.as_ref().ok_or("The voices are still being loaded. Try again in a moment.")?;
        let unwanted = self.unwanted.entry((profile.id.clone(), who.cloned())).or_default();
        if recast(profile, who, wanted, &engine.id, &engine.voices, unwanted) {
            Ok(())
        } else {
            Err("There is no other voice for them, or they are not in the profile.")
        }
    }

    pub(super) fn order_voice(&self, order: VoiceOrder) {
        // Without a voice, the program is about to end.
        let _ = self.ways.voice.send(order);
    }
}
