use thiserror::Error;

use crate::Place;

/// What happens in the made-up game, one [`Beat`] after the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Story {
    /// The title of the game.
    pub title: String,
    /// Everybody who may speak.
    pub cast: Vec<String>,
    /// What is shown, from one press of "next" to the following one. There is at least one.
    pub beats: Vec<Beat>,
}

/// One screen: what stays until the player goes on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Beat {
    /// Where it happens.
    pub place: Place,
    /// Who really speaks. Nobody if the story is being told.
    pub speaker: Option<String>,
    /// What the name plate says, which may be `???` for somebody who has not been introduced.
    pub plate: Option<String>,
    /// The text in the box.
    pub text: String,
    /// A sound that is written large across the picture.
    pub sound: Option<String>,
    /// What the player can choose from once the text is complete.
    pub choices: Vec<String>,
}

/// Why a file is not a story.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("Line {line} of the story: {why}")]
pub struct StoryError {
    /// The line, counted from 1.
    pub line: usize,
    /// What is wrong with it and what was expected.
    pub why: String,
}

impl Story {
    /// The story that comes with the test kit.
    ///
    /// # Panics
    /// Never: a test reads it.
    #[expect(clippy::expect_used, reason = "the file is a part of the program and a test reads it")]
    pub fn sample() -> Self {
        Self::parse(include_str!("../stories/last-lamp.story"))
            .expect("the story of the test kit is well-formed")
    }

    /// Reads a story from plain text. Every line is one screen:
    ///
    /// ```text
    /// # The title
    /// Cast: Wren, Mr. Marsh        everybody who may speak
    /// [harbour]                    where it happens from here on: harbour, street or workshop
    /// The sea was calm.            the story being told
    /// Wren: Who are you?           somebody speaks
    /// Mr. Marsh as ???: Guess.     … under another name
    /// ! CRASH                      a sound across the picture of the next line
    /// ? What do you do?            a question to the player, followed by the options
    /// - Run.
    /// - Stay.
    /// // A remark that nobody sees. Empty lines count for nothing.
    /// ```
    pub fn parse(text: &str) -> Result<Self, StoryError> {
        let mut story =
            Self { title: "A game without a title".to_owned(), cast: Vec::new(), beats: Vec::new() };
        let mut place = Place::default();
        let mut sound = None;
        for (number, line) in text.lines().enumerate() {
            let line = line.trim();
            let wrong = |why: String| StoryError { line: number + 1, why };
            if line.is_empty() || line.starts_with("//") {
                // For the reader of the file only.
            } else if let Some(title) = line.strip_prefix("# ") {
                title.clone_into(&mut story.title);
            } else if let Some(cast) = line.strip_prefix("Cast:") {
                story.cast = cast.split(',').map(|name| name.trim().to_owned()).collect();
            } else if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
                place = Place::named(name).ok_or_else(|| {
                    let known = Place::ALL.map(Place::name).join(", ");
                    wrong(format!("there is no place called “{name}”. There are: {known}."))
                })?;
            } else if let Some(word) = line.strip_prefix("! ") {
                sound = Some(word.to_owned());
            } else if let Some(option) = line.strip_prefix("- ") {
                match story.beats.last_mut() {
                    Some(beat) if beat.speaker.is_none() => beat.choices.push(option.to_owned()),
                    _ => {
                        return Err(wrong(
                            "an option has to follow a question that begins with “?”.".to_owned(),
                        ));
                    }
                }
            } else {
                let mut beat = Beat { place, sound: sound.take(), ..Beat::default() };
                line.strip_prefix("? ").unwrap_or(line).clone_into(&mut beat.text);
                if let Some((speaker, plate, words)) = spoken(line, &story.cast) {
                    beat.speaker = Some(speaker.to_owned());
                    beat.plate = Some(plate.to_owned());
                    words.clone_into(&mut beat.text);
                }
                story.beats.push(beat);
            }
        }
        if story.beats.is_empty() {
            return Err(StoryError { line: text.lines().count(), why: "nothing happens in it.".to_owned() });
        }
        Ok(story)
    }
}

/// Takes `Name: words` or `Name as Other: words` apart. Only names of the cast count, so that the
/// story may be told with colons in it.
fn spoken<'a>(line: &'a str, cast: &'a [String]) -> Option<(&'a str, &'a str, &'a str)> {
    cast.iter().find_map(|name| {
        let rest = line.strip_prefix(name.as_str())?;
        if let Some(words) = rest.strip_prefix(": ") {
            return Some((name.as_str(), name.as_str(), words));
        }
        let (plate, words) = rest.strip_prefix(" as ")?.split_once(": ")?;
        Some((name.as_str(), plate, words))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sample_has_everything_that_real_games_have() {
        let story = Story::sample();
        let any = |is: fn(&Beat) -> bool| story.beats.iter().any(is);
        assert!(story.cast.len() >= 4);
        assert!(any(|beat| beat.speaker.is_none()), "somebody tells the story");
        assert!(any(|beat| beat.plate.as_deref() == Some("???")), "somebody hides their name");
        assert!(any(|beat| beat.sound.is_some()), "something makes a noise");
        assert!(any(|beat| beat.choices.len() > 1), "there is a choice");
        assert!(any(|beat| beat.text.ends_with('?')) && any(|beat| beat.text.ends_with('!')));
        assert!(any(|beat| beat.text == "..."), "somebody says nothing");
        let hidden = story.beats.iter().find(|beat| beat.plate.as_deref() == Some("???")).unwrap();
        let shown = story.beats.iter().filter(|beat| beat.plate == hidden.speaker);
        assert!(shown.count() > 0, "the hidden name is revealed later");
    }

    #[test]
    fn only_the_cast_speaks() {
        let story = Story::parse("Cast: Ada\nAda: Yes.\nShe wrote one word: no.").unwrap();
        assert_eq!(story.beats[0].speaker.as_deref(), Some("Ada"));
        assert_eq!(story.beats[0].text, "Yes.");
        assert_eq!(story.beats[1].speaker, None);
        assert_eq!(story.beats[1].text, "She wrote one word: no.");
    }

    #[test]
    fn a_name_can_be_hidden() {
        let story = Story::parse("Cast: Ada\nAda as ???: Guess.").unwrap();
        let beat = &story.beats[0];
        assert_eq!((beat.speaker.as_deref(), beat.plate.as_deref()), (Some("Ada"), Some("???")));
    }

    #[test]
    fn a_sound_belongs_to_the_next_line_only() {
        let story = Story::parse("! BANG\nIt broke.\nSilence.").unwrap();
        assert_eq!(story.beats[0].sound.as_deref(), Some("BANG"));
        assert_eq!(story.beats[1].sound, None);
    }

    #[test]
    fn mistakes_are_reported_with_their_line() {
        assert_eq!(Story::parse("Hello.\n[moon]").unwrap_err().line, 2);
        let error = Story::parse("Cast: Ada\nAda: Hi.\n- Leave.").unwrap_err();
        assert_eq!(
            error.to_string(),
            "Line 3 of the story: an option has to follow a question that begins with “?”."
        );
        assert!(Story::parse("// nothing").is_err());
    }
}
