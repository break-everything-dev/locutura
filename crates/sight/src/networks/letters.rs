use std::path::Path;

use crate::SightError;

/// The letters a network knows, in the order in which it numbers them.
///
/// They are read from the file that belongs to the network, so that the two cannot drift apart. It is
/// written in YAML, but of all of YAML only this list matters, and it has a very plain form.
#[derive(Debug)]
pub(crate) struct Letters(Vec<char>);

impl Letters {
    pub(crate) fn open(path: &Path) -> Result<Self, SightError> {
        let failed = |why: String| SightError::Letters { path: path.to_owned(), why };
        let text = std::fs::read_to_string(path).map_err(|error| failed(format!("{error}.")))?;
        Self::parse(&text).map_err(failed)
    }

    fn parse(text: &str) -> Result<Self, String> {
        let list = text.split_once("character_dict:\n").ok_or("it has no list of letters.")?.1;
        let entries = list.lines().map_while(|line| line.strip_prefix("  - "));
        let letters: Result<Vec<_>, _> =
            entries.map(|entry| letter(entry).ok_or_else(|| format!("“{entry}” is no letter."))).collect();
        match letters? {
            letters if letters.is_empty() => Err("its list of letters is empty.".to_owned()),
            letters => Ok(Self(letters)),
        }
    }

    /// How many answers the network has: one for every letter, one for "nothing" and one for a blank.
    pub(crate) const fn classes(&self) -> usize {
        self.0.len() + 2
    }

    /// What an answer means. The first one is "nothing", the last one a blank.
    pub(crate) fn letter(&self, class: usize) -> Option<char> {
        match class.checked_sub(1)? {
            index if index == self.0.len() => Some(' '),
            index => self.0.get(index).copied(),
        }
    }
}

/// One entry: a letter, in quotation marks if it means something in YAML.
fn letter(entry: &str) -> Option<char> {
    let bare = match entry {
        "''''" => "'",
        _ => entry.strip_prefix('\'').and_then(|rest| rest.strip_suffix('\'')).unwrap_or(entry),
    };
    let mut letters = bare.chars();
    letters.next().filter(|_| letters.next().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "PostProcess:\n  name: CTCLabelDecode\n  character_dict:\n  - '!'\n  - '\"'\n  - ''''\n  - \\\n  - \u{3000}\n  - A\n  - 猫\nMore: 1\n";

    #[test]
    fn the_letters_are_numbered_from_one_and_the_blank_comes_last() {
        let letters = Letters::parse(FILE).unwrap();
        assert_eq!(letters.classes(), 9);
        let read: Vec<_> = (0..10).map(|class| letters.letter(class)).collect();
        let known = ['!', '"', '\'', '\\', '\u{3000}', 'A', '猫', ' '].map(Some);
        assert_eq!(read[0], None);
        assert_eq!(read[1..9], known);
        assert_eq!(read[9], None);
    }

    #[test]
    fn a_file_without_letters_is_explained() {
        assert_eq!(Letters::parse("Global:\n").unwrap_err(), "it has no list of letters.");
        assert_eq!(Letters::parse("  character_dict:\n  - ab\n").unwrap_err(), "“ab” is no letter.");
        let error = Letters::open(Path::new("/nowhere/inference.yml")).unwrap_err().to_string();
        assert!(error.contains("Fetch the file again"), "{error}");
    }
}
