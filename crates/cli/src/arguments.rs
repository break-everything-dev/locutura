//! What can be typed.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};
use locutura_core::Area;

/// Gives a voice to games that have none: reads their dialogue aloud while it is being typed.
///
/// Begin with `locutura fetch`, start your game, and then type `locutura play`.
#[derive(Debug, Parser)]
#[command(name = "locutura", version, arg_required_else_help = true, disable_help_subcommand = true)]
pub struct Arguments {
    /// Print answers as JSON, one object in each line, for other programs.
    #[arg(long, global = true)]
    pub json: bool,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Read a game aloud: the window in front, or the one that is named.
    Play {
        /// A part of the title of its window.
        #[arg(long, value_name = "TITLE")]
        window: Option<String>,
        /// The profile to use instead of the one that fits.
        #[arg(long, value_name = "PROFILE")]
        game: Option<String>,
    },
    /// Stop reading the game.
    Stop,
    /// The windows that could be read, the most likely games first.
    Targets,
    /// How things are: what is read, who speaks, what stands in the way.
    Status {
        /// Go on until Ctrl+C, and print every line that is said.
        #[arg(long)]
        follow: bool,
    },
    /// Be quiet.
    Pause,
    /// Speak again, from where it stopped.
    Resume,
    /// Skip the rest of the line.
    Skip,
    /// Say the last line again.
    Repeat,
    /// Describe the picture. Needs an assistant in the settings.
    Describe,
    /// The pace, 1 being usual. It counts at once, in the middle of a word.
    Pace {
        /// From 0.5 to 3. Without it, the present one is shown.
        #[arg(value_parser = pace)]
        pace: Option<f32>,
    },
    /// How loud.
    Volume {
        /// From 0 to 1, or in percent. Without it, the present one is shown.
        #[arg(value_parser = volume)]
        volume: Option<f32>,
    },
    /// Where the text box and the name plate are.
    #[command(subcommand)]
    Areas(Areas),
    /// The profiles of your games.
    #[command(subcommand)]
    Game(Game),
    /// Find out who is in a game and how they sound. Asks the Visual Novel Database and Steam.
    Research(Research),
    /// Everybody in the game, and their voices.
    Cast {
        /// The profile, if it is not the one of the game that is being read.
        #[arg(long, value_name = "PROFILE")]
        game: Option<String>,
    },
    /// Hear or change the voice of somebody.
    Voice(Voice),
    /// What is known about somebody, and how. Whatever you say about them counts more than what was looked up.
    Person(Person),
    /// How words are pronounced in this game: `locutura words Siobhan shiv-AWN`.
    Words(Words),
    /// The engines that can speak.
    Engines,
    /// The voices of an engine.
    Voices {
        /// The engine. Without it, the one that speaks now.
        engine: Option<String>,
    },
    /// Say something.
    Say {
        /// The words.
        text: String,
        /// The voice. `locutura voices` lists them.
        #[arg(long)]
        voice: Option<String>,
        /// Its engine.
        #[arg(long)]
        engine: Option<String>,
    },
    /// What can be fetched, from whom, how large it is and what it is for.
    Downloads,
    /// Fetch what is needed for reading, or what is named. Goes on where it stopped.
    Fetch {
        /// Their names in `locutura downloads`.
        ids: Vec<String>,
    },
    /// Delete something that was fetched, or stop fetching it.
    Discard {
        /// Its name in `locutura downloads`.
        id: String,
    },
    /// Show the settings, show one, or change one: `locutura settings reading.press_next true`.
    Settings {
        /// Its name, as this command lists it.
        key: Option<String>,
        /// The new value.
        value: Option<String>,
    },
    /// The key of your assistant, kept in the credential store of the system.
    #[command(subcommand)]
    Key(Key),
    /// The loudspeakers that there are.
    Devices,
    /// Everybody on the internet whom Locutura might ever contact, and when.
    Hosts,
    /// Run the reader itself. The other commands start it when they need it.
    Service {
        /// Play nothing, but take as long as playing would: for machines without a sound card.
        #[arg(long)]
        silent: bool,
    },
    /// Play a made-up game to the reader, and measure how it does. Takes two to four minutes, needs no
    /// screen, and makes no sound.
    Bench(Bench),
    /// End the reader.
    Quit,
    /// Delete everything that Locutura has stored. Says first what that is, and asks.
    Uninstall {
        /// Keep the profiles of your games.
        #[arg(long)]
        keep_profiles: bool,
        /// Do not ask.
        #[arg(long)]
        yes: bool,
        /// Leave the window alone: it is the one that asks.
        #[arg(long, hide = true)]
        asked_by_window: bool,
    },
}

#[derive(Debug, Args)]
pub struct Bench {
    /// The engine. Without it, the best one that can speak.
    #[arg(long)]
    pub engine: Option<String>,
    /// Read with the small network.
    #[arg(long)]
    pub light: bool,
    /// Let the game go on by itself, that many milliseconds after each line. Otherwise somebody listens first.
    #[arg(long, value_name = "MS")]
    pub auto: Option<u64>,
    /// Let the picture behind the text move.
    #[arg(long)]
    pub moving: bool,
}

#[derive(Debug, Subcommand)]
pub enum Areas {
    /// Look for them. The game should show a line of dialogue.
    Find {
        /// Read there from now on, without asking.
        #[arg(long)]
        r#use: bool,
    },
    /// Where they are now.
    Show,
    /// Read there from now on.
    Set {
        #[command(flatten)]
        places: Places,
        /// This game shows no names, or none in a fixed place.
        #[arg(long, conflicts_with = "name")]
        no_name: bool,
    },
    /// What would be read there at this moment. Changes nothing.
    Try(Places),
    /// Save a picture of the game, to measure on it.
    Picture {
        /// A PNG file. It is replaced if it is there.
        file: PathBuf,
    },
}

/// Places in the picture of the game, in fractions of its width and height, so that they fit every resolution.
#[derive(Debug, Args)]
pub struct Places {
    /// The text box: left, top, width, height, such as `0.1,0.72,0.8,0.25`.
    #[arg(long, value_name = "L,T,W,H", value_parser = area)]
    pub text: Option<Area>,
    /// The name plate, likewise.
    #[arg(long, value_name = "L,T,W,H", value_parser = area)]
    pub name: Option<Area>,
}

#[derive(Debug, Subcommand)]
pub enum Game {
    /// All of them.
    List,
    /// One of them, as its file says it.
    Show {
        /// Its name in `locutura game list`. Without it, that of the game that is being read.
        id: Option<String>,
    },
    /// Change one in your editor (the variable EDITOR).
    Edit {
        /// Its name in `locutura game list`. Without it, that of the game that is being read.
        id: Option<String>,
    },
    /// Delete one.
    Delete {
        /// Its name in `locutura game list`.
        id: String,
    },
    /// Take over a profile that somebody else has made.
    Import {
        /// Its file.
        file: PathBuf,
    },
    /// Copy one to a file, to pass it on. It contains nothing about you.
    Export {
        /// Its name in `locutura game list`.
        id: String,
        /// The file. It is replaced if it is there.
        file: PathBuf,
    },
}

#[derive(Debug, Args)]
pub struct Research {
    /// The title of the game, or a part of it.
    pub title: String,
    /// Which of the games that were found. Without it, they are listed.
    #[arg(long, value_name = "KEY")]
    pub take: Option<String>,
    /// The profile to add to. Without it, that of the game that is being read, or a new one.
    #[arg(long, value_name = "PROFILE")]
    pub game: Option<String>,
    /// Print a question instead that you can paste into any chat with a language model.
    #[arg(long, conflicts_with_all = ["take", "answer"])]
    pub question: bool,
    /// Take the answer of such a chat from this file, or from `-`, which is what you type.
    #[arg(long, value_name = "FILE", conflicts_with = "take")]
    pub answer: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct Voice {
    /// The name of the character, or `narrator`.
    pub name: String,
    /// The profile, if it is not the one of the game that is being read.
    #[arg(long, value_name = "PROFILE")]
    pub game: Option<String>,
    #[command(flatten)]
    pub what: What,
}

/// What to do about a voice. Without any of these, it is shown.
#[derive(Debug, Args)]
#[group(multiple = false)]
#[expect(clippy::struct_excessive_bools, reason = "only one of them can be given")]
pub struct What {
    /// Hear it.
    #[arg(long)]
    pub hear: bool,
    /// Another one that suits as well.
    #[arg(long)]
    pub next: bool,
    /// A woman's or a girl's.
    #[arg(long)]
    pub woman: bool,
    /// A man's or a boy's.
    #[arg(long)]
    pub man: bool,
    /// A younger one.
    #[arg(long)]
    pub younger: bool,
    /// An older one.
    #[arg(long)]
    pub older: bool,
    /// This one. `locutura voices` lists them.
    #[arg(long, value_name = "VOICE")]
    pub set: Option<String>,
    /// Keep this voice, whatever becomes known about them.
    #[arg(long)]
    pub keep: bool,
    /// Let it change again when more becomes known.
    #[arg(long)]
    pub free: bool,
    /// Move the pitch, in semitones from -12 to 12. 0 is the voice as it is; more than 3 sounds strange.
    #[arg(long, value_name = "SEMITONES", allow_hyphen_values = true, value_parser = pitch)]
    pub pitch: Option<f32>,
    /// The pace of this voice alone, from 0.5 to 2. 1 is the voice as it is.
    #[arg(long, value_name = "PACE", value_parser = pace)]
    pub pace: Option<f32>,
}

#[derive(Debug, Args)]
pub struct Person {
    /// The name of the character, or `narrator`.
    pub name: String,
    /// The profile, if it is not the one of the game that is being read.
    #[arg(long, value_name = "PROFILE")]
    pub game: Option<String>,
    #[command(flatten)]
    pub what: About,
}

/// What to change about somebody. Without any of these, it is shown what is known.
#[derive(Debug, Args)]
#[group(multiple = false)]
pub struct About {
    /// Whom they sound like.
    #[arg(long, value_enum)]
    pub gender: Option<Sounds>,
    /// How old they sound.
    #[arg(long, value_enum)]
    pub age: Option<Age>,
    /// The other names that the game uses for them, with commas between them. `""` for none.
    #[arg(long, value_name = "NAMES")]
    pub also: Option<String>,
    /// One more word on how they speak, such as `shy`.
    #[arg(long, value_name = "WORDS")]
    pub manner: Option<String>,
    /// One word less.
    #[arg(long, value_name = "WORDS")]
    pub not_manner: Option<String>,
    /// They tell the story. For `narrator`: nobody of the cast does.
    #[arg(long)]
    pub tells_the_story: bool,
    /// They are not in this game.
    #[arg(long)]
    pub remove: bool,
}

/// Whom somebody sounds like.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Sounds {
    /// A woman or a girl.
    Female,
    /// A man or a boy.
    Male,
    /// Either.
    Unknown,
}

/// How old somebody sounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Age {
    /// A child.
    Child,
    /// A teenager.
    Teen,
    /// Young.
    Young,
    /// Middle-aged.
    Middle,
    /// Old.
    Old,
}

#[derive(Debug, Args)]
pub struct Words {
    /// The word, as the game writes it. Without it, all of them are listed.
    pub word: Option<String>,
    /// How it is said, written as it sounds. Without it, that is shown.
    pub sounds: Option<String>,
    /// Hear it, in the voice of the narrator. Changes nothing.
    #[arg(long, requires = "word")]
    pub hear: bool,
    /// Read the word as it stands again.
    #[arg(long, requires = "word", conflicts_with_all = ["hear", "sounds"])]
    pub forget: bool,
    /// The profile, if it is not the one of the game that is being read.
    #[arg(long, value_name = "PROFILE")]
    pub game: Option<String>,
}

#[derive(Debug, Subcommand)]
pub enum Key {
    /// Whether there is one. It is never shown.
    Show,
    /// Keep one. It is read from what you type and not from the command, which would be remembered by the shell.
    Set,
    /// Delete it.
    Forget,
}

fn area(text: &str) -> Result<Area, String> {
    let numbers: Result<Vec<f32>, _> = text.split(',').map(|number| number.trim().parse()).collect();
    match numbers.as_deref() {
        Ok(&[left, top, width, height]) => {
            Area::new(left, top, width, height).map_err(|error| error.to_string())
        }
        _ => Err("four numbers from 0 to 1 are needed, such as 0.1,0.72,0.8,0.25".to_owned()),
    }
}

/// Clap would say "invalid float literal".
fn pace(text: &str) -> Result<f32, String> {
    text.trim().parse().map_err(|_| "that is no number. 1 is usual, 1.3 is a good deal faster".to_owned())
}

fn pitch(text: &str) -> Result<f32, String> {
    text.trim().parse().map_err(|_| "that is no number. 0 is the voice as it is, -2 is lower".to_owned())
}

/// 80, 80% and 0.8 are the same. Nobody wants one part in a hundred, so 1 is all of it.
fn volume(text: &str) -> Result<f32, String> {
    let (number, is_percent) =
        text.trim().strip_suffix('%').map_or((text.trim(), false), |number| (number.trim(), true));
    let number: f32 =
        number.parse().map_err(|_| "that is no number. 0 is silent, 100 is as loud as it goes")?;
    Ok(if is_percent || number > 1.0 { number / 100.0 } else { number })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use clap::CommandFactory as _;

    use super::*;

    #[test]
    fn everything_that_can_be_typed_makes_sense() {
        Arguments::command().debug_assert();
    }

    /// Whoever reads "`locutura …`" somewhere will type it.
    #[test]
    fn every_command_that_is_written_down_exists() {
        fn files(folder: &Path, into: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    files(&path, into);
                } else if ["md", "rs", "qml", "txt"]
                    .iter()
                    .any(|kind| path.extension() == Some(kind.as_ref()))
                {
                    into.push(path);
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut there_are = vec![root.join("README.md")];
        for folder in [
            "docs",
            "packaging",
            "crates/window/src",
            "crates/window/qml",
            "crates/reader/src",
            "crates/cli/src",
        ] {
            files(&root.join(folder), &mut there_are);
        }
        let known = Arguments::command();
        let mut seen = 0;
        for file in there_are {
            let text = std::fs::read_to_string(&file).unwrap();
            for quoted in ["`locutura ", "“locutura ", "\"locutura ", "\"./locutura "] {
                for (place, _) in text.match_indices(quoted) {
                    let rest = &text[place + quoted.len()..];
                    let word: String = rest.chars().take_while(char::is_ascii_lowercase).collect();
                    // Not "`locutura --help`", and nothing that stands for a command.
                    if word.is_empty() || rest[word.len()..].starts_with(|next: char| next.is_alphanumeric())
                    {
                        continue;
                    }
                    seen += 1;
                    assert!(
                        known.find_subcommand(&word).is_some(),
                        "“locutura {word}” in {}",
                        file.display()
                    );
                }
            }
        }
        assert!(seen > 30, "only {seen} commands were found");
    }

    #[test]
    fn an_area_is_four_numbers() {
        assert_eq!(area("0.1, 0.7,0.8,0.2").unwrap().top(), 0.7);
        assert!(area("0.1,0.7,0.8").is_err());
        assert!(area("0.1,0.7,0,0.2").is_err());
        assert!(area("left").is_err());
    }

    #[test]
    fn a_volume_is_a_part_or_a_percentage() {
        for (text, loud) in [("80", 0.8), ("80%", 0.8), ("0.8", 0.8), ("1", 1.0), ("0", 0.0), ("1 %", 0.01)] {
            assert_eq!(volume(text), Ok(loud), "{text}");
        }
        assert!(volume("loud").unwrap_err().contains("no number"));
        assert!(pace("fast").unwrap_err().contains("no number"));
    }
}
