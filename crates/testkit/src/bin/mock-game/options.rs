//! What can be said on the command line.

use std::{path::PathBuf, time::Duration};

use lexopt::{Arg, Parser, ValueExt};
use locutura_testkit::{BoxLook, Stage, Story, Style, Typeface};

pub const HELP: &str = "\
mock-game - a made-up visual novel for trying things out

Usage: mock-game [options]

Enter, Space or a click goes on, A switches auto-play, Escape ends the game.

What is played
  --story FILE          another story than the one that comes with it
  --auto MS             go on that many milliseconds after a complete line
  --speed N             letters in a second, 0 for whole lines at once (40)

How it looks
  --size WxH            pixels of the picture (1280x720)
  --borderless          fill the screen, without a frame
  --stretch N           draw the picture N times smaller and stretch it (1)
  --moving              a backdrop that moves all the time
  --fade MS             let every letter fade in
  --paper               a light box with dark letters
  --opacity N           how much the box covers, 0 to 1 (0.82)
  --book                a font with serifs
  --text-size N         larger or smaller letters (1)
  --no-marker           no blinking mark after a line
  --no-figures          nobody can be seen

Without a window
  --headless FOLDER     write pictures (PNG) and what is on them (JSON), then end
  --every MS            a picture for every so many milliseconds, not only of complete lines

For tests
  --puppet              stand still and obey orders on standard input; see docs/mock-game.md
";

/// Everything that can be said on the command line.
pub struct Options {
    pub story: Story,
    pub style: Style,
    pub width: u32,
    pub height: u32,
    pub auto: Option<Duration>,
    pub borderless: bool,
    pub puppet: bool,
    pub headless: Option<PathBuf>,
    pub every: Option<Duration>,
}

impl Options {
    /// Reads the command line. Nothing if somebody has asked for help.
    pub fn from_command_line() -> Result<Option<Self>, String> {
        Self::read(Parser::from_env()).map_err(|error| format!("{error}. Try --help."))
    }

    fn read(mut words: Parser) -> Result<Option<Self>, lexopt::Error> {
        let mut options = Self {
            story: Story::sample(),
            style: Style::default(),
            width: 1280,
            height: 720,
            auto: None,
            borderless: false,
            puppet: false,
            headless: None,
            every: None,
        };
        let style = &mut options.style;
        while let Some(word) = words.next()? {
            match word {
                Arg::Long("help") | Arg::Short('h') => return Ok(None),
                Arg::Long("story") => options.story = words.value()?.parse_with(read_story)?,
                Arg::Long("auto") => options.auto = Some(words.value()?.parse_with(millis)?),
                Arg::Long("speed") => style.letters_per_second = words.value()?.parse()?,
                Arg::Long("size") => (options.width, options.height) = words.value()?.parse_with(size)?,
                Arg::Long("borderless") => options.borderless = true,
                Arg::Long("stretch") => style.stretched = words.value()?.parse()?,
                Arg::Long("moving") => style.moving = true,
                Arg::Long("fade") => style.letter_fade = words.value()?.parse_with(millis)?,
                Arg::Long("paper") => style.text_box = BoxLook::Paper,
                Arg::Long("opacity") => style.opacity = words.value()?.parse()?,
                Arg::Long("book") => style.typeface = Typeface::Book,
                Arg::Long("text-size") => style.text_size = words.value()?.parse()?,
                Arg::Long("no-marker") => style.marker = false,
                Arg::Long("no-figures") => style.figures = false,
                Arg::Long("headless") => options.headless = Some(words.value()?.into()),
                Arg::Long("every") => options.every = Some(words.value()?.parse_with(millis)?),
                Arg::Long("puppet") => options.puppet = true,
                other => return Err(other.unexpected()),
            }
        }
        Ok(Some(options))
    }

    /// The stage on which all this is played.
    pub fn stage(&self) -> Stage {
        Stage::new(self.story.clone(), self.style, self.width, self.height)
    }
}

fn read_story(file: &str) -> Result<Story, String> {
    let text = std::fs::read_to_string(file).map_err(|why| format!("“{file}” cannot be read: {why}"))?;
    Story::parse(&text).map_err(|why| why.to_string())
}

fn millis(number: &str) -> Result<Duration, std::num::ParseIntError> {
    number.parse().map(Duration::from_millis)
}

/// Reads a size such as `1280x720`.
pub fn size(text: &str) -> Result<(u32, u32), String> {
    let sides =
        text.split_once('x').and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?)));
    sides
        .filter(|&(width, height)| (16..=16_384).contains(&width) && (16..=16_384).contains(&height))
        .ok_or_else(|| format!("“{text}” is not a size. Write it like 1280x720"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(words: &[&str]) -> Result<Option<Options>, lexopt::Error> {
        Options::read(Parser::from_args(words))
    }

    #[test]
    fn everything_in_the_help_is_understood_and_nothing_else() {
        let values = [
            ("--story", concat!(env!("CARGO_MANIFEST_DIR"), "/stories/last-lamp.story")),
            ("--size", "800x600"),
        ];
        let mentioned = HELP.split_whitespace().filter(|word| word.starts_with("--"));
        for option in mentioned.filter(|&option| option != "--help") {
            let takes_value = HELP.lines().any(|line| {
                let mut words = line.split_whitespace();
                words.next() == Some(option) && words.next().is_some_and(|next| next == next.to_uppercase())
                    || line.contains(&format!("{option} WxH"))
            });
            let value = values.iter().find(|(name, _)| *name == option).map_or("1", |(_, value)| value);
            let words = if takes_value { vec![option, value] } else { vec![option] };
            assert!(read(&words).is_ok_and(|options| options.is_some()), "{option}");
        }
        assert!(read(&["--sound"]).is_err());
    }

    #[test]
    fn a_wrong_size_is_explained() {
        let why = read(&["--size", "large"]).err().unwrap().to_string();
        assert!(why.contains("1280x720"), "{why}");
    }
}
