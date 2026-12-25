//! The question for language models, and reading whatever they answer.
//!
//! It is the same for the player's own assistant and for a chat on some website, so the answer may come
//! with greetings, explanations and code fences around it, and with fields that nobody asked for.

use locutura_core::{AgeGroup, Basis, Character, CharacterId, Fact, Gender, VoiceActing, Voices};
use serde_json::Value;

use super::{Findings, ResearchError};
use crate::{
    store::{LONGEST_NAME, MOST_CHARACTERS, MOST_MANNERS},
    text::tidy,
    voices::{says_something, weight},
};

/// Bytes. The longest cast in the most talkative words is a tenth of that.
const LONGEST_ANSWER: usize = 1024 * 1024;
/// Places in the text where an object might begin.
const MOST_ATTEMPTS: usize = 500;
/// Below this the model is guessing.
const LEAST_CONFIDENCE: f64 = 0.3;
const LONGEST_MANNER: usize = 40;
const LONGEST_SETTING: usize = 300;

/// The question to paste into any chat with a language model.
pub fn question(title: &str) -> String {
    let title = tidy(title, LONGEST_NAME).replace('"', "'");
    format!(
        r#"I am giving voices to the characters of the video game "{title}" and need to know who speaks in it.

Answer with one JSON object and nothing else, in this form:

{{
  "known": true,
  "setting": "one sentence: genre, time and place",
  "voiced": "none, partial or full: how much of the game is spoken by actors",
  "characters": [
    {{
      "name": "as the game writes it above the text",
      "aliases": ["other names the game shows for the same person"],
      "gender": "female, male or unknown",
      "age_group": "child, teen, young, middle or old: how old they sound",
      "manner": ["up to five words about their way of speaking and temper, such as soft-spoken, gruff, cheerful"],
      "role": "protagonist, main, side or minor",
      "confidence": 0.9
    }}
  ]
}}

Rules:
- No spoilers. Describe everybody as they first appear. Leave out whoever is a secret, and names that are revealed later.
- Only people who speak, the most important first, at most 60.
- "confidence" goes from 0 to 1 and says how sure you are about that person. Do not invent anybody.
- If you do not know this game, answer {{"known": false}}."#
    )
}

/// Reads an answer to [`question`]. `who` has given it, such as "llama3" or "A chat".
pub fn read_answer(title: &str, text: &str, who: &str) -> Result<Findings, ResearchError> {
    let nothing = |hint: &str| Err(ResearchError::NoAnswer(hint.to_owned()));
    if text.len() > LONGEST_ANSWER {
        return nothing("It is far too long. Paste only the answer itself.");
    }
    let Some(answer) = find_object(text) else {
        return nothing("Paste the whole answer, from the first { to the last }.");
    };
    if answer.get("known") == Some(&Value::Bool(false)) {
        return nothing("The model does not know this game.");
    }
    let who = tidy(who, 60);
    let people = answer.get("characters").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let cast: Vec<Character> =
        people.iter().take(MOST_CHARACTERS).filter_map(|person| character(person, &who)).collect();
    if cast.is_empty() {
        return nothing("The model names nobody of whom it is sure.");
    }
    let inferred = |why: &str| format!("{who} says so, which may be wrong{why}.");
    let setting = answer.get("setting").and_then(Value::as_str).map(|text| tidy(text, LONGEST_SETTING));
    let voiced = answer.get("voiced").and_then(Value::as_str).and_then(|word| match word.trim() {
        "none" => Some(VoiceActing::None),
        "partial" => Some(VoiceActing::Partial),
        "full" => Some(VoiceActing::Full),
        _ => None,
    });
    Ok(Findings {
        title: tidy(title, LONGEST_NAME),
        setting: setting.filter(|text| !text.is_empty()).map(|value| Fact {
            value,
            basis: Basis::Inferred,
            why: inferred(""),
        }),
        voiced: voiced.map(|value| Fact { value, basis: Basis::Inferred, why: inferred("") }),
        cast,
        ..Findings::default()
    })
}

/// The object with the characters in it, wherever in the text it stands.
fn find_object(text: &str) -> Option<Value> {
    let repaired = without_trailing_commas(text);
    let mut fallback = None;
    for (start, _) in repaired.match_indices(['{', '[']).take(MOST_ATTEMPTS) {
        let mut values = serde_json::Deserializer::from_str(&repaired[start..]).into_iter::<Value>();
        match values.next() {
            Some(Ok(value)) if value.get("characters").is_some_and(Value::is_array) => return Some(value),
            Some(Ok(value)) if value.get("known") == Some(&Value::Bool(false)) => fallback = Some(value),
            // Some models leave the outer object away.
            Some(Ok(Value::Array(people))) if people.iter().any(|one| one.get("name").is_some()) => {
                return Some(serde_json::json!({ "characters": people }));
            }
            _ => {}
        }
    }
    fallback
}

/// The commonest mistake of models that write JSON: a comma after the last entry.
fn without_trailing_commas(text: &str) -> String {
    let mut repaired = String::with_capacity(text.len());
    let (mut in_string, mut escaped) = (false, false);
    for (place, letter) in text.char_indices() {
        if letter == ',' && !in_string && text[place + 1..].trim_start().starts_with(['}', ']']) {
            continue;
        }
        if letter == '"' && !escaped {
            in_string = !in_string;
        }
        escaped = letter == '\\' && !escaped;
        repaired.push(letter);
    }
    repaired
}

fn character(person: &Value, who: &str) -> Option<Character> {
    let name = tidy(person.get("name")?.as_str()?, LONGEST_NAME);
    let confidence = confidence(person.get("confidence"));
    if name.is_empty() || confidence.is_some_and(|sure| sure < LEAST_CONFIDENCE) {
        return None;
    }
    let sure = confidence.map(|sure| format!(" ({:.0} % sure)", sure * 100.0)).unwrap_or_default();
    let why = format!("{who} says so{sure}.");
    let word = |field: &str| person.get(field).and_then(Value::as_str).unwrap_or_default().to_lowercase();
    let gender = match word("gender").trim() {
        "female" | "f" | "woman" | "girl" => Some(Gender::Female),
        "male" | "m" | "man" | "boy" => Some(Gender::Male),
        _ => None,
    };
    let aliases = words(person.get("aliases")).into_iter().map(|alias| tidy(&alias, LONGEST_NAME));
    let aliases = aliases.filter(|alias| !alias.is_empty() && *alias != name).take(10).collect();
    // Only words that say something about a voice. That keeps opinions and secrets out.
    let manner =
        words(person.get("manner")).into_iter().map(|word| tidy(&word, LONGEST_MANNER).to_lowercase());
    let manner = manner.filter(|word| says_something(word)).take(MOST_MANNERS);
    Some(Character {
        id: CharacterId(String::new()),
        name,
        aliases,
        gender: fact(gender, &why),
        age: fact(age(person.get("age_group").or_else(|| person.get("age"))), &why),
        manner: manner.map(|value| Fact { value, basis: Basis::Inferred, why: why.clone() }).collect(),
        weight: match word("role").trim() {
            "protagonist" => weight::PROTAGONIST,
            "main" => weight::MAIN,
            "side" => weight::SIDE,
            _ => weight::MINOR,
        },
        voices: Voices::default(),
    })
}

fn fact<T: Default>(value: Option<T>, why: &str) -> Fact<T> {
    value.map_or_else(Fact::default, |value| Fact { value, basis: Basis::Inferred, why: why.to_owned() })
}

fn age(value: Option<&Value>) -> Option<AgeGroup> {
    match value? {
        Value::Number(years) => Some(super::age_group(years.as_u64()?.min(200) as u32)),
        Value::String(word) => match word.trim().to_lowercase().as_str() {
            "child" | "kid" => Some(AgeGroup::Child),
            "teen" | "teenager" | "adolescent" => Some(AgeGroup::Teen),
            "young" | "young adult" | "adult" => Some(AgeGroup::Young),
            "middle" | "middle-aged" | "middle aged" => Some(AgeGroup::Middle),
            "old" | "elderly" | "senior" => Some(AgeGroup::Old),
            years => years.parse().ok().map(super::age_group),
        },
        _ => None,
    }
}

/// From 0 to 1, although some models prefer percent.
fn confidence(value: Option<&Value>) -> Option<f64> {
    let number = value?.as_f64().or_else(|| value?.as_str()?.trim().trim_end_matches('%').parse().ok())?;
    Some(if number > 1.0 { number / 100.0 } else { number }.clamp(0.0, 1.0))
}

/// A list, or the same in one string with commas.
fn words(value: Option<&Value>) -> Vec<String> {
    let split = |text: &str| text.split([',', ';']).map(|word| word.trim().to_owned()).collect::<Vec<_>>();
    match value {
        Some(Value::Array(list)) => list.iter().filter_map(Value::as_str).flat_map(split).collect(),
        Some(Value::String(text)) => split(text),
        _ => Vec::new(),
    }
}
