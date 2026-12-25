//! Who is speaking, what they say, and how: the heart of the panel, and of the page *Play*.

use locutura_core::{CharacterId, Kind, OnNext, Profile, Settings, VoiceChoice};
use locutura_protocol::{Request, SpokenLine, Wanted};
use serde::Serialize;

use super::known::{Known, member};
use super::voices::{Voice, voice};
use super::words::{per_cent, times};

/// What the panel shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct View {
    /// The title of the game, or empty.
    pub game: String,
    /// Whether a game is being read.
    pub reading: bool,
    /// Whether somebody is speaking right now.
    pub speaking: bool,
    /// Whether the player wants quiet.
    pub paused: bool,
    /// One or two words on the state, for the player and for screen readers.
    pub state: String,
    /// Whether there is a line to show.
    pub has_line: bool,
    /// Who speaks.
    pub who: String,
    /// What makes the line special, such as "thinks". Usually empty.
    pub manner: String,
    /// The speaker's colour, or -1 for the narrator and everything that is nobody's.
    pub colour: i32,
    /// The line, or what to do if there is none.
    pub text: String,
    /// The first letter of the word that is being said, as a position in `text`.
    pub from: usize,
    /// The end of that word; the same as `from` if nobody knows.
    pub to: usize,
    /// How much of the line has been said, from 0 to 1.
    pub said: f64,
    /// The pace that is set.
    pub pace: f32,
    /// The same as words.
    pub pace_words: String,
    /// "Catching up at 1.3×" while that is so.
    pub hurry: String,
    /// How loud.
    pub volume: f32,
    /// The same as words.
    pub volume_words: String,
    /// What happens on "next".
    pub on_next: &'static str,
    /// The same as words.
    pub on_next_words: &'static str,
    /// Whether "next" is pressed for the player.
    pub press_next: bool,
    /// Whose voice can be changed here: "Mirelle's voice". Empty if nobody's.
    pub whose: String,
    /// That voice.
    pub voice: Voice,
}

/// What the panel shows now.
pub fn view(known: &Known) -> View {
    let status = &known.status;
    let settings = &known.settings;
    let profile = known.playing();
    let game = profile
        .map(|profile| profile.title.clone())
        .filter(|title| !title.is_empty())
        .or_else(|| status.target.as_ref().map(|target| target.title.clone()))
        .unwrap_or_default();
    let mut view = View {
        game,
        reading: status.target.is_some(),
        speaking: status.speaking && !status.paused,
        paused: status.paused,
        state: state(known).to_owned(),
        colour: NOBODY,
        pace: settings.speech.pace,
        pace_words: times(settings.speech.pace),
        hurry: hurry(settings, status.pace, status.speaking),
        volume: settings.speech.volume,
        volume_words: per_cent(settings.speech.volume),
        on_next: on_next_key(settings.reading.on_next),
        on_next_words: on_next_words(settings.reading.on_next),
        press_next: settings.reading.press_next,
        ..View::default()
    };
    match &status.line {
        Some(line) => show_line(&mut view, known, profile, line),
        None => empty(known).clone_into(&mut view.text),
    }
    view
}

/// The colour of the narrator and of everything that nobody says.
pub const NOBODY: i32 = -1;

/// The colour of whoever has this place in the cast.
pub fn colour(place: usize) -> i32 {
    i32::try_from(place).unwrap_or(NOBODY)
}

fn show_line(view: &mut View, known: &Known, profile: Option<&Profile>, line: &SpokenLine) {
    let found = speaker(profile, line).and_then(|id| member(profile?, id));
    view.has_line = true;
    who(line).clone_into(&mut view.who);
    manner(line.kind).clone_into(&mut view.manner);
    view.colour = found.map_or(NOBODY, |(place, _)| colour(place));
    view.text.clone_from(&line.text);
    let letters = line.text.chars().count();
    if let Some((from, to)) = known.saying.filter(|(from, to)| from < to && *to <= letters) {
        // Qt counts in UTF-16, we count letters.
        view.from = wide(&line.text, from);
        view.to = wide(&line.text, to);
        view.said = to as f64 / letters as f64;
    } else {
        view.said = if known.status.speaking { 1.0 } else { 0.0 };
    }
    if let Some(profile) = profile {
        let theirs = found.map_or(&profile.narrator, |(_, somebody)| &somebody.voices);
        view.whose = found.map_or_else(
            || "The narrator’s voice".to_owned(),
            |(_, somebody)| format!("{}’s voice", somebody.name),
        );
        view.voice = voice(known, known.voice_of(theirs));
    }
}

/// Whose voice says the line: whoever speaks, or whoever tells the story.
fn speaker<'a>(profile: Option<&'a Profile>, line: &'a SpokenLine) -> Option<&'a str> {
    let teller = || Some(profile?.told_by.as_ref()?.0.as_str());
    line.character.as_deref().or_else(teller)
}

fn wide(text: &str, letters: usize) -> usize {
    text.chars().take(letters).map(char::len_utf16).sum()
}

fn who(line: &SpokenLine) -> &str {
    match line.kind {
        Kind::Sound => "A sound",
        Kind::Caption => "On the picture",
        Kind::Choice => "Your choices",
        Kind::Scene => "The picture",
        Kind::Narration if line.who.is_empty() => "Narrator",
        Kind::Dialogue | Kind::Thought if line.who.is_empty() => "Somebody",
        _ => &line.who,
    }
}

const fn manner(kind: Kind) -> &'static str {
    match kind {
        Kind::Thought => "thinks",
        _ => "",
    }
}

fn state(known: &Known) -> &'static str {
    let status = &known.status;
    match () {
        () if status.paused => "Paused",
        () if status.speaking => "Speaking",
        () if status.target.is_none() => "No game",
        () if !status.has_text_box => "Looking for the text",
        () => "Listening for the next line",
    }
}

fn empty(known: &Known) -> &'static str {
    let status = &known.status;
    match () {
        () if status.target.is_none() => "Choose the game to be read, and its first line appears here.",
        () if !status.has_text_box => "The first line appears here as soon as the text box is marked.",
        () => "Go on in the game. The next line is read aloud and appears here.",
    }
}

fn hurry(settings: &Settings, heard: f32, speaking: bool) -> String {
    let faster = speaking && heard > settings.speech.pace * 1.03;
    if faster { format!("Catching up at {}", times(heard)) } else { String::new() }
}

/// The names of the three rules, as the page and the settings write them.
pub const ON_NEXT: [(OnNext, &str, &str); 3] = [
    (OnNext::Stop, "stop", "Stop"),
    (OnNext::FinishSentence, "finish_sentence", "Finish the sentence"),
    (OnNext::FinishAll, "finish_all", "Finish everything"),
];

fn on_next_key(rule: OnNext) -> &'static str {
    ON_NEXT.iter().find(|(one, ..)| *one == rule).map_or("", |(_, key, _)| key)
}

fn on_next_words(rule: OnNext) -> &'static str {
    ON_NEXT.iter().find(|(one, ..)| *one == rule).map_or("", |(.., words)| words)
}

/// The rule with that name.
pub fn on_next(key: &str) -> Option<OnNext> {
    ON_NEXT.iter().find(|(_, one, _)| *one == key).map(|(rule, ..)| *rule)
}

/// The voice of whoever speaks now.
pub fn current_voice(known: &Known) -> Option<VoiceChoice> {
    let profile = known.playing()?;
    let line = known.status.line.as_ref()?;
    let found = speaker(Some(profile), line).and_then(|id| member(profile, id));
    known.voice_of(found.map_or(&profile.narrator, |(_, somebody)| &somebody.voices)).cloned()
}

/// Another voice for whoever speaks now.
pub fn recast(known: &Known, wanted: &str) -> Option<Request> {
    let profile = known.playing()?;
    let line = known.status.line.as_ref()?;
    let character = speaker(Some(profile), line)
        .and_then(|id| member(profile, id))
        .map(|(_, somebody)| CharacterId(somebody.id.0.clone()));
    Some(Request::Recast { profile: profile.id.clone(), character, wanted: self::wanted(wanted)? })
}

/// What a button calls the voice that somebody should have.
pub fn wanted(name: &str) -> Option<Wanted> {
    Some(match name {
        "another" => Wanted::Another,
        "woman" => Wanted::Woman,
        "man" => Wanted::Man,
        "younger" => Wanted::Younger,
        "older" => Wanted::Older,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use locutura_core::Character;
    use locutura_protocol::{Status, Target};

    use super::*;

    fn target() -> Target {
        Target { id: 1, title: "The Lantern House".into(), program: "lantern.exe".into(), process: 7 }
    }

    fn known(line: Option<SpokenLine>) -> Known {
        let character: Character =
            serde_json::from_str(r#"{"id": "mirelle", "name": "Mirelle Ashdown"}"#).unwrap();
        let profile = Profile {
            id: "lantern".into(),
            title: "The Lantern House".into(),
            cast: vec![character],
            ..Profile::default()
        };
        let mut known = Known::default();
        known.profiles.insert("lantern".into(), profile);
        known.status = Status {
            target: Some(target()),
            profile: Some("lantern".into()),
            has_text_box: true,
            speaking: true,
            line,
            pace: 1.0,
            ..Status::default()
        };
        known
    }

    fn says(text: &str) -> SpokenLine {
        SpokenLine {
            who: "Mirelle".into(),
            character: Some("mirelle".into()),
            kind: Kind::Dialogue,
            text: text.into(),
        }
    }

    #[test]
    fn the_word_being_said_is_found_behind_letters_that_qt_counts_twice() {
        let mut known = known(Some(says("🕯 You came back")));
        known.saying = Some((2, 5));
        let view = view(&known);
        assert_eq!((view.from, view.to), (3, 6));
        assert!((view.said - 5.0 / 15.0).abs() < 1e-9);
    }

    #[test]
    fn the_narration_has_the_narrators_voice_unless_somebody_tells_the_story() {
        let narration =
            SpokenLine { who: String::new(), character: None, kind: Kind::Narration, text: "Rain.".into() };
        let mut known = known(Some(narration));
        let now = view(&known);
        assert_eq!(
            (now.who.as_str(), now.whose.as_str(), now.colour),
            ("Narrator", "The narrator’s voice", NOBODY)
        );
        let profile = known.profiles.get_mut("lantern").unwrap();
        profile.told_by = Some(CharacterId("mirelle".into()));
        assert_eq!(view(&known).whose, "Mirelle Ashdown’s voice");
        assert!(matches!(recast(&known, "older"), Some(Request::Recast { character: Some(_), .. })));
    }

    #[test]
    fn without_a_line_the_panel_says_what_to_do() {
        let mut known = Known::default();
        assert!(view(&known).text.starts_with("Choose the game"));
        known.status.target = Some(target());
        assert!(view(&known).text.contains("text box is marked"));
        assert_eq!(view(&known).game, "The Lantern House");
    }

    #[test]
    fn catching_up_is_said_only_while_it_happens() {
        let mut known = known(Some(says("Quick!")));
        assert_eq!(view(&known).hurry, "");
        known.status.pace = 1.3;
        assert_eq!(view(&known).hurry, "Catching up at 1.3×");
        known.status.speaking = false;
        assert_eq!(view(&known).hurry, "");
    }
}
