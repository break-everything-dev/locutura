//! An internet that answers from recordings, and an engine with sixty voices. The games, people and voices in
//! here are invented; the form of the answers is that of the real services.
#![allow(dead_code)] // Every test program uses a part of it.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

use locutura_casting::{Http, Request, Response};
use locutura_core::{Accent, AgeGroup, Gender, VoiceCard};

pub fn answer(body: &str) -> Response {
    Response { status: 200, retry_after: None, body: body.as_bytes().to_vec() }
}

pub fn status(status: u16) -> Response {
    Response { status, ..Response::default() }
}

/// Answers questions whose address or body contain certain words, each answer once.
#[derive(Default)]
pub struct Recorded {
    answers: Mutex<VecDeque<(&'static str, Response)>>,
    pub asked: Mutex<Vec<Request>>,
    pub waited: Mutex<Vec<Duration>>,
}

impl Recorded {
    pub fn new(answers: Vec<(&'static str, Response)>) -> Arc<Self> {
        Arc::new(Self { answers: Mutex::new(answers.into()), ..Self::default() })
    }

    pub fn addresses(&self) -> Vec<String> {
        self.asked.lock().unwrap().iter().map(|request| request.address().to_owned()).collect()
    }
}

impl Http for Recorded {
    fn send(&self, request: &Request) -> Result<Response, String> {
        self.asked.lock().unwrap().push(request.clone());
        let question = format!("{} {}", request.address(), request.body().unwrap_or_default());
        let mut answers = self.answers.lock().unwrap();
        let place =
            answers.iter().position(|(words, _)| words.split(' ').all(|word| question.contains(word)));
        place
            .and_then(|place| answers.remove(place))
            .map(|(_, answer)| answer)
            .ok_or("the cable is out".into())
    }

    fn wait(&self, how_long: Duration) {
        self.waited.lock().unwrap().push(how_long);
    }
}

/// Sixty voices: 32 women, 26 men and two children, from excellent to poor.
pub fn sixty_voices() -> Vec<VoiceCard> {
    let ages = [AgeGroup::Young, AgeGroup::Middle, AgeGroup::Teen, AgeGroup::Young, AgeGroup::Old];
    let accents = ["en-US", "en-GB", "en-US", "en-US", "en-IE", "en-US", "en-GB-SCT"];
    // Steps that have no common divisor with the number of values, so that no two properties move together.
    let step = |number: usize, by: usize, of: usize| (number * by % of) as f32 / (of - 1) as f32;
    let card = |number: usize, gender: Gender, age: AgeGroup, lowest: f32, highest: f32| VoiceCard {
        id: format!("{}{number:02}", if gender == Gender::Male { "m" } else { "f" }),
        name: format!("Voice {number}"),
        gender,
        age,
        accent: Accent(accents[number % accents.len()].to_owned()),
        pitch_hz: lowest + (highest - lowest) * step(number, 7, 23),
        liveliness: 2.0 + 4.0 * step(number, 5, 19),
        brightness: step(number, 9, 29),
        pace: 0.88 + 0.24 * step(number, 4, 17),
        quality: 0.35 + 0.6 * step(number, 11, 31),
        alike: Vec::new(),
    };
    let women = (0..32).map(|number| card(number, Gender::Female, ages[number % 5], 165.0, 245.0));
    let men = (0..26).map(|number| card(number, Gender::Male, ages[number % 5], 88.0, 150.0));
    let children = (40..42).map(|number| card(number, Gender::Female, AgeGroup::Child, 260.0, 300.0));
    women.chain(men).chain(children).collect()
}
