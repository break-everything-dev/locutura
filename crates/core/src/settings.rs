use std::net::IpAddr;

use serde::{Deserialize, Serialize};

/// What the player can decide. The window and the command line offer all of it.
///
/// Every field has a default, so a file with one line in it is complete, and a file from a newer
/// version does not frighten an older one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Contact nobody outside this computer, whatever is asked for. An assistant on it may still be asked.
    pub offline: bool,
    /// What is read, and what happens when the player goes on.
    pub reading: Reading,
    /// How it sounds.
    pub speech: Speech,
    /// The second pass, over the whole picture.
    pub scene: Scene,
    /// A language model that helps out, if the player has one.
    pub assistant: Assistant,
    /// What can be done while the game has the keyboard.
    pub shortcuts: Shortcuts,
    /// How the window looks.
    pub window: WindowSettings,
}

/// What is read, and what happens when the player goes on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reading {
    /// What happens to a line that is still being spoken when the next one appears.
    pub on_next: OnNext,
    /// Speak faster while lines are waiting, up to `fastest`.
    pub catch_up: bool,
    /// The fastest pace that catching up may reach.
    pub fastest: f32,
    /// Press "next" for the player when a line has been spoken.
    pub press_next: bool,
    /// The pause before that, in milliseconds.
    pub press_next_after: u32,
    /// Read the telling of the story, not only what people say.
    pub narration: bool,
    /// Say who speaks before what they say.
    pub names: bool,
    /// Read the options when there is something to choose.
    pub choices: bool,
    /// Read with a smaller network, for weak computers: a fifth of the load, and more mistakes. It knows no
    /// Japanese.
    pub light: bool,
}

/// What happens to a line that is still being spoken when the next one appears.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnNext {
    /// Stop at once: whoever clicks has read it.
    #[default]
    Stop,
    /// Say the sentence to its end.
    FinishSentence,
    /// Say everything, and the next line after it. For games that go on by themselves.
    FinishAll,
}

/// How it sounds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Speech {
    /// The engine, or `auto` for the best one that is there.
    pub engine: String,
    /// The pace of everybody, 1 being usual. Works at once, in the middle of a word.
    pub pace: f32,
    /// How loud, from 0 to 1.
    pub volume: f32,
    /// The device that plays it, or nothing for the one that the system uses.
    pub device: Option<String>,
}

/// The second pass, over the whole picture. It never delays the text box.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    /// Read words on the picture outside the text box: sounds, places, chapter titles.
    pub words: bool,
    /// When to describe the picture.
    pub describe: Describe,
}

/// When the picture is described.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Describe {
    /// Only when the player asks for it.
    #[default]
    OnRequest,
    /// Whenever the scene changes, as soon as nobody is speaking.
    OnChange,
}

/// A language model of the player's choice. It describes pictures and answers questions about games
/// that no other source knows. Locutura works without one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Assistant {
    /// How to talk to it.
    pub kind: AssistantKind,
    /// The address of its server.
    pub address: String,
    /// The name of the model there.
    pub model: String,
}

/// How to talk to a language model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssistantKind {
    /// There is none.
    #[default]
    None,
    /// Ollama, on this computer or another one of the player's.
    Ollama,
    /// Any server that speaks the language of `OpenAI`'s interface. If it wants a key, that is kept in the
    /// credential store of the system and never in the settings.
    Compatible,
}

/// Shortcuts, written like `Shift+F1`. An empty one is switched off.
///
/// Control is not used on purpose: held down, it skips text in most visual novels. Alt opens the menu
/// of many a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shortcuts {
    /// Show or hide the panel over the game.
    pub panel: String,
    /// Be quiet, or go on.
    pub pause: String,
    /// Say the last line again.
    pub repeat: String,
    /// Skip the rest of the line.
    pub skip: String,
    /// Speak more slowly.
    pub slower: String,
    /// Speak faster.
    pub faster: String,
    /// Describe the picture.
    pub describe: String,
}

/// How the window looks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSettings {
    /// Light or dark.
    pub theme: Theme,
    /// How large the letters are, 1 being usual. It counts for the panel over the game as well, which is
    /// often read from further away.
    pub letters: f32,
    /// Keep the movements of the window to a minimum.
    pub less_motion: bool,
}

/// Light or dark.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Whatever the system says.
    #[default]
    System,
    /// Light.
    Light,
    /// Dark.
    Dark,
}

impl Settings {
    /// Whether there is an assistant that may be asked: any at all, or only one on this computer if the player wants
    /// to stay offline.
    pub fn may_ask_assistant(&self) -> bool {
        self.assistant.kind != AssistantKind::None && (!self.offline || self.assistant.is_on_this_computer())
    }
}

impl Assistant {
    /// Whether its server runs on this computer, so that nothing that is said to it leaves the computer. In doubt,
    /// it does not.
    pub fn is_on_this_computer(&self) -> bool {
        let Some((_, rest)) = self.address.split_once("://") else { return false };
        let server = rest.split(['/', '?', '#', '\\']).next().unwrap_or_default().to_ascii_lowercase();
        // Whatever stands before an "@" is not the server.
        if server.contains('@') {
            return false;
        }
        let host = match server.strip_prefix('[') {
            Some(rest) => rest.split(']').next().unwrap_or_default(),
            None => server.split(':').next().unwrap_or_default(),
        };
        host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
    }
}

impl Default for Reading {
    fn default() -> Self {
        Self {
            on_next: OnNext::Stop,
            catch_up: true,
            fastest: 1.6,
            press_next: false,
            press_next_after: 600,
            narration: true,
            names: false,
            choices: true,
            light: false,
        }
    }
}

impl Default for Speech {
    fn default() -> Self {
        Self { engine: "auto".to_owned(), pace: 1.0, volume: 0.9, device: None }
    }
}

impl Default for Scene {
    fn default() -> Self {
        Self { words: true, describe: Describe::OnRequest }
    }
}

impl Default for Assistant {
    fn default() -> Self {
        Self { kind: AssistantKind::None, address: "http://localhost:11434".to_owned(), model: String::new() }
    }
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self { theme: Theme::System, letters: 1.0, less_motion: false }
    }
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            panel: "Shift+F1".to_owned(),
            pause: "Shift+F2".to_owned(),
            repeat: "Shift+F3".to_owned(),
            skip: "Shift+F4".to_owned(),
            slower: "Shift+F6".to_owned(),
            faster: "Shift+F7".to_owned(),
            describe: "Shift+F8".to_owned(),
        }
    }
}

/// The slowest and the fastest pace that can be set.
pub const PACES: std::ops::RangeInclusive<f32> = 0.5..=3.0;

/// The smallest and the largest letters of the window.
pub const LETTERS: std::ops::RangeInclusive<f32> = 1.0..=2.0;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staying_offline_leaves_an_assistant_on_this_computer() {
        let ask = |offline, address: &str| {
            let assistant =
                Assistant { kind: AssistantKind::Ollama, address: address.to_owned(), model: String::new() };
            Settings { offline, assistant, ..Settings::default() }.may_ask_assistant()
        };
        for here in ["http://localhost:11434", "http://127.0.0.1/v1", "http://[::1]:8080", "http://LOCALHOST"]
        {
            assert!(ask(true, here), "{here}");
        }
        for elsewhere in [
            "https://models.example",
            "http://192.168.0.5:11434",
            "http://localhost.models.example",
            "http://127.0.0.1.models.example",
            "http://localhost:1@models.example",
            "http://models.example/localhost",
            "http://workshop",
            "localhost",
            "",
        ] {
            assert!(!ask(true, elsewhere) && ask(false, elsewhere), "{elsewhere}");
        }
        assert!(!Settings::default().may_ask_assistant(), "there is none");
    }
}
