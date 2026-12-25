//! What the pretend reader remembers, and what it answers.

use std::collections::BTreeMap;

use locutura_core::{AgeGroup, Areas, Basis, Fact, Gender, OnNext, Profile, Settings, VoiceChoice};
use locutura_protocol::{
    Answer, Download, EngineEntry, News, ProfileEntry, Request, Status, VERSION, Wanted,
};

use super::game::{self, HALL, PICTURE, Scene};

/// What the pretend reader remembers.
pub struct State {
    scene: Scene,
    pub status: Status,
    pub settings: Settings,
    profiles: BTreeMap<String, Profile>,
    engines: Vec<EngineEntry>,
    pub downloads: Vec<Download>,
    has_key: bool,
}

/// The window of the game that does not exist.
const GAME_WINDOW: u64 = 11;

/// What it says to one request: an answer, and news for everybody.
pub type Reaction = (Result<Answer, String>, Vec<News>);

impl State {
    pub fn new(scene: Scene) -> Self {
        let mut state = Self {
            scene,
            status: Status { pace: 1.0, ..Status::default() },
            settings: Settings::default(),
            profiles: BTreeMap::new(),
            engines: game::engines(scene != Scene::Fresh),
            downloads: game::downloads(scene != Scene::Fresh),
            has_key: false,
        };
        if scene == Scene::Fresh {
            return state;
        }
        let other = game::other_profile();
        state.profiles.insert(other.id.clone(), other);
        state.watch(GAME_WINDOW);
        if scene == Scene::Unmarked {
            return state;
        }
        let (who, kind, text) = game::LINES[0];
        state.status.line = Some(game::line(who, kind, text));
        state.status.speaking = true;
        state.status.delay_ms = Some(640);
        state
    }

    fn watch(&mut self, id: u64) -> bool {
        let Some(target) = game::targets().into_iter().find(|target| target.id == id) else { return false };
        let new = Profile { id: target.program.clone(), title: target.title.clone(), ..Profile::default() };
        let mut profile = if id == GAME_WINDOW { game::profile() } else { new };
        if self.scene != Scene::Playing {
            profile.areas = Areas::default();
        }
        let profile = self.profiles.entry(profile.id.clone()).or_insert(profile);
        self.status.has_text_box = profile.areas.text.is_some();
        self.status.profile = Some(profile.id.clone());
        self.status.target = Some(target);
        self.status.line = None;
        self.status.speaking = false;
        true
    }

    fn set_areas(&mut self, areas: Areas) {
        self.status.has_text_box = areas.text.is_some();
        let id = self.status.profile.clone().unwrap_or_default();
        if let Some(profile) = self.profiles.get_mut(&id) {
            profile.areas = areas;
        }
    }

    pub fn news(&self) -> News {
        News::Status { status: Box::new(self.status.clone()) }
    }

    /// Something has been fetched.
    pub fn fetched(&mut self, id: &str) {
        for download in self.downloads.iter_mut().filter(|download| download.id == id) {
            download.here = true;
        }
        for engine in self.engines.iter_mut().filter(|engine| engine.needs.as_deref() == Some(id)) {
            (engine.ready, engine.needs) = (true, None);
        }
    }

    /// Does what is wanted.
    pub fn react(&mut self, request: Request) -> Reaction {
        let done = |news| (Ok(Answer::Done), news);
        match request {
            Request::Hello { .. } => {
                let program = concat!("pretend ", env!("CARGO_PKG_VERSION")).to_owned();
                (Ok(Answer::Hello { version: VERSION, program }), Vec::new())
            }
            Request::Follow
            | Request::Describe
            | Request::Repeat
            | Request::Hear { .. }
            | Request::Fetch { .. } => done(Vec::new()),
            Request::Quit => done(vec![News::Bye]),
            Request::Watch { target, .. } => {
                if self.watch(target) {
                    done(vec![self.news()])
                } else {
                    (Err("The window has been closed.".into()), Vec::new())
                }
            }
            Request::Leave => {
                self.status = Status { pace: 1.0, ..Status::default() };
                done(vec![self.news()])
            }
            Request::Pause | Request::Resume => {
                self.status.paused = request == Request::Pause;
                done(vec![self.news()])
            }
            Request::Skip => {
                self.status.speaking = false;
                done(vec![self.news()])
            }
            Request::SetPace { pace } => {
                (self.settings.speech.pace, self.status.pace) = (pace, pace);
                done(vec![self.settings_news()])
            }
            Request::SetVolume { volume } => {
                self.settings.speech.volume = volume;
                done(vec![self.settings_news()])
            }
            Request::SetOnNext { on_next } => self.set_on_next(on_next),
            Request::SaveSettings { settings } => {
                self.settings = *settings;
                done(vec![self.settings_news()])
            }
            Request::SetAreas { areas } => {
                self.set_areas(areas);
                done(vec![self.news()])
            }
            Request::SaveKey { key } => {
                self.has_key = key.is_some();
                done(Vec::new())
            }
            Request::Discard { id } => {
                for download in self.downloads.iter_mut().filter(|download| download.id == id) {
                    download.here = false;
                }
                done(Vec::new())
            }
            Request::SaveProfile { profile } => self.save(*profile),
            Request::ImportProfile { path } if path.extension().is_some_and(|end| end == "toml") => self
                .save(Profile {
                    id: "borrowed".into(),
                    title: "A Borrowed Cast".into(),
                    ..game::other_profile()
                }),
            Request::ImportProfile { path } => {
                (Err(format!("{} is not a profile of Locutura.", path.display())), Vec::new())
            }
            Request::ExportProfile { .. } => done(Vec::new()),
            Request::DeleteProfile { id } => {
                self.profiles.remove(&id);
                done(Vec::new())
            }
            Request::Recast { profile, character, wanted } => {
                self.recast(&profile, character.map(|id| id.0), wanted)
            }
            Request::Research { key, .. } => {
                if key == "example:3" {
                    return (Err("example.org did not answer. Try again in a minute.".into()), Vec::new());
                }
                self.save(game::profile())
            }
            Request::ResearchAnswer { .. } => self.save(game::profile()),
            question => (self.look_up(question), Vec::new()),
        }
    }

    fn look_up(&self, question: Request) -> Result<Answer, String> {
        Ok(match question {
            Request::Status => Answer::Status { status: Box::new(self.status.clone()) },
            Request::Settings => Answer::Settings { settings: Box::new(self.settings.clone()) },
            Request::Targets => Answer::Targets { targets: game::targets() },
            Request::Profiles => Answer::Profiles { profiles: self.profiles.values().map(entry).collect() },
            Request::Profile { id } => {
                let profile = self.profiles.get(&id).ok_or("There is no such game.")?;
                Answer::Profile { profile: Box::new(profile.clone()) }
            }
            Request::SearchGames { .. } if self.settings.offline => {
                return Err("Locutura is offline. Allow the internet in the settings first.".into());
            }
            Request::SearchGames { title } => Answer::Games { games: game::games(&title) },
            Request::ResearchQuestion { title } => Answer::Question {
                text: format!(
                    "Who are the speaking characters of the visual novel “{title}”? For each of them give the name, \
                     the gender, the age, and three words on how they speak. Say where you know it from."
                ),
            },
            Request::Picture { .. } => Answer::Picture { png: base64(PICTURE) },
            Request::Place => return Err("This system does not say where windows are.".into()),
            Request::FindAreas => Answer::Areas { areas: game::areas(), confidence: 0.86 },
            Request::TryAreas { areas } => read(areas),
            Request::Engines => Answer::Engines { engines: self.engines.clone() },
            Request::Voices { engine } => Answer::Voices { voices: game::voices(&engine) },
            Request::Downloads => Answer::Downloads { downloads: self.downloads.clone() },
            Request::Devices => Answer::Devices { devices: vec!["Headphones".into(), "Television".into()] },
            Request::Hosts => Answer::Hosts { hosts: game::hosts() },
            Request::HasKey => Answer::Key { kept: self.has_key },
            other => return Err(format!("The pretend reader does not know what to do with {other:?}.")),
        })
    }

    fn settings_news(&self) -> News {
        News::Settings { settings: Box::new(self.settings.clone()) }
    }

    fn set_on_next(&mut self, rule: OnNext) -> Reaction {
        self.settings.reading.on_next = rule;
        (Ok(Answer::Done), vec![self.settings_news()])
    }

    fn save(&mut self, mut profile: Profile) -> Reaction {
        for somebody in profile.cast.iter_mut().filter(|somebody| somebody.voices.is_empty()) {
            somebody.voices.give(suitable(somebody.gender.value, somebody.age.value, None));
        }
        let id = profile.id.clone();
        self.profiles.insert(id.clone(), profile.clone());
        (Ok(Answer::Profile { profile: Box::new(profile) }), vec![News::Profile { id }])
    }

    fn recast(&mut self, id: &str, character: Option<String>, wanted: Wanted) -> Reaction {
        let Some(mut profile) = self.profiles.get(id).cloned() else {
            return (Err("There is no such game.".into()), Vec::new());
        };
        let Some(who) = character else {
            let before = profile.narrator.on(HALL).map(|voice| voice.voice.clone());
            profile.narrator.give(suitable(Gender::Unknown, AgeGroup::Middle, before.as_deref()));
            return self.save(profile);
        };
        if let Some(somebody) = profile.cast.iter_mut().find(|somebody| somebody.id.0 == who) {
            let mine = |value| Fact { value, basis: Basis::Player, why: "You have said so.".into() };
            match wanted {
                Wanted::Woman => somebody.gender = mine(Gender::Female),
                Wanted::Man => somebody.gender = mine(Gender::Male),
                Wanted::Younger | Wanted::Older => {
                    let value = step(somebody.age.value, wanted == Wanted::Older);
                    somebody.age = Fact { value, basis: Basis::Player, why: "You have said so.".into() };
                }
                Wanted::Another => {}
            }
            let before = somebody.voices.on(HALL).map(|voice| voice.voice.clone());
            somebody.voices.give(suitable(somebody.gender.value, somebody.age.value, before.as_deref()));
        }
        self.save(profile)
    }
}

const AGES: [AgeGroup; 5] =
    [AgeGroup::Child, AgeGroup::Teen, AgeGroup::Young, AgeGroup::Middle, AgeGroup::Old];

fn step(age: AgeGroup, older: bool) -> AgeGroup {
    let at = AGES.iter().position(|one| *one == age).unwrap_or(2);
    AGES[if older { (at + 1).min(4) } else { at.saturating_sub(1) }]
}

/// A voice that is near enough, and not the one before.
fn suitable(gender: Gender, age: AgeGroup, before: Option<&str>) -> VoiceChoice {
    let place = |age| AGES.iter().position(|one| *one == age).unwrap_or(2);
    let voices = game::voices(HALL);
    let fits = voices.iter().filter(|card| gender == Gender::Unknown || card.gender == gender);
    let other = fits.filter(|card| before != Some(card.id.as_str()));
    let best = other.min_by_key(|card| place(card.age).abs_diff(place(age)));
    game::voice(best.map_or("isla", |card| &card.id), false)
}

fn entry(profile: &Profile) -> ProfileEntry {
    ProfileEntry { id: profile.id.clone(), title: profile.title.clone(), cast: profile.cast.len() }
}

/// What is written in the painting where these areas are.
fn read(areas: Areas) -> Answer {
    let within = |area: Option<locutura_core::Area>, real: Option<locutura_core::Area>| {
        let (Some(area), Some(real)) = (area, real) else { return false };
        let middle = (real.left() + real.width() * 0.4, real.top() + real.height() * 0.4);
        area.left() < middle.0
            && area.left() + area.width() > middle.0
            && area.top() < middle.1
            && area.top() + area.height() > middle.1
    };
    let real = game::areas();
    let text = if within(areas.text, real.text) { game::LINES[0].2.to_owned() } else { String::new() };
    let name = within(areas.name, real.name).then(|| "Mirelle Ashdown".to_owned());
    Answer::Read { text, name }
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let bits =
            group.iter().fold(0_u32, |bits, byte| bits << 8 | u32::from(*byte)) << (8 * (3 - group.len()));
        for place in 0..4 {
            let letter = LETTERS[(bits >> (18 - 6 * place) & 63) as usize];
            text.push(if place <= group.len() { letter.into() } else { '=' });
        }
    }
    text
}

#[cfg(test)]
mod tests {
    #[test]
    fn pictures_are_packed_as_the_protocol_wants_them() {
        let packed =
            [&b"any carnal pleas"[..], b"any carnal pleasu", b"any carnal pleasur"].map(super::base64);
        assert_eq!(
            packed,
            ["YW55IGNhcm5hbCBwbGVhcw==", "YW55IGNhcm5hbCBwbGVhc3U=", "YW55IGNhcm5hbCBwbGVhc3Vy"]
        );
    }
}
