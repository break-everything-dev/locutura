//! How the words of a game are said, as its profile has it. This overrules everything.

use std::collections::HashMap;

use locutura_core::Pronunciation;

use super::{Reading, Say};
use crate::sounds::{Word, ipa, respelling, sounds_of};

/// The words that somebody has told us about.
#[derive(Debug, Default)]
pub(crate) struct Taught(HashMap<String, Say>);

impl Taught {
    pub(crate) fn new(words: &[Pronunciation]) -> Self {
        let known = words.iter().filter_map(|word| Some((key(&word.word), say(&word.word, &word.sounds)?)));
        Self(known.collect())
    }

    /// What to say for a word, in any case.
    pub(super) fn say(&self, word: &str) -> Option<Say> {
        self.0.get(&key(word)).cloned()
    }

    /// For a whole chunk, also with an 's behind it.
    pub(super) fn read(&self, core: &str) -> Option<Reading> {
        if let Some(say) = self.say(core) {
            return Some(Reading::of([say]));
        }
        let owner = core.strip_suffix("'s")?;
        let mut say = self.say(owner)?;
        say.text.push_str("'s");
        // Only the sounds of the ending are wanted, which depend on the last sound of the word.
        say.sounds = say.sounds.map(crate::sounds::parts::owning);
        Some(Reading::of([say]))
    }
}

fn key(word: &str) -> String {
    word.replace('’', "'").to_lowercase()
}

/// Three ways to write it: phonetic script between slashes, syllables such as `shih-VAWN`, any other spelling.
fn say(word: &str, written: &str) -> Option<Say> {
    let written = written.trim();
    if written.is_empty() {
        return None;
    }
    let in_script = written.strip_prefix('/').and_then(|rest| rest.strip_suffix('/'));
    let sounds: Option<Word> = match in_script {
        Some(script) => ipa::parse(script).map(|words| words.concat()),
        None => respelling::read(written),
    };
    if let Some(sounds) = sounds {
        return Some(Say::sounding(respelt(word, &sounds), sounds));
    }
    let sounds = written.split([' ', '-']).flat_map(|part| sounds_of(part).0).collect();
    Some(Say::sounding(written, sounds))
}

/// What a voice that reads text is given, so that it says these sounds: small letters, as loud ones would be
/// taken for initials, and a capital in front if it is a name.
pub(crate) fn respelt(word: &str, sounds: &[crate::sounds::Phone]) -> String {
    let letters = respelling::respell(sounds).to_lowercase();
    if word.starts_with(char::is_uppercase) {
        let mut rest = letters.chars();
        rest.next().map(|first| first.to_uppercase().chain(rest).collect()).unwrap_or_default()
    } else {
        letters
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spoken::{Part, spoken};

    fn taught(word: &str, sounds: &str) -> Taught {
        Taught::new(&[Pronunciation { word: word.into(), sounds: sounds.into() }])
    }

    fn heard(line: &str, taught: &Taught) -> Vec<(String, String)> {
        let words = spoken(line, taught).into_iter().filter_map(|part| match part {
            Part::Word(say) => {
                Some((say.text, say.sounds.map(|word| ipa::written(&word)).unwrap_or_default()))
            }
            Part::Mark(_) => None,
        });
        words.collect()
    }

    #[test]
    fn three_ways_to_write_a_pronunciation_are_understood() {
        for sounds in ["/ʃɪˈvɔːn/", "shih-VAWN"] {
            assert_eq!(
                heard("Siobhan", &taught("Siobhan", sounds)),
                [("Shih-vawn".into(), "ʃɪvˈɔːn".into())],
                "{sounds}"
            );
        }
        let (text, sounds) = heard("siobhan!", &taught("Siobhan", "shivorn")).remove(0);
        assert_eq!(text, "shivorn");
        assert!(sounds.starts_with('ʃ'), "{sounds}");
    }

    #[test]
    fn what_was_taught_overrules_everything_and_goes_with_endings() {
        let words = taught("Hmph", "/mɔːs/");
        assert_eq!(heard("Hmph", &words)[0].1, "mˈɔːs");
        assert_eq!(heard("Hmph's", &words)[0].1, "mˈɔːsɪz");
        assert_eq!(heard("Hmph-san", &words)[0].1, "mˈɔːs");
    }
}
