//! Who sounds how, and fetching what they need.

use std::io::{self, IsTerminal as _, Write as _};
use std::thread;
use std::time::{Duration, Instant};

use locutura_core::{Change, CharacterId, NARRATOR, Profile, VoiceCard, VoiceChoice, Voices, Wanted};
use locutura_protocol::{Answer, Download, EngineEntry, News, Request};

use super::{Done, NONSENSE, Session, print_json, say};
use crate::arguments::Voice;
use crate::client::Trouble;
use crate::show;

impl Session {
    pub(super) fn cast(&mut self, game: Option<String>) -> Done {
        let id = self.game_or_current(game)?;
        let profile = self.profile(id)?;
        if self.json {
            return print_json(&profile);
        }
        let engine = self.engine(None)?;
        let voices = self.voices_on(&engine)?;
        say(&show::cast(&profile, &engine, &voices))
    }

    pub(super) fn voices(&mut self, engine: Option<String>) -> Done {
        let engine = self.engine(engine)?;
        self.show(Request::Voices { engine })
    }

    pub(super) fn voices_on(&mut self, engine: &str) -> Result<Vec<VoiceCard>, Trouble> {
        match self.client.ask(Request::Voices { engine: engine.to_owned() })? {
            Answer::Voices { voices } => Ok(voices),
            _ => Err(NONSENSE.into()),
        }
    }

    /// The engine that is meant: the named one, or the best one that can speak.
    pub(super) fn engine(&mut self, name: Option<String>) -> Result<String, Trouble> {
        if let Some(name) = name {
            return Ok(name);
        }
        let Answer::Settings { settings } = self.client.ask(Request::Settings)? else {
            return Err(NONSENSE.into());
        };
        let Answer::Engines { engines } = self.client.ask(Request::Engines)? else {
            return Err(NONSENSE.into());
        };
        let ready = |engine: &&EngineEntry| engine.ready;
        let chosen = engines.iter().filter(ready).find(|engine| engine.id == settings.speech.engine);
        let chosen = chosen.or_else(|| engines.iter().find(ready));
        chosen
            .map(|engine| engine.id.clone())
            .ok_or_else(|| "No engine can speak yet. `locutura engines` says what they need.".into())
    }

    pub(super) fn say(&mut self, text: String, voice: Option<&str>, engine: Option<String>) -> Done {
        let engine = self.engine(engine)?;
        let voices = self.voices_on(&engine)?;
        let known = match voice {
            Some(name) => voices.iter().find(|card| card.id == name || card.name.eq_ignore_ascii_case(name)),
            None => voices.first(),
        };
        let known = known.ok_or("There is no such voice. `locutura voices` lists them.")?;
        let voice =
            VoiceChoice { engine, voice: known.id.clone(), shift: 0.0, pace: 1.0, chosen_by_player: true };
        self.client.ask(Request::Hear { voice, text: Some(text) })?;
        self.until_it_sounds()
    }

    /// Waits until it has been said, or says why nothing is heard.
    pub(super) fn until_it_sounds(&mut self) -> Done {
        /// Loading a voice for the first time takes a moment.
        const BEGINS: Duration = Duration::from_secs(5);
        /// Whoever has spoken for so long has been heard. Without a loudspeaker it is over at once.
        const HEARD: Duration = Duration::from_millis(300);

        let asked = Instant::now();
        let mut began = None;
        loop {
            let status = self.how_things_are()?;
            if status.speaking {
                began.get_or_insert_with(Instant::now);
            } else if began.is_some_and(|began: Instant| began.elapsed() > HEARD) {
                break;
            } else if !status.trouble.is_empty() {
                return Err(status.trouble.into());
            } else if asked.elapsed() > BEGINS {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        if self.json { print_json(&Answer::Done) } else { Ok(()) }
    }

    pub(super) fn voice(&mut self, voice: &Voice) -> Done {
        let id = self.game_or_current(voice.game.clone())?;
        let mut profile = self.profile(id.clone())?;
        let who = find(&profile, &voice.name)?;
        let engine = self.engine(None)?;
        let what = &voice.what;
        let wanted = [
            (what.next, Wanted::Another),
            (what.woman, Wanted::Woman),
            (what.man, Wanted::Man),
            (what.younger, Wanted::Younger),
            (what.older, Wanted::Older),
        ];
        if let Some((_, wanted)) = wanted.into_iter().find(|(given, _)| *given) {
            let request = Request::Recast { profile: id, character: who.clone(), wanted };
            let Answer::Profile { profile: changed } = self.client.ask(request)? else {
                return Err(NONSENSE.into());
            };
            profile = *changed;
            self.hear(&profile, who.as_ref(), &engine)?;
        } else if let Some(change) = self.wanted_change(voice, &engine)? {
            if !locutura_core::change(&mut profile, key(who.as_ref()), &engine, &change) {
                return Err("They have no voice yet. It is given as soon as the game is read.".into());
            }
            self.client.ask(Request::SaveProfile { profile: Box::new(profile.clone()) })?;
            if !matches!(change, Change::Keep(_)) {
                self.hear(&profile, who.as_ref(), &engine)?;
            }
        } else if what.hear {
            return self.hear(&profile, who.as_ref(), &engine);
        }
        let choice = voices_of(&profile, who.as_ref()).on(&engine).cloned();
        if self.json {
            return print_json(&choice);
        }
        let voices = self.voices_on(&engine)?;
        say(&show::voice(choice.as_ref(), &voices))
    }

    /// What is to be different about a voice, unless it is only to be heard or replaced.
    fn wanted_change(&mut self, voice: &Voice, engine: &str) -> Result<Option<Change>, Trouble> {
        let what = &voice.what;
        Ok(if let Some(name) = &what.set {
            Some(Change::Voice { engine: engine.to_owned(), voice: self.known_voice(engine, name)? })
        } else if what.keep || what.free {
            Some(Change::Keep(what.keep))
        } else if let Some(pitch) = what.pitch {
            Some(Change::Shift(pitch))
        } else {
            what.pace.map(Change::Pace)
        })
    }

    fn known_voice(&mut self, engine: &str, name: &str) -> Result<String, Trouble> {
        let voices = self.voices_on(engine)?;
        let card = voices.iter().find(|card| card.id == name || card.name.eq_ignore_ascii_case(name));
        card.map(|card| card.id.clone())
            .ok_or_else(|| "There is no such voice. `locutura voices` lists them.".into())
    }

    fn hear(&mut self, profile: &Profile, who: Option<&CharacterId>, engine: &str) -> Done {
        let choice = voices_of(profile, who).on(engine).cloned();
        let voice = choice.ok_or("They have no voice yet. It is given as soon as the game is read.")?;
        self.client.ask(Request::Hear { voice, text: None }).map(drop)
    }

    pub(super) fn fetch(&mut self, ids: Vec<String>) -> Done {
        let Answer::Downloads { downloads } = self.client.ask(Request::Downloads)? else {
            return Err(NONSENSE.into());
        };
        let ids = if ids.is_empty() {
            downloads.iter().filter(|it| it.essential && !it.here).map(|it| it.id.clone()).collect()
        } else {
            ids
        };
        if ids.is_empty() {
            return say("Everything that is needed is here. `locutura downloads` shows what else there is.");
        }
        self.client.ask(Request::Follow)?;
        for id in ids {
            let download = downloads.iter().find(|download| download.id == id);
            let download = download.ok_or_else(|| {
                Trouble::from(format!(
                    "There is nothing called “{id}”. `locutura downloads` lists what there is."
                ))
            })?;
            self.fetch_one(download)?;
        }
        if self.json {
            return Ok(());
        }
        // What is still to be done before it is good.
        if let Some(missing) = self.what_is_missing()? {
            return say(&missing);
        }
        match self.better_voices()? {
            Some(better) => say(&better),
            None => say("Everything is here. Start your game, and then `locutura play`."),
        }
    }

    fn fetch_one(&mut self, download: &Download) -> Done {
        if !self.json {
            let Download { name, from, bytes, licence, .. } = download;
            say(&format!(
                "Fetching {name} from {from}: {}. Licence: {licence}.",
                show::size(*bytes),
                licence = licence.trim_end_matches('.')
            ))?;
        }
        self.client.ask(Request::Fetch { id: download.id.clone() })?;
        loop {
            let news = self.client.next_news()?;
            let News::Fetching { id, done, total, trouble } = &news else { continue };
            if *id != download.id {
                continue;
            }
            if self.json {
                print_json(&news)?;
            }
            if !trouble.is_empty() {
                return Err(trouble.clone().into());
            }
            let is_done = done >= total;
            if !self.json && io::stderr().is_terminal() {
                let line = format!("\r{} of {}  ", show::size(*done), show::size(*total));
                let _ = write!(io::stderr(), "{line}{}", if is_done { "\n" } else { "" });
            }
            if is_done {
                return Ok(());
            }
        }
    }
}

/// Whom a name means. Nobody stands for the narrator.
pub(super) fn find(profile: &Profile, name: &str) -> Result<Option<CharacterId>, Trouble> {
    if name.eq_ignore_ascii_case("narrator") {
        return Ok(None);
    }
    let wanted = name.to_lowercase();
    let is = |known: &str| known.to_lowercase() == wanted;
    let mut fitting = profile.cast.iter().filter(|somebody| {
        is(&somebody.id.0)
            || std::iter::once(&somebody.name)
                .chain(&somebody.aliases)
                .any(|known| is(known) || known.split_whitespace().any(is))
    });
    match (fitting.next(), fitting.next()) {
        (Some(somebody), None) => Ok(Some(somebody.id.clone())),
        (Some(_), Some(_)) => Err(format!("More than one is called “{name}”. Use the whole name.").into()),
        (None, _) => {
            Err(format!("Nobody is called “{name}” in this game. `locutura cast` lists everybody.").into())
        }
    }
}

/// The voices that somebody speaks with. The narrator borrows those of whoever tells the story.
pub(super) fn voices_of<'a>(profile: &'a Profile, who: Option<&CharacterId>) -> &'a Voices {
    let who = who.or(profile.told_by.as_ref());
    let somebody = who.and_then(|id| profile.cast.iter().find(|somebody| somebody.id == *id));
    somebody.map_or(&profile.narrator, |somebody| &somebody.voices)
}

/// How a change says whom it is about.
pub(super) fn key(who: Option<&CharacterId>) -> &str {
    who.map_or(NARRATOR, |id| id.0.as_str())
}

#[cfg(test)]
mod tests {
    use locutura_core::Character;

    use super::*;

    #[test]
    fn people_are_found_by_a_part_of_their_name() {
        let cast = ["Ada Okoro", "Ben Okoro", "Mia"].map(Character::named).to_vec();
        let profile = Profile { cast, ..Profile::default() };
        assert_eq!(find(&profile, "ada").unwrap().unwrap().0, "ada-okoro");
        assert_eq!(find(&profile, "Narrator").unwrap(), None);
        assert!(find(&profile, "Okoro").is_err() && find(&profile, "Zoe").is_err());
    }
}
