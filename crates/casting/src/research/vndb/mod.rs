//! The Visual Novel Database, <https://vndb.org>, through its interface for programs, which is described
//! at <https://api.vndb.org/kana>. It is free for uses that are not commercial, and allows 200 questions in
//! five minutes. A game costs three, and one more for every further hundred characters.

mod answers;
mod people;
mod setting;
mod traits;
mod voiced;

use answers::{Page, Person, Release, Vn};
use locutura_core::Source as Credit;
pub use people::age_group;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::{Findings, FoundGame, Host, Http, Request, ResearchError, Source, hosts, http::ask};
use crate::store::MOST_CHARACTERS;

const HOST: Host = hosts::VNDB;
const ON_ONE_PAGE: usize = 100;
const MOST_RESULTS: usize = 10;
/// The licence of the database, <https://vndb.org/d17>.
const LICENCE: &str = "Open Database License 1.0, contents under the Database Contents License 1.0";

/// Knows visual novels, and little about other games.
pub struct Vndb<'a> {
    http: &'a dyn Http,
}

impl<'a> Vndb<'a> {
    pub const fn new(http: &'a dyn Http) -> Self {
        Self { http }
    }

    fn ask<T: DeserializeOwned>(&self, about: &str, question: &Value) -> Result<Page<T>, ResearchError> {
        ask(self.http, &Request::post(&HOST, &format!("/kana/{about}"), question))
    }

    fn people(&self, number: &str) -> Result<Vec<Person>, ResearchError> {
        let mut people = Vec::new();
        for page in 1..=MOST_CHARACTERS / ON_ONE_PAGE {
            let answer: Page<Person> = self.ask(
                "character",
                &json!({
                    "filters": ["vn", "=", ["id", "=", number]],
                    // No description, no picture and no measurements: nothing that is not asked for can
                    // end up in a profile.
                    "fields": "name, original, aliases, age, sex, gender, vns{id, role, spoiler}, \
                               traits{name, group_name, spoiler, lie, sexual}",
                    "results": ON_ONE_PAGE,
                    "page": page,
                }),
            )?;
            people.extend(answer.results);
            if !answer.more {
                break;
            }
        }
        Ok(people)
    }
}

impl Source for Vndb<'_> {
    fn id(&self) -> &'static str {
        "vndb"
    }

    fn search(&self, title: &str) -> Result<Vec<FoundGame>, ResearchError> {
        let mut answer: Page<Vn> = self.ask(
            "vn",
            &json!({
                "filters": ["search", "=", title],
                "fields": "title, released, votecount, titles{lang, title, latin, official}",
                "sort": "searchrank",
                "results": 25,
            }),
        )?;
        // Half a title is usually meant to be the game that everybody knows, not its namesakes.
        answer.results.sort_by_key(|vn| std::cmp::Reverse(vn.votecount));
        let found = |vn: Vn| FoundGame {
            key: format!("{}:{}", self.id(), vn.id),
            title: vn.best_title(),
            year: answers::year(vn.released.as_deref()),
            source: HOST.name.to_owned(),
        };
        Ok(answer.results.into_iter().take(MOST_RESULTS).map(found).collect())
    }

    fn look_up(&self, number: &str) -> Result<Findings, ResearchError> {
        let is_number = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
        if !number.strip_prefix('v').is_some_and(is_number) {
            return Err(ResearchError::BadKey(format!("{}:{number}", self.id())));
        }
        let game: Page<Vn> = self.ask(
            "vn",
            &json!({
                "filters": ["id", "=", number],
                "fields": "title, released, olang, length_minutes, titles{lang, title, latin, official}, \
                           tags{name, category, rating, spoiler, lie}",
            }),
        )?;
        let vn =
            game.results.into_iter().next().ok_or_else(|| ResearchError::UnknownGame(HOST.name.into()))?;
        let releases: Page<Release> = self.ask(
            "release",
            &json!({
                "filters": ["vn", "=", ["id", "=", number]],
                "fields": "released, voiced, official, patch, platforms, languages.lang, vns{id, rtype}",
                "sort": "released",
                "reverse": true,
                "results": ON_ONE_PAGE,
            }),
        )?;
        let people = self.people(number)?;
        Ok(Findings {
            title: vn.best_title(),
            setting: setting::of(&vn),
            voiced: voiced::judge(&releases.results, number, vn.olang.as_deref()),
            cast: people.iter().filter_map(|person| people::character(person, number)).collect(),
            sources: vec![Credit {
                name: "The Visual Novel Database (VNDB)".to_owned(),
                address: format!("https://vndb.org/{number}"),
                licence: LICENCE.to_owned(),
            }],
            remarks: Vec::new(),
        })
    }
}
