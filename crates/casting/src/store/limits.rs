//! What a profile may contain. Profiles are passed on, so any of them may come from a stranger who
//! means no good: names that are paths, addresses that are programs, a million characters.

use locutura_core::{Character, Profile, VoiceChoice, Voices};

use crate::text::is_invisible;

/// Kilobytes in a file.
pub const LARGEST_FILE: u64 = 2048;
/// People in a game.
pub const MOST_CHARACTERS: usize = 1000;
/// Remarks about the manner of one of them.
pub const MOST_MANNERS: usize = 12;
/// Letters in a name.
pub const LONGEST_NAME: usize = 200;
/// Letters in the reason for something.
const LONGEST_REMARK: usize = 500;
/// Letters about the setting.
const LONGEST_SETTING: usize = 1000;

const MOST_ALIASES: usize = 50;
const MOST_ENGINES: usize = 20;
const MOST_PROGRAMS: usize = 50;
const MOST_WORDS: usize = 5000;
const MOST_SOURCES: usize = 50;

/// Says what is wrong with a profile, in a sentence, if something is.
pub fn check(profile: &Profile) -> Result<(), String> {
    text("the title", &profile.title, LONGEST_NAME)?;
    count("programs", profile.programs.len(), MOST_PROGRAMS)?;
    for program in &profile.programs {
        text("a program", program, LONGEST_NAME)?;
        if program.contains(['/', '\\']) {
            return Err(format!("The program ‘{program}’ has to be a file name without folders."));
        }
    }
    if let Some(setting) = &profile.setting {
        text("the setting", &setting.value, LONGEST_SETTING)?;
        text("the reason for the setting", &setting.why, LONGEST_REMARK)?;
    }
    if let Some(voiced) = &profile.voiced {
        text("the remark about voices", &voiced.why, LONGEST_REMARK)?;
    }
    voices(&profile.narrator)?;
    count("characters", profile.cast.len(), MOST_CHARACTERS)?;
    let mut ids = std::collections::HashSet::new();
    for somebody in &profile.cast {
        character(somebody)?;
        if !ids.insert(&somebody.id) {
            return Err(format!("There are two characters with the id ‘{}’.", somebody.id.0));
        }
    }
    count("words", profile.words.len(), MOST_WORDS)?;
    for word in &profile.words {
        text("a word", &word.word, LONGEST_NAME)?;
        text("the sound of a word", &word.sounds, LONGEST_NAME)?;
    }
    count("sources", profile.sources.len(), MOST_SOURCES)?;
    for source in &profile.sources {
        text("the name of a source", &source.name, LONGEST_NAME)?;
        text("the licence of a source", &source.licence, LONGEST_NAME)?;
        text("the address of a source", &source.address, LONGEST_REMARK)?;
        // The window opens these. Anything but a page could start a program.
        let is_page = source.address.starts_with("https://") || source.address.starts_with("http://");
        if !(is_page || source.address.is_empty()) {
            return Err(format!("‘{}’ is not the address of a page.", source.address));
        }
    }
    Ok(())
}

fn character(somebody: &Character) -> Result<(), String> {
    text("an id", &somebody.id.0, LONGEST_NAME)?;
    text("a name", &somebody.name, LONGEST_NAME)?;
    if somebody.id.0.is_empty() || somebody.name.is_empty() {
        return Err("Somebody in the cast has no id or no name.".to_owned());
    }
    count("aliases", somebody.aliases.len(), MOST_ALIASES)?;
    somebody.aliases.iter().try_for_each(|alias| text("an alias", alias, LONGEST_NAME))?;
    text("the reason for a gender", &somebody.gender.why, LONGEST_REMARK)?;
    text("the reason for an age", &somebody.age.why, LONGEST_REMARK)?;
    count("remarks about a manner", somebody.manner.len(), MOST_MANNERS)?;
    for manner in &somebody.manner {
        text("a manner", &manner.value, LONGEST_NAME)?;
        text("the reason for a manner", &manner.why, LONGEST_REMARK)?;
    }
    voices(&somebody.voices)
}

fn voices(voices: &Voices) -> Result<(), String> {
    count("engines for one person", voices.iter().count(), MOST_ENGINES)?;
    voices.iter().try_for_each(voice)
}

/// Engines look for their voices by these names, some of them on the disk.
fn voice(choice: &VoiceChoice) -> Result<(), String> {
    for name in [&choice.engine, &choice.voice] {
        text("the name of a voice", name, LONGEST_NAME)?;
        if name.is_empty() || name.contains(['/', '\\']) || name.contains("..") {
            return Err(format!("‘{name}’ cannot be the name of an engine or of a voice."));
        }
    }
    if !(-12.0..=12.0).contains(&choice.shift) {
        return Err(format!("The voice ‘{}’ is shifted by more than an octave.", choice.voice));
    }
    if !(0.5..=2.0).contains(&choice.pace) {
        return Err(format!("The pace of the voice ‘{}’ has to lie between 0.5 and 2.", choice.voice));
    }
    Ok(())
}

fn text(what: &str, value: &str, longest: usize) -> Result<(), String> {
    if value.chars().count() > longest {
        return Err(format!("The length of {what} is more than {longest} letters."));
    }
    if value.contains(is_invisible) {
        return Err(format!("There are control characters in {what}."));
    }
    Ok(())
}

fn count(what: &str, number: usize, most: usize) -> Result<(), String> {
    if number > most {
        return Err(format!("There are {number} {what} where at most {most} can be used."));
    }
    Ok(())
}
