//! Steam's store, which knows most games but nobody in them. The interface is the one that the store's own
//! pages use. It is not documented, so everything in its answers may be missing.

use std::collections::HashMap;

use locutura_core::{Basis, Fact, Source as Credit, VoiceActing};
use serde::Deserialize;

use super::{Findings, FoundGame, Host, Http, Request, ResearchError, Source, hosts, http::ask};
use crate::{
    store::LONGEST_NAME,
    text::{list, tidy},
};

const HOST: Host = hosts::STEAM;
const LANGUAGE: &str = "English";
const MOST_RESULTS: usize = 10;
/// The store sells these as if they were games.
const NO_GAMES: [&str; 3] = ["soundtrack", "artbook", "art book"];
/// More languages than this are counted, not listed.
const MOST_LANGUAGES: usize = 4;

/// Knows whether a game has voices, according to its publisher.
pub struct Steam<'a> {
    http: &'a dyn Http,
}

#[derive(Deserialize)]
struct Results {
    #[serde(default)]
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    r#type: String,
    name: String,
    id: u64,
}

#[derive(Deserialize)]
struct Details {
    success: bool,
    data: Option<App>,
}

#[derive(Deserialize)]
struct App {
    name: String,
    /// Names with an asterisk behind those that are spoken, in HTML.
    #[serde(default)]
    supported_languages: String,
}

impl<'a> Steam<'a> {
    pub const fn new(http: &'a dyn Http) -> Self {
        Self { http }
    }
}

impl Source for Steam<'_> {
    fn id(&self) -> &'static str {
        "steam"
    }

    fn search(&self, title: &str) -> Result<Vec<FoundGame>, ResearchError> {
        // The country decides what is for sale. It is always the same one: ours is nobody's business.
        let query = [("term", title), ("l", "english"), ("cc", "US")];
        let results: Results = ask(self.http, &Request::get(&HOST, "/api/storesearch/", &query))?;
        let is_game = |item: &Item| {
            let name = item.name.to_lowercase();
            item.r#type == "app" && !NO_GAMES.iter().any(|word| name.contains(word))
        };
        let games = results.items.into_iter().filter(is_game).take(MOST_RESULTS);
        Ok(games
            .map(|game| FoundGame {
                key: format!("{}:{}", self.id(), game.id),
                title: tidy(&game.name, LONGEST_NAME),
                year: None,
                source: HOST.name.to_owned(),
            })
            .collect())
    }

    fn look_up(&self, number: &str) -> Result<Findings, ResearchError> {
        if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(ResearchError::BadKey(format!("{}:{number}", self.id())));
        }
        let query = [("appids", number), ("l", "english"), ("filters", "basic")];
        let mut answer: HashMap<String, Details> =
            ask(self.http, &Request::get(&HOST, "/api/appdetails", &query))?;
        let app = answer
            .remove(number)
            .filter(|details| details.success)
            .and_then(|details| details.data)
            .ok_or_else(|| ResearchError::UnknownGame(HOST.name.to_owned()))?;
        Ok(Findings {
            title: tidy(&app.name, LONGEST_NAME),
            voiced: voiced(&app.supported_languages),
            sources: vec![Credit {
                name: HOST.name.to_owned(),
                address: format!("https://{}/app/{number}", HOST.host),
                licence: String::new(),
            }],
            ..Findings::default()
        })
    }
}

/// Reads "English, Japanese*, German*languages with full audio support". The publisher fills this in, and
/// some mean music and noises by "audio", which is why the reason names the witness.
fn voiced(languages: &str) -> Option<Fact<VoiceActing>> {
    let languages = languages.split("<br").next().unwrap_or_default();
    let languages = languages.replace("<strong>*</strong>", "*");
    let entries = || languages.split(',').map(str::trim).filter(|entry| !entry.is_empty());
    let is_name = |name: &str| name.chars().all(|letter| letter.is_alphanumeric() || " -()".contains(letter));
    let spoken: Vec<&str> = entries().filter_map(|entry| entry.strip_suffix('*')).collect();
    if entries().next().is_none() || !entries().all(|entry| is_name(entry.trim_end_matches('*'))) {
        return None;
    }
    let (value, why) = if spoken.is_empty() {
        (VoiceActing::None, "Its publisher names no language with full audio on Steam.".to_owned())
    } else if spoken.contains(&LANGUAGE) {
        (VoiceActing::Full, "According to its publisher on Steam, it has full audio in English.".to_owned())
    } else {
        let others =
            if spoken.len() > MOST_LANGUAGES { format!("{} languages", spoken.len()) } else { list(&spoken) };
        let why =
            format!("According to its publisher on Steam, it has full audio in {others}, not in English.");
        (VoiceActing::Full, why)
    };
    Some(Fact { value, basis: Basis::Documented, why })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(languages: &str) -> Option<(VoiceActing, String)> {
        voiced(languages).map(|fact| (fact.value, fact.why))
    }

    const FOOTNOTE: &str = "<br><strong>*</strong>languages with full audio support";

    #[test]
    fn an_asterisk_means_that_a_language_is_spoken() {
        let (value, why) = said(&format!("English<strong>*</strong>, German{FOOTNOTE}")).unwrap();
        assert_eq!((value, why.ends_with("audio in English.")), (VoiceActing::Full, true));
        assert_eq!(said("English, German").unwrap().0, VoiceActing::None);
    }

    #[test]
    fn voices_in_another_language_are_named() {
        let (value, why) = said(&format!("English, Japanese<strong>*</strong>{FOOTNOTE}")).unwrap();
        assert_eq!(value, VoiceActing::Full);
        assert!(why.ends_with("in Japanese, not in English."), "{why}");
    }

    #[test]
    fn what_cannot_be_read_says_nothing() {
        assert_eq!(said(""), None);
        assert_eq!(said("<script>alert(1)</script>"), None);
    }
}
