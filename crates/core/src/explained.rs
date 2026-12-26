//! What each setting is and does, in words for players. The window and the command line both say it like this.

/// A setting in words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Explained {
    /// Its path in [`Settings`](crate::Settings), such as `speech.pace`.
    pub key: &'static str,
    /// What it is.
    pub title: &'static str,
    /// What it does, if the title does not say it all.
    pub note: &'static str,
    /// What it can be, for those who type it.
    pub values: &'static str,
}

const fn explained(
    key: &'static str,
    title: &'static str,
    note: &'static str,
    values: &'static str,
) -> Explained {
    Explained { key, title, note, values }
}

const SWITCH: &str = "`true` or `false`";
const SHORTCUT: &str = "keys such as `Shift+F1`, or `\"\"` for none";

/// All settings, in the order in which the window shows them.
pub const EXPLAINED: [Explained; 29] = [
    explained(
        "reading.on_next",
        "When I press next",
        "What becomes of a line that is still being spoken when the next one appears.",
        "`stop`, `finish_sentence` or `finish_all`",
    ),
    explained(
        "reading.press_next",
        "Press next for me",
        "Goes on in the game once a line has been spoken. Not needed where the game goes on by itself.",
        SWITCH,
    ),
    explained(
        "reading.press_next_after",
        "Pause before that",
        "How long it waits after a line before it presses next for you.",
        "milliseconds, from 0 to 60000",
    ),
    explained(
        "reading.catch_up",
        "Catch up",
        "Speaks faster while lines are waiting, and slows down again by itself.",
        SWITCH,
    ),
    explained(
        "reading.fastest",
        "But no faster than",
        "The fastest pace that catching up may reach.",
        "a number from 1 to 3; 1 is the usual pace",
    ),
    explained("reading.narration", "Read the narration", "Without it, only what people say is read.", SWITCH),
    explained(
        "reading.names",
        "Say who speaks",
        "Puts the name before each line. For those who cannot see the picture.",
        SWITCH,
    ),
    explained(
        "reading.choices",
        "Read the choices",
        "Reads the options one after the other when the game wants a decision.",
        SWITCH,
    ),
    explained(
        "reading.light",
        "Read with less effort",
        "For weak computers: a fifth of the load, but more mistakes, and no Japanese.",
        SWITCH,
    ),
    explained(
        "speech.pace",
        "Pace",
        "Counts at once, in the middle of a word. The voices keep their pitch.",
        "a number from 0.5 to 3; 1 is the usual pace",
    ),
    explained("speech.volume", "Volume", "", "a number from 0 to 1"),
    explained(
        "speech.device",
        "Loudspeaker",
        "",
        "a name that `locutura devices` lists, or `\"\"` for the one that the system uses",
    ),
    explained(
        "speech.engine",
        "Who speaks",
        "The engine that makes the voices.",
        "a name that `locutura engines` lists, or `auto` for the best one that is here",
    ),
    explained(
        "scene.words",
        "Read words on the picture",
        "Sounds such as “CRASH”, places, titles of chapters.",
        SWITCH,
    ),
    explained(
        "scene.describe",
        "Describe the picture",
        "Only when you ask, or whenever the scene changes. Needs an assistant that can see pictures.",
        "`on_request` or `on_change`",
    ),
    explained("shortcuts.panel", "Show or hide the panel", "", SHORTCUT),
    explained("shortcuts.pause", "Pause, or go on", "", SHORTCUT),
    explained("shortcuts.repeat", "Say again", "", SHORTCUT),
    explained("shortcuts.skip", "Skip the line", "", SHORTCUT),
    explained("shortcuts.slower", "Slower", "", SHORTCUT),
    explained("shortcuts.faster", "Faster", "", SHORTCUT),
    explained("shortcuts.describe", "Describe the picture", "", SHORTCUT),
    explained("window.theme", "Colours", "", "`system`, `light` or `dark`"),
    explained(
        "window.letters",
        "Size of the letters",
        "In the window and on the panel over the game.",
        "a number from 1 to 2; 1 is the usual size",
    ),
    explained(
        "window.less_motion",
        "Less motion",
        "Things appear at once instead of gliding, and the footlights do not follow the voice.",
        SWITCH,
    ),
    explained(
        "offline",
        "Stay offline",
        "Contacts nobody outside this computer, whatever is pressed. An assistant that runs on this computer still \
         works.",
        SWITCH,
    ),
    explained(
        "assistant.kind",
        "Language model",
        "Another server has to understand the same requests as OpenAI’s; most of them do.",
        "`none`, `ollama`, or `compatible` for another server",
    ),
    explained(
        "assistant.address",
        "Address",
        "Where its server listens. Titles that you look up and pictures of the game are sent there.",
        "such as `http://localhost:11434`",
    ),
    explained(
        "assistant.model",
        "Model",
        "As the server calls it. To describe pictures it has to be one that can see.",
        "a name",
    ),
];

/// What is to be said about the setting with that name.
pub fn explain(key: &str) -> Option<&'static Explained> {
    EXPLAINED.iter().find(|explained| explained.key == key)
}
