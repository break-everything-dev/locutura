//! What is known about people, and how words are said.

use locutura_core::{AgeGroup, Change, Gender, NARRATOR, Profile, change, pronounce};
use locutura_protocol::Request;

use super::voices::{find, key, voices_of};
use super::{Done, Session, print_json, say};
use crate::arguments::{About, Age, Person, Sounds, Words};
use crate::client::Trouble;
use crate::show;

impl Session {
    pub(super) fn person(&mut self, person: &Person) -> Done {
        let id = self.game_or_current(person.game.clone())?;
        let mut profile = self.profile(id)?;
        let who = find(&profile, &person.name)?;
        if let Some(wanted) = wanted(&person.what, &profile, key(who.as_ref()))? {
            if who.is_none() && !matches!(wanted, Change::ToldBy(_)) {
                return Err(
                    "The narrator is nobody in particular. `locutura voice narrator` changes the voice, and \
                            `locutura person NAME --tells-the-story` says whose story it is."
                        .into(),
                );
            }
            // Only voices depend on the engine, and none of these changes is about a voice.
            if !change(&mut profile, key(who.as_ref()), "", &wanted) {
                return say("Nothing has changed.");
            }
            self.save(&profile)?;
            if wanted == Change::Remove {
                return if self.json { print_json(&profile) } else { say("They are no longer in the cast.") };
            }
        }
        let somebody = profile.cast.iter().find(|somebody| Some(&somebody.id) == who.as_ref());
        match somebody {
            _ if self.json => print_json(&somebody),
            Some(somebody) => say(&show::person(somebody, profile.told_by.as_ref() == who.as_ref())),
            None => say(&show::narrator(&profile)),
        }
    }

    pub(super) fn words(&mut self, words: Words) -> Done {
        let Words { word, sounds, hear, forget, game } = words;
        let id = self.game_or_current(game)?;
        let mut profile = self.profile(id)?;
        let known = |profile: &Profile, word: &str| {
            profile.words.iter().find(|known| known.word == word.trim()).map(|known| known.sounds.clone())
        };
        let Some(word) = word else {
            return if self.json { print_json(&profile.words) } else { say(&show::words(&profile.words)) };
        };
        if hear {
            let sounds = sounds.or_else(|| known(&profile, &word)).unwrap_or(word);
            let engine = self.engine(None)?;
            let voice = voices_of(&profile, None).on(&engine).cloned();
            let voice =
                voice.ok_or("The narrator has no voice yet. It is given as soon as the game is read.")?;
            self.client.ask(Request::Hear { voice, text: Some(sounds) })?;
            return self.until_it_sounds();
        }
        if forget || sounds.is_some() {
            if !pronounce(&mut profile, &word, sounds.as_deref().unwrap_or_default()) {
                return say("Nothing has changed.");
            }
            return self.save(&profile);
        }
        match known(&profile, &word) {
            sounds if self.json => print_json(&sounds),
            Some(sounds) => say(&sounds),
            None => say("Nothing has been said about this word, so it is read as it stands."),
        }
    }

    fn save(&mut self, profile: &Profile) -> Done {
        self.client.ask(Request::SaveProfile { profile: Box::new(profile.clone()) }).map(drop)
    }
}

/// What is to be different about them, if anything is.
fn wanted(what: &About, profile: &Profile, who: &str) -> Result<Option<Change>, Trouble> {
    let About { gender, age, also, manner, not_manner, tells_the_story, remove } = what;
    Ok(if let Some(gender) = gender {
        Some(Change::Gender(match gender {
            Sounds::Female => Gender::Female,
            Sounds::Male => Gender::Male,
            Sounds::Unknown => Gender::Unknown,
        }))
    } else if let Some(age) = age {
        Some(Change::Age(match age {
            Age::Child => AgeGroup::Child,
            Age::Teen => AgeGroup::Teen,
            Age::Young => AgeGroup::Young,
            Age::Middle => AgeGroup::Middle,
            Age::Old => AgeGroup::Old,
        }))
    } else if let Some(names) = also {
        Some(Change::Aliases(names.clone()))
    } else if let Some(words) = manner {
        Some(Change::AddManner(words.clone()))
    } else if let Some(words) = not_manner {
        let somebody = profile.cast.iter().find(|somebody| somebody.id.0 == who);
        let place = somebody.and_then(|somebody| {
            somebody.manner.iter().position(|manner| manner.value.eq_ignore_ascii_case(words.trim()))
        });
        Some(Change::RemoveManner(place.ok_or_else(|| {
            format!("Nobody has said “{words}” about them. `locutura person NAME` shows what is known.")
        })?))
    } else if *tells_the_story {
        // Of the narrator it means that nobody of the cast does.
        Some(Change::ToldBy(if who == NARRATOR { String::new() } else { who.to_owned() }))
    } else {
        remove.then_some(Change::Remove)
    })
}

#[cfg(test)]
mod tests {
    use locutura_core::Character;

    use super::*;

    const NOTHING: About = About {
        gender: None,
        age: None,
        also: None,
        manner: None,
        not_manner: None,
        tells_the_story: false,
        remove: false,
    };

    #[test]
    fn a_word_about_somebody_is_taken_back_by_saying_it_again() {
        let mut profile = Profile { cast: vec![Character::named("Mia")], ..Profile::default() };
        let shy = About { manner: Some("shy".into()), ..NOTHING };
        let shy = wanted(&shy, &profile, "mia").unwrap().unwrap();
        assert!(change(&mut profile, "mia", "", &shy) && !change(&mut profile, "mia", "", &shy));
        let not = About { not_manner: Some(" Shy".into()), ..NOTHING };
        let not_shy = wanted(&not, &profile, "mia").unwrap().unwrap();
        assert!(change(&mut profile, "mia", "", &not_shy) && profile.cast[0].manner.is_empty());
        assert!(wanted(&not, &profile, "mia").is_err());
    }

    #[test]
    fn who_only_asks_changes_nothing() {
        assert_eq!(wanted(&NOTHING, &Profile::default(), "mia").unwrap(), None);
    }
}
