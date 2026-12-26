//! Answers as people read them.

use std::fmt::Write as _;

use locutura_core::{AgeGroup, Area, Areas, Gender, Profile, VoiceCard, VoiceChoice};
use locutura_protocol::{Answer, Status};
use serde_json::Value;

/// An answer in a few lines. Empty if there is nothing to say.
pub fn text(answer: &Answer) -> String {
    match answer {
        Answer::Done | Answer::Hello { .. } | Answer::Picture { .. } => String::new(),
        Answer::Status { status } => how_things_are(status),
        Answer::Targets { targets } if targets.is_empty() => {
            "There is no window that could be read.".to_owned()
        }
        Answer::Targets { targets } => {
            table(targets.iter().map(|target| [target.title.clone(), target.program.clone()]))
        }
        Answer::Settings { settings } => {
            serde_json::to_value(settings).map_or_else(|_| String::new(), |it| self::settings(&it))
        }
        Answer::Place { left, top, width, height } => format!("{width}x{height} at {left}, {top}"),
        Answer::Read { text, name } => match (text.as_str(), name) {
            ("", _) => "Nothing can be read there.".to_owned(),
            (text, Some(name)) => format!("{name}: {text}"),
            (text, None) => text.to_owned(),
        },
        Answer::Areas { areas, confidence } => {
            let place = |area: Option<Area>| area.map_or_else(|| "none".to_owned(), numbers);
            let sure = match confidence {
                1.0.. => "",
                0.75.. => "\nThat is the text box, as far as one can tell.",
                0.5.. => "\nThat could be the text box.",
                _ => "\nThat is not certain. It may be a title or a menu.",
            };
            format!("text {}\nname {}{sure}", place(areas.text), place(areas.name))
        }
        Answer::Profiles { profiles } if profiles.is_empty() => "There are no profiles yet.".to_owned(),
        Answer::Profiles { profiles } => table(
            profiles
                .iter()
                .map(|entry| [entry.id.clone(), entry.title.clone(), format!("{} characters", entry.cast)]),
        ),
        Answer::Profile { profile } => {
            format!("{}: “{}”, with {} characters.", profile.id, profile.title, profile.cast.len())
        }
        Answer::Games { games } if games.is_empty() => "No source knows a game with that title.".to_owned(),
        Answer::Games { games } => table(games.iter().map(|game| {
            let year = game.year.map_or_else(String::new, |year| year.to_string());
            [game.key.clone(), short(&game.title, 56), year, game.source.clone()]
        })),
        Answer::Question { text } => text.clone(),
        Answer::Engines { engines } => table(engines.iter().map(|engine| {
            let ready = match &engine.needs {
                None => "ready".to_owned(),
                Some(id) => format!("needs `locutura fetch {id}`"),
            };
            [engine.id.clone(), ready, engine.summary.clone()]
        })),
        Answer::Voices { voices } => table(
            voices
                .iter()
                .map(|card| [card.id.clone(), card.name.clone(), whose(card), card.accent.0.clone()]),
        ),
        Answer::Downloads { downloads } => downloads.iter().map(download).collect::<Vec<_>>().join("\n\n"),
        Answer::Key { kept } => if *kept { "There is a key." } else { "There is no key." }.to_owned(),
        Answer::Devices { devices } => devices.join("\n"),
        Answer::Hosts { hosts } => hosts
            .iter()
            .map(|host| format!("{}\n  {}", host.name, host.purpose))
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn how_things_are(status: &Status) -> String {
    let mut text = match &status.target {
        None => return with_trouble("No game is being read. `locutura play` begins.".to_owned(), status),
        Some(target) => format!("Reading “{}”", target.title),
    };
    if let Some(profile) = &status.profile {
        let _ = write!(text, " with the profile {profile}");
    }
    text.push('.');
    if status.paused {
        text.push_str("\nPaused. `locutura resume` goes on.");
    }
    if !status.has_text_box {
        text.push_str("\nThe text box has not been found yet. `locutura areas find` looks for it.");
    }
    let _ = write!(text, "\nPace {:.2}", status.pace);
    if let Some(delay) = status.delay_ms {
        let _ = write!(text, ", and a line is heard {delay} ms after it was there");
    }
    text.push('.');
    if let Some(line) = &status.line {
        let _ = write!(text, "\nLast line: {}", spoken(&line.who, &line.text));
    }
    with_trouble(text, status)
}

fn with_trouble(text: String, status: &Status) -> String {
    if status.trouble.is_empty() { text } else { format!("{text}\n{}", status.trouble) }
}

/// What to print when things change from `before` to `now`: the line as it grows, and a new line for whatever
/// is new.
pub fn changes(before: &Status, now: &Status) -> String {
    let mut text = String::new();
    if now.trouble != before.trouble && !now.trouble.is_empty() {
        let _ = write!(text, "\n({})", now.trouble);
    }
    match (&before.line, &now.line) {
        (_, None) => {}
        (Some(old), Some(new))
            if old.who == new.who && new.text.starts_with(&old.text) && text.is_empty() =>
        {
            text.push_str(&new.text[old.text.len()..]);
        }
        (_, Some(new)) => {
            let _ = write!(text, "\n{}", spoken(&new.who, &new.text));
        }
    }
    text
}

fn spoken(who: &str, text: &str) -> String {
    if who.is_empty() { text.to_owned() } else { format!("{who}: {text}") }
}

fn download(download: &locutura_protocol::Download) -> String {
    let locutura_protocol::Download { id, name, purpose, from, bytes, licence, here, shipped, essential } =
        download;
    let state = match (here, essential) {
        _ if *shipped => "came with the program",
        (true, _) => "is here",
        (false, true) => "is missing, and nothing works without it",
        (false, false) => "can be fetched",
    };
    format!(
        "{id}: {name} {state}\n  {purpose}\n  {} from {from}. Licence: {licence}.",
        size(*bytes),
        licence = licence.trim_end_matches('.')
    )
}

/// How sure Locutura is of the text box, and what the player can do about it. Nothing if they have said
/// themselves where it is.
pub fn how_sure_of_the_box(areas: &Areas) -> Option<String> {
    let text = match areas {
        Areas { approved: true, .. } => return None,
        Areas { text: None, .. } => {
            "Looking for the text box. That takes a line of dialogue or two. If it does not work, type \
             `locutura areas find --use` while a line is on the screen."
        }
        Areas { proven: true, .. } => {
            "The text box was found by itself and reads well. `locutura areas find --use` confirms it, while a line \
             is on the screen."
        }
        _ => {
            "The text box was found by itself, and nobody has confirmed it. Type `locutura areas find --use` while \
             a line is on the screen."
        }
    };
    Some(text.to_owned())
}

/// A title that fits into a line.
pub fn short(text: &str, longest: usize) -> String {
    if text.chars().count() <= longest {
        return text.to_owned();
    }
    let kept: String = text.chars().take(longest - 1).collect();
    format!("{}…", kept.trim_end())
}

/// Everybody in a game and their voices.
pub fn cast(profile: &Profile, engine: &str, voices: &[VoiceCard]) -> String {
    let row = |name: &str, given: &locutura_core::Voices, about: String| {
        let voice = given.on(engine).map_or_else(String::new, |choice| voice_by_name(&choice.voice, voices));
        [name.to_owned(), voice, about]
    };
    let narrator = row("(narrator)", &profile.narrator, String::new());
    let everybody = profile.cast.iter().map(|somebody| {
        let manner: Vec<&str> = somebody.manner.iter().map(|manner| manner.value.as_str()).collect();
        let about = format!("{}, {}", age(somebody.age.value), gender(somebody.gender.value));
        row(&somebody.name, &somebody.voices, [vec![about.as_str()], manner].concat().join(", "))
    });
    table(std::iter::once(narrator).chain(everybody))
}

/// "Sterling, a middle-aged man". If the engine does not know it any more, what is written in the profile.
fn voice_by_name(id: &str, voices: &[VoiceCard]) -> String {
    let Some(card) = voices.iter().find(|card| card.id == id) else { return id.to_owned() };
    let (woman, man) = match card.age {
        AgeGroup::Child => ("a girl", "a boy"),
        AgeGroup::Teen => ("a teenage girl", "a teenage boy"),
        AgeGroup::Young => ("a young woman", "a young man"),
        AgeGroup::Middle => ("a middle-aged woman", "a middle-aged man"),
        AgeGroup::Old => ("an old woman", "an old man"),
    };
    match card.gender {
        Gender::Female => format!("{}, {woman}", card.name),
        Gender::Male => format!("{}, {man}", card.name),
        Gender::Unknown => card.name.clone(),
    }
}

/// One voice.
pub fn voice(choice: Option<&VoiceChoice>, voices: &[VoiceCard]) -> String {
    let Some(VoiceChoice { engine, voice, shift, pace, chosen_by_player }) = choice else {
        return "No voice yet.".to_owned();
    };
    let chosen = if *chosen_by_player { ", chosen by you" } else { "" };
    let voice = voice_by_name(voice, voices);
    format!("{voice} ({engine}), moved by {shift} semitones, at the pace {pace}{chosen}")
}

/// All settings, one in each line, by their names.
pub fn settings(settings: &Value) -> String {
    fn collect(name: &str, value: &Value, rows: &mut Vec<[String; 2]>) {
        match value {
            Value::Object(fields) => {
                for (field, value) in fields {
                    let name = if name.is_empty() { field.clone() } else { format!("{name}.{field}") };
                    collect(&name, value, rows);
                }
            }
            value => rows.push([name.to_owned(), self::value(value)]),
        }
    }
    let mut rows = Vec::new();
    collect("", settings, &mut rows);
    table(rows)
}

/// One setting.
pub fn value(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "(as usual)".to_owned(),
        // They are kept with less precision than they are printed with.
        Value::Number(number) if number.is_f64() => number
            .as_f64()
            .map_or_else(String::new, |number| format!("{}", (number * 1000.0).round() / 1000.0)),
        other => other.to_string(),
    }
}

/// A number of bytes for people.
pub fn size(bytes: u64) -> String {
    let millions = bytes as f64 / 1e6;
    if millions < 10.0 { format!("{millions:.1} MB") } else { format!("{millions:.0} MB") }
}

fn whose(card: &VoiceCard) -> String {
    format!("{}, {}", age(card.age), gender(card.gender))
}

const fn age(age: AgeGroup) -> &'static str {
    match age {
        AgeGroup::Child => "child",
        AgeGroup::Teen => "teenager",
        AgeGroup::Young => "young",
        AgeGroup::Middle => "middle-aged",
        AgeGroup::Old => "old",
    }
}

const fn gender(gender: Gender) -> &'static str {
    match gender {
        Gender::Female => "female",
        Gender::Male => "male",
        Gender::Unknown => "unknown",
    }
}

fn numbers(area: Area) -> String {
    format!("{:.3},{:.3},{:.3},{:.3}", area.left(), area.top(), area.width(), area.height())
}

/// Columns as wide as their widest entry.
fn table<const COLUMNS: usize>(rows: impl IntoIterator<Item = [String; COLUMNS]>) -> String {
    let rows: Vec<_> = rows.into_iter().collect();
    let width = |column: usize| rows.iter().map(|row| row[column].chars().count()).max().unwrap_or(0);
    let widths: Vec<usize> = (0..COLUMNS).map(width).collect();
    let line = |row: &[String; COLUMNS]| {
        let cells = row.iter().zip(&widths).map(|(cell, width)| format!("{cell:width$}"));
        cells.collect::<Vec<_>>().join("  ").trim_end().to_owned()
    };
    rows.iter().map(line).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use locutura_core::Kind;
    use locutura_protocol::SpokenLine;

    use super::*;

    fn status(who: &str, text: &str, speaking: bool) -> Status {
        let line = SpokenLine { who: who.into(), character: None, kind: Kind::Dialogue, text: text.into() };
        Status { line: Some(line), speaking, ..Status::default() }
    }

    #[test]
    fn whoever_follows_sees_every_line_grow_and_only_once() {
        let story = [
            Status::default(),
            status("Ada", "Well,", true),
            status("Ada", "Well, sit down.", true),
            status("Ada", "Well, sit down.", false),
            status("", "He did.", true),
        ];
        let printed: String = story.windows(2).map(|two| changes(&two[0], &two[1])).collect();
        assert_eq!(printed, "\nAda: Well, sit down.\nHe did.");
        let silent = Status { trouble: "No loudspeaker.".into(), ..Status::default() };
        assert_eq!(changes(&Status::default(), &silent), "\n(No loudspeaker.)");
    }

    #[test]
    fn a_title_never_breaks_the_table() {
        assert_eq!(short("The Lamp House", 14), "The Lamp House");
        assert_eq!(short("The Lamp House of Averley", 15), "The Lamp House…");
    }

    #[test]
    fn columns_stand_below_each_other() {
        let rows = [["a", "one", "x"], ["long", "2", ""]].map(|row| row.map(ToOwned::to_owned));
        assert_eq!(table(rows), "a     one  x\nlong  2");
    }
}
