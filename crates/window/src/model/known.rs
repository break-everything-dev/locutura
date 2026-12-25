//! Everything that the reader has told us, in one place.

use std::collections::BTreeMap;

use locutura_core::{Character, Profile, Settings, VoiceCard, VoiceChoice, Voices};
use locutura_protocol::{
    Answer, Download, EngineEntry, Host, News, ProfileEntry, Request, SpokenLine, Status, Target,
};

/// How we stand with the reader.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Connection {
    /// Nobody has answered yet, but somebody may.
    #[default]
    Looking,
    /// It listens.
    Here,
    /// It was here and has ended, because somebody wanted it to.
    Ended,
    /// It cannot be reached, and why.
    Unreachable(String),
}

/// Something that is being fetched.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fetching {
    /// Bytes so far.
    pub done: u64,
    /// Bytes altogether.
    pub total: u64,
    /// Why it has stopped. Empty if it goes on.
    pub trouble: String,
}

/// Everything that the reader has told us.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Known {
    /// How we stand with it.
    pub connection: Connection,
    /// How things are.
    pub status: Status,
    /// The letters of the line that are being said, from and to.
    pub saying: Option<(usize, usize)>,
    /// The settings.
    pub settings: Settings,
    /// The windows that could be read.
    pub targets: Vec<Target>,
    /// The games that are remembered.
    pub games: Vec<ProfileEntry>,
    /// What is remembered about those that somebody has looked at.
    pub profiles: BTreeMap<String, Profile>,
    /// The engines.
    pub engines: Vec<EngineEntry>,
    /// The voices of the engines that somebody has asked about.
    pub voices: BTreeMap<String, Vec<VoiceCard>>,
    /// What can be fetched.
    pub downloads: Vec<Download>,
    /// What is being fetched, by the id of the download.
    pub fetching: BTreeMap<String, Fetching>,
    /// The loudspeakers.
    pub devices: Vec<String>,
    /// Whom the reader might contact.
    pub hosts: Vec<Host>,
    /// Whether there is a key for the assistant.
    pub has_key: bool,
}

impl Known {
    /// Takes in what has happened, and says what has to be asked because of it.
    pub fn hear(&mut self, news: News) -> Vec<Request> {
        match news {
            News::Status { status } => {
                self.set_status(*status);
                self.missing_profile().into_iter().collect()
            }
            News::Settings { settings } => {
                self.settings = *settings;
                Vec::new()
            }
            News::Profile { id } => {
                let wanted = self.profiles.contains_key(&id) || self.status.profile.as_ref() == Some(&id);
                let mut questions = vec![Request::Profiles];
                questions.extend(wanted.then_some(Request::Profile { id }));
                questions
            }
            News::Saying { from, to } => {
                self.saying = Some((from, to));
                Vec::new()
            }
            News::Fetching { id, done, total, trouble } => {
                let over = done >= total && trouble.is_empty();
                if over {
                    self.fetching.remove(&id);
                    return vec![Request::Downloads, Request::Engines];
                }
                self.fetching.insert(id, Fetching { done, total, trouble });
                Vec::new()
            }
            News::Bye => {
                self.connection = Connection::Ended;
                Vec::new()
            }
            News::TogglePanel => Vec::new(),
        }
    }

    /// Remembers an answer. Those that only matter to whoever has asked are left out.
    pub fn learn(&mut self, answer: &Answer) {
        match answer {
            Answer::Status { status } => self.set_status((**status).clone()),
            Answer::Settings { settings } => self.settings = (**settings).clone(),
            Answer::Targets { targets } => self.targets.clone_from(targets),
            Answer::Profiles { profiles } => self.games.clone_from(profiles),
            Answer::Profile { profile } => {
                self.profiles.insert(profile.id.clone(), (**profile).clone());
            }
            Answer::Engines { engines } => self.engines.clone_from(engines),
            Answer::Downloads { downloads } => self.downloads.clone_from(downloads),
            Answer::Devices { devices } => self.devices.clone_from(devices),
            Answer::Hosts { hosts } => self.hosts.clone_from(hosts),
            Answer::Key { kept } => self.has_key = *kept,
            Answer::Done
            | Answer::Hello { .. }
            | Answer::Picture { .. }
            | Answer::Place { .. }
            | Answer::Read { .. }
            | Answer::Areas { .. }
            | Answer::Games { .. }
            | Answer::Question { .. }
            | Answer::Voices { .. } => {}
        }
    }

    /// The question for the profile of the game that is being read, if we do not have it.
    pub fn missing_profile(&self) -> Option<Request> {
        let id = self.status.profile.clone()?;
        (!self.profiles.contains_key(&id)).then_some(Request::Profile { id })
    }

    /// What is remembered about the game that is being read.
    pub fn playing(&self) -> Option<&Profile> {
        self.profiles.get(self.status.profile.as_ref()?)
    }

    /// Whether any engine can speak.
    pub fn can_speak(&self) -> bool {
        self.engines.iter().any(|engine| engine.ready)
    }

    /// The engine that speaks: the one from the settings, or the best one that is ready.
    pub fn engine(&self) -> Option<&EngineEntry> {
        let chosen = &self.settings.speech.engine;
        let wanted = self.engines.iter().find(|engine| engine.id == *chosen);
        wanted.or_else(|| self.engines.iter().find(|engine| engine.ready))
    }

    /// The voice of somebody on the engine that speaks. As long as nobody knows which one that is, any.
    pub fn voice_of<'voices>(&self, voices: &'voices Voices) -> Option<&'voices VoiceChoice> {
        match self.engine() {
            Some(engine) => voices.on(&engine.id),
            None => voices.iter().next(),
        }
    }

    /// The card of a voice, if its engine's voices are known.
    pub fn card(&self, engine: &str, voice: &str) -> Option<&VoiceCard> {
        self.voices.get(engine)?.iter().find(|card| card.id == voice)
    }

    fn set_status(&mut self, status: Status) {
        // The word that was being said belongs to a line that is over.
        let same_line = |now: &SpokenLine, then: &SpokenLine| {
            now.character == then.character && now.text.starts_with(&then.text)
        };
        let goes_on =
            matches!((&status.line, &self.status.line), (Some(now), Some(then)) if same_line(now, then));
        if !goes_on || !status.speaking {
            self.saying = None;
        }
        self.status = status;
    }
}

/// Somebody of the cast, and which place they have in it. The place gives them their colour.
pub fn member<'cast>(profile: &'cast Profile, id: &str) -> Option<(usize, &'cast Character)> {
    profile.cast.iter().enumerate().find(|(_, character)| character.id.0 == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> Status {
        let line = SpokenLine {
            who: "Mirelle".into(),
            character: None,
            kind: locutura_core::Kind::Dialogue,
            text: text.into(),
        };
        Status { line: Some(line), speaking: true, ..Status::default() }
    }

    #[test]
    fn the_word_that_is_said_stays_while_the_line_grows() {
        let mut known = Known::default();
        known.hear(News::Status { status: line("You came").into() });
        known.hear(News::Saying { from: 4, to: 8 });
        known.hear(News::Status { status: line("You came back").into() });
        assert_eq!(known.saying, Some((4, 8)));
        known.hear(News::Status { status: line("Good").into() });
        assert_eq!(known.saying, None);
    }

    #[test]
    fn a_new_game_makes_us_ask_who_is_in_it() {
        let mut known = Known::default();
        let status = Status { profile: Some("lantern-house".into()), ..Status::default() };
        let asked = known.hear(News::Status { status: Box::new(status.clone()) });
        assert_eq!(asked, [Request::Profile { id: "lantern-house".into() }]);
        let profile = Profile { id: "lantern-house".into(), ..Profile::default() };
        known.learn(&Answer::Profile { profile: Box::new(profile) });
        assert!(known.hear(News::Status { status: Box::new(status) }).is_empty());
        assert!(known.playing().is_some());
    }

    #[test]
    fn what_has_been_fetched_changes_what_there_is() {
        let mut known = Known::default();
        let news = |done, trouble: &str| News::Fetching {
            id: "voices".into(),
            done,
            total: 10,
            trouble: trouble.into(),
        };
        assert!(known.hear(news(4, "")).is_empty());
        assert_eq!(known.fetching["voices"].done, 4);
        assert!(known.hear(news(4, "The connection broke off.")).is_empty());
        assert!(!known.fetching["voices"].trouble.is_empty());
        assert_eq!(known.hear(news(10, "")), [Request::Downloads, Request::Engines]);
        assert!(known.fetching.is_empty());
    }
}
