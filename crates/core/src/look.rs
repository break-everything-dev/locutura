use crate::Moment;

/// What could be read in the text box at one moment.
///
/// Looks are taken many times a second while a game types a line. No single one is to be believed:
/// letters fade in, a word may be cut in the middle, and a recogniser changes its mind.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Look {
    /// When the picture was taken, not when it had been read.
    pub at: Moment,
    /// The lines of the box from top to bottom. Empty if there is no text.
    pub lines: Vec<SeenLine>,
    /// What the name plate says, if the game has one and it could be read.
    pub name: Option<String>,
    /// Whether the text in the box has stopped changing since the look before.
    pub still: bool,
}

/// One line of the text box.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeenLine {
    /// Its words from left to right.
    pub words: Vec<SeenWord>,
}

/// One word as it was recognised.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenWord {
    /// The letters, with whatever punctuation is attached to them.
    pub text: String,
    /// How sure the recogniser is, from 0 to 1.
    pub confidence: f32,
    /// Whether the word has its final shape: a gap or another word follows, or the line has ended.
    /// The word at the growing edge has not.
    pub whole: bool,
}

impl Look {
    /// All words in reading order.
    pub fn words(&self) -> impl Iterator<Item = &SeenWord> {
        self.lines.iter().flat_map(|line| &line.words)
    }

    /// Whether the box has no text.
    pub fn is_empty(&self) -> bool {
        self.words().next().is_none()
    }
}

impl SeenLine {
    /// A line of finished words, all of them certain. For tests and for sources that need no recogniser.
    pub fn of(text: &str) -> Self {
        let words = text
            .split_whitespace()
            .map(|word| SeenWord { text: word.to_owned(), confidence: 1.0, whole: true })
            .collect();
        Self { words }
    }
}
