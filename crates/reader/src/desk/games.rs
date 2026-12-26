//! Profiles, and finding out who is in a game.

use locutura_casting::{
    Findings, Key, Profiles, Research, StoreError, assistant_key, merge, read_answer, tidy,
};
use locutura_core::{CharacterId, Profile, Wanted};
use locutura_platform::{PlatformError, Target};
use locutura_protocol::{Answer, FoundGame, News, ProfileEntry};

use super::troubles::Place;
use super::{Desk, Ways};
use crate::client::Question;

/// Letters of a title that are kept. The longest titles belong to browsers and are mostly advertisement.
const LONGEST_TITLE: usize = 160;

impl Ways {
    /// The windows that could be read. Their titles are written by strangers, so whatever cannot be seen is
    /// taken out: it could not be kept in a profile, and in a terminal it could be a command.
    pub fn targets(&self) -> Result<Vec<Target>, PlatformError> {
        let tidied = |target: Target| Target {
            title: tidy(&target.title, LONGEST_TITLE),
            program: tidy(&target.program, LONGEST_TITLE),
            ..target
        };
        Ok(self.world.windows.targets()?.into_iter().map(tidied).collect())
    }

    /// The profiles on the disk. For the clerk only, who does one thing after the other.
    pub fn profiles(&self) -> Profiles {
        Profiles::in_folder(self.folders.profiles())
    }

    /// The profile for a window: the wanted one, or the one that fits, or a new one.
    pub fn profile_for(&self, window: &Target, wanted: Option<&str>) -> Result<Profile, StoreError> {
        let profiles = self.profiles();
        let known = match wanted {
            Some(id) => Some(profiles.load(id)?),
            None => profiles.find(&window.program, &window.title)?,
        };
        let title = [&window.title, &window.program].into_iter().find(|title| !title.trim().is_empty());
        let mut profile = known.unwrap_or_else(|| Profile {
            title: title.map_or("A game", |title| title.trim()).to_owned(),
            ..Profile::default()
        });
        let is_known = profile.programs.iter().any(|known| known.eq_ignore_ascii_case(&window.program));
        if !is_known && !window.program.is_empty() {
            profile.programs.push(window.program.clone());
        }
        if profile.id.is_empty() || !is_known {
            profiles.save(&mut profile)?;
        }
        Ok(profile)
    }
}

impl Desk {
    /// Keeps the profile of the game as it is now.
    pub(super) fn save_profile(&self) {
        let Some(mut profile) = self.game.as_ref().map(|game| self.without_strangers(&game.profile)) else {
            return;
        };
        self.later(
            &self.ways.clerk,
            move |ways| ways.profiles().save(&mut profile).err().map(|error| error.to_string()),
            |desk, trouble| desk.troubles.set(Place::Profile, trouble),
        );
    }

    pub(super) fn list_profiles(&self, question: Question) {
        self.later(
            &self.ways.clerk,
            |ways| ways.profiles().all(),
            |desk, all| {
                let found = match all {
                    Ok(found) => found,
                    Err(error) => return question.fail(error),
                };
                let broken = found.broken.first().map(ToString::to_string);
                desk.troubles.set(Place::Profile, broken);
                let entry = |profile: Profile| ProfileEntry {
                    cast: profile.cast.len(),
                    id: profile.id,
                    title: profile.title,
                };
                question
                    .answer(Answer::Profiles { profiles: found.profiles.into_iter().map(entry).collect() });
            },
        );
    }

    pub(super) fn show_profile(&self, question: Question, id: String) {
        self.with_profile(question, id, |_, question, profile| question.answer(shown(profile)));
    }

    /// Goes on with a profile: the one of the game as it is at the desk, any other one from the disk.
    fn with_profile(
        &self,
        question: Question,
        id: String,
        then: impl FnOnce(&mut Self, Question, Profile) + Send + 'static,
    ) {
        self.later(
            &self.ways.clerk,
            move |ways| ways.profiles().load(&id),
            |desk, profile| match profile {
                Err(error) => question.fail(error),
                Ok(profile) => {
                    let current = desk.game.as_ref().map(|game| &game.profile);
                    let current = current.filter(|current| current.id == profile.id);
                    let profile = current.map_or(profile, |current| desk.without_strangers(current));
                    then(desk, question, profile);
                }
            },
        );
    }

    /// The profile without those who may be nobody.
    fn without_strangers(&self, profile: &Profile) -> Profile {
        let mut profile = profile.clone();
        if let Some(game) = self.game.as_ref().filter(|game| game.profile.id == profile.id) {
            profile.cast.retain(|somebody| !game.strangers.contains(&somebody.id));
        }
        profile
    }

    /// Keeps a profile that has been changed, gives a voice to whoever has none, and uses it if it is that of
    /// the game.
    pub(super) fn keep_profile(&self, question: Question, mut profile: Profile) {
        self.give_voices(&mut profile);
        self.later(
            &self.ways.clerk,
            move |ways| ways.profiles().save(&mut profile).map(|()| profile),
            |desk, saved| match saved {
                Err(error) => question.fail(error),
                Ok(profile) => {
                    desk.use_profile(&profile);
                    let id = profile.id.clone();
                    question.answer(shown(profile));
                    desk.tell(&News::Profile { id });
                }
            },
        );
    }

    fn use_profile(&mut self, profile: &Profile) {
        let Some(game) = &mut self.game else { return };
        if game.profile.id != profile.id {
            return;
        }
        let before = std::mem::replace(&mut game.profile, profile.clone()).areas;
        self.look_at(before, profile.areas);
        self.cast();
    }

    pub(super) fn delete_profile(&self, question: Question, id: String) {
        if self.game.as_ref().is_some_and(|game| game.profile.id == id) {
            return question.fail("This game is being read at the moment. Stop reading it first.");
        }
        self.later(
            &self.ways.clerk,
            move |ways| ways.profiles().delete(&id).map(|()| id),
            |desk, deleted| match deleted {
                Err(error) => question.fail(error),
                Ok(id) => {
                    question.done();
                    desk.tell(&News::Profile { id });
                }
            },
        );
    }

    pub(super) fn import_profile(&self, question: Question, path: std::path::PathBuf) {
        self.later(
            &self.ways.clerk,
            move |ways| ways.profiles().import(&path),
            |desk, imported| match imported {
                Err(error) => question.fail(error),
                Ok(profile) => desk.keep_profile(question, profile),
            },
        );
    }

    pub(super) fn export_profile(&self, question: Question, id: String, path: std::path::PathBuf) {
        self.ways.clerk.run({
            let ways = self.ways.clone();
            move || question.settle(ways.profiles().export(&id, &path).map(|()| Answer::Done))
        });
    }

    pub(super) fn recast_in_profile(
        &mut self,
        question: Question,
        id: String,
        who: Option<CharacterId>,
        wanted: Wanted,
    ) {
        // Whoever is given a voice by the player is somebody.
        if let (Some(game), Some(who)) = (self.game.as_mut().filter(|game| game.profile.id == id), &who) {
            game.strangers.remove(who);
        }
        self.with_profile(question, id, move |desk, question, mut profile| {
            match desk.recast(&mut profile, who.as_ref(), wanted) {
                Ok(()) => desk.keep_profile(question, profile),
                Err(why) => question.fail(why),
            }
        });
    }

    pub(super) fn search_games(&self, question: Question, title: String) {
        let settings = self.settings.clone();
        let ways = self.ways.clone();
        self.ways.errands.run(move || {
            let research = Research::new(ways.world.web, &settings, None);
            question.settle(
                research
                    .search(&title)
                    .map(|search| Answer::Games { games: search.games.into_iter().map(as_told).collect() }),
            );
        });
    }

    pub(super) fn research(&self, question: Question, key: String, profile: Option<String>) {
        let settings = self.settings.clone();
        self.later(
            &self.ways.errands,
            move |ways| Research::new(ways.world.web.clone(), &settings, key_if_any()).look_up(&key),
            |desk, findings| match findings {
                Err(error) => question.fail(error),
                Ok(findings) => desk.take_findings(question, findings, profile),
            },
        );
    }

    pub(super) fn research_by_hand(
        &self,
        question: Question,
        title: &str,
        text: &str,
        profile: Option<String>,
    ) {
        match read_answer(title, text, "a language model") {
            Err(error) => question.fail(error),
            Ok(findings) => self.take_findings(question, findings, profile),
        }
    }

    fn take_findings(&self, question: Question, findings: Findings, profile: Option<String>) {
        let put = |desk: &mut Self, question, mut profile| {
            for remark in merge(&mut profile, findings) {
                tracing::debug!(remark, "research");
            }
            desk.keep_profile(question, profile);
        };
        match profile {
            Some(id) => self.with_profile(question, id, put),
            None => self.later(&self.ways.clerk, |_| (), |desk, ()| put(desk, question, Profile::default())),
        }
    }
}

/// The key of the assistant. Most assistants on the player's own computer need none, and not every system has a
/// place to keep one. An assistant that wants one says so itself.
pub(super) fn key_if_any() -> Option<Key> {
    assistant_key().unwrap_or_else(|error| {
        tracing::debug!(%error, "no key for the assistant");
        None
    })
}

fn shown(profile: Profile) -> Answer {
    Answer::Profile { profile: Box::new(profile) }
}

fn as_told(game: locutura_casting::FoundGame) -> FoundGame {
    FoundGame { key: game.key, title: game.title, year: game.year, source: game.source }
}
