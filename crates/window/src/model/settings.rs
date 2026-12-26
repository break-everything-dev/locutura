//! The page *Settings*. Every setting is an item with a title, and a sentence where the title does not
//! say it all. An item's key is its path in [`Settings`]; a test sees to it that none is forgotten.

use locutura_core::{LETTERS, PACES, Settings, explain};
use locutura_protocol::Request;
use serde::Serialize;
use serde_json::Value;

use super::engines::BEST;
use super::known::Known;
use super::now::ON_NEXT;
use super::words::{Choice, per_cent, times};

/// What the page shows.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct View {
    /// What belongs together.
    pub groups: Vec<Group>,
    /// Whom the reader might contact, for the group about the internet.
    pub hosts: Vec<Contact>,
    /// Whether a key for the assistant is kept.
    pub has_key: bool,
    /// The last line: which version this is, and whom to thank.
    pub about: &'static str,
}

const ABOUT: &str = concat!(
    "Locutura ",
    env!("CARGO_PKG_VERSION"),
    ", under the MIT licence. Set in Atkinson Hyperlegible Next and Grenze, with symbols from Lucide."
);

/// Settings that belong together.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    /// Its name, so that a page can open at it.
    pub key: &'static str,
    /// Its title.
    pub title: &'static str,
    /// A sentence on all of it, if one is needed.
    pub note: &'static str,
    /// The settings.
    pub items: Vec<Item>,
}

/// Somebody on the internet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Contact {
    /// The name of the host.
    pub key: String,
    /// What for.
    pub purpose: String,
}

/// One setting.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Item {
    /// The path in the settings.
    pub key: &'static str,
    /// `switch`, `slider`, `choice`, `text` or `shortcut`.
    pub kind: &'static str,
    /// What it is.
    pub title: &'static str,
    /// What it does, if the title does not say it.
    pub note: &'static str,
    /// Whether it means anything at the moment.
    pub applies: bool,
    /// Of a switch.
    pub on: bool,
    /// Of a choice, a text or a shortcut.
    pub value: String,
    /// Of a slider.
    pub number: f64,
    /// Of a slider.
    pub from: f64,
    /// Of a slider.
    pub to: f64,
    /// Of a slider.
    pub step: f64,
    /// The number as people write it.
    pub words: String,
    /// Of a choice.
    pub options: Vec<Choice>,
}

/// What the page shows now.
pub fn view(known: &Known) -> View {
    let settings = &known.settings;
    let hosts = known.hosts.iter();
    View {
        groups: vec![
            reading(settings),
            sound(known),
            picture(settings),
            shortcuts(settings),
            look(settings),
            internet(settings),
            assistant(settings),
        ],
        hosts: hosts.map(|host| Contact { key: host.name.clone(), purpose: host.purpose.clone() }).collect(),
        has_key: known.has_key,
        about: ABOUT,
    }
}

fn reading(settings: &Settings) -> Group {
    let reading = &settings.reading;
    let rules = ON_NEXT.map(|(_, key, words)| (key, words));
    let rule = json(&reading.on_next);
    Group {
        key: "reading",
        title: "Reading",
        note: "",
        items: vec![
            choice("reading.on_next", &rule, &rules),
            switch("reading.press_next", reading.press_next),
            slider("reading.press_next_after", f64::from(reading.press_next_after))
                .range(0.0, 3000.0, 100.0)
                .words(format!("{:.1} seconds", f64::from(reading.press_next_after) / 1000.0))
                .applies(reading.press_next),
            switch("reading.catch_up", reading.catch_up),
            slider("reading.fastest", f64::from(reading.fastest))
                .range(1.0, f64::from(*PACES.end()), 0.1)
                .words(times(reading.fastest))
                .applies(reading.catch_up),
            switch("reading.narration", reading.narration),
            switch("reading.names", reading.names),
            switch("reading.choices", reading.choices),
            switch("reading.light", reading.light),
        ],
    }
}

fn sound(known: &Known) -> Group {
    let speech = &known.settings.speech;
    let mut devices = vec![Choice::new("", "The one that the system uses")];
    devices.extend(known.devices.iter().map(|device| Choice::new(device, device)));
    // A loudspeaker that is not plugged in stays chosen, and can be seen to be.
    if let Some(gone) = speech.device.as_ref().filter(|device| !known.devices.contains(device)) {
        devices.push(Choice::new(gone, &format!("{gone} (not connected)")));
    }
    let mut engines = vec![Choice::new(BEST, "The best one that is here")];
    engines.extend(known.engines.iter().map(|engine| Choice::new(&engine.id, &engine.name)));
    Group {
        key: "sound",
        title: "Sound",
        note: "",
        items: vec![
            slider("speech.pace", f64::from(speech.pace))
                .range(f64::from(*PACES.start()), f64::from(*PACES.end()), 0.05)
                .words(times(speech.pace)),
            slider("speech.volume", f64::from(speech.volume))
                .range(0.0, 1.0, 0.05)
                .words(per_cent(speech.volume)),
            Item { options: devices, ..choice("speech.device", speech.device.as_deref().unwrap_or(""), &[]) },
            Item { options: engines, ..choice("speech.engine", &speech.engine, &[]) },
        ],
    }
}

fn picture(settings: &Settings) -> Group {
    let times = [("on_request", "Only when I ask"), ("on_change", "Whenever the scene changes")];
    Group {
        key: "picture",
        title: "Picture",
        note: "What is outside the text box is looked at only while nobody speaks. It never delays a line.",
        items: vec![
            switch("scene.words", settings.scene.words),
            choice("scene.describe", &json(&settings.scene.describe), &times),
        ],
    }
}

fn shortcuts(settings: &Settings) -> Group {
    let keys = &settings.shortcuts;
    let shortcut = |key, value: &String| Item { value: value.clone(), ..item("shortcut", key) };
    Group {
        key: "shortcuts",
        title: "Shortcuts",
        note: "They work while the game has the keyboard. Ctrl is not used, because it skips text in most visual \
               novels.",
        items: vec![
            shortcut("shortcuts.panel", &keys.panel),
            shortcut("shortcuts.pause", &keys.pause),
            shortcut("shortcuts.repeat", &keys.repeat),
            shortcut("shortcuts.skip", &keys.skip),
            shortcut("shortcuts.slower", &keys.slower),
            shortcut("shortcuts.faster", &keys.faster),
            shortcut("shortcuts.describe", &keys.describe),
        ],
    }
}

fn look(settings: &Settings) -> Group {
    let window = &settings.window;
    let themes = [("system", "Like the system"), ("light", "Light"), ("dark", "Dark")];
    Group {
        key: "look",
        title: "Look",
        note: "",
        items: vec![
            choice("window.theme", &json(&window.theme), &themes),
            slider("window.letters", f64::from(window.letters))
                .range(f64::from(*LETTERS.start()), f64::from(*LETTERS.end()), 0.1)
                .words(per_cent(window.letters)),
            switch("window.less_motion", window.less_motion),
        ],
    }
}

fn internet(settings: &Settings) -> Group {
    Group {
        key: "internet",
        title: "Internet",
        note: "What is read to you stays on this computer. Locutura goes online only when you fetch voices, or look a \
               game up, which sends its title. An assistant, if you set one up, also gets pictures of the game. These \
               are all it can talk to:",
        items: vec![switch("offline", settings.offline)],
    }
}

fn assistant(settings: &Settings) -> Group {
    let assistant = &settings.assistant;
    let kinds = [("none", "None"), ("ollama", "Ollama"), ("compatible", "Another server")];
    let kind = json(&assistant.kind);
    let text = |key, value: &String| Item { value: value.clone(), ..item("text", key) };
    let some = kind != "none";
    Group {
        key: "assistant",
        title: "Assistant",
        note: "If you have a language model, it can describe pictures and answer questions about games that no \
               other source knows. Everything else works without one.",
        items: vec![
            choice("assistant.kind", &kind, &kinds),
            text("assistant.address", &assistant.address).applies(some),
            text("assistant.model", &assistant.model).applies(some),
        ],
    }
}

/// What a setting is and does is said in `core`, so that the command line says the same.
fn item(kind: &'static str, key: &'static str) -> Item {
    let (title, note) = explain(key).map_or((key, ""), |explained| (explained.title, explained.note));
    Item { key, kind, title, note, applies: true, ..Item::default() }
}

fn switch(key: &'static str, on: bool) -> Item {
    Item { on, ..item("switch", key) }
}

fn slider(key: &'static str, number: f64) -> Item {
    Item { number, ..item("slider", key) }
}

fn choice(key: &'static str, value: &str, options: &[(&str, &str)]) -> Item {
    let options = options.iter().map(|(key, words)| Choice::new(key, words)).collect();
    Item { value: value.to_owned(), options, ..item("choice", key) }
}

impl Item {
    fn applies(self, applies: bool) -> Self {
        Self { applies, ..self }
    }

    fn range(self, from: f64, to: f64, step: f64) -> Self {
        Self { from, to, step, ..self }
    }

    fn words(self, words: String) -> Self {
        Self { words, ..self }
    }
}

/// The name under which a rule is stored.
fn json(value: &impl Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(name)) => name,
        _ => String::new(),
    }
}

/// The settings with one of them changed, or nothing if there is no such setting or it cannot have this
/// value.
pub fn changed(settings: &Settings, key: &str, value: Value) -> Option<Settings> {
    let mut all = serde_json::to_value(settings).ok()?;
    let place = all.pointer_mut(&format!("/{}", key.replace('.', "/")))?;
    *place = match value {
        // A slider knows only one kind of number.
        Value::Number(number) if place.is_u64() => Value::from(number.as_f64()?.round() as u64),
        // The loudspeaker that the system uses has no name.
        Value::String(name) if key == "speech.device" && name.is_empty() => Value::Null,
        value => value,
    };
    serde_json::from_value(all).ok()
}

/// The request that puts a change into effect. The few things that are moved while a game runs have a
/// shorter way than writing everything.
pub fn request(settings: &Settings, key: &str) -> Request {
    match key {
        "speech.pace" => Request::SetPace { pace: settings.speech.pace },
        "speech.volume" => Request::SetVolume { volume: settings.speech.volume },
        "reading.on_next" => Request::SetOnNext { on_next: settings.reading.on_next },
        _ => Request::SaveSettings { settings: Box::new(settings.clone()) },
    }
}

/// What a shortcut is already used for, if it is.
pub fn used_for(settings: &Settings, shortcut: &str, except: &str) -> Option<&'static str> {
    let items = shortcuts(settings).items;
    items.into_iter().find(|item| item.key != except && item.value == shortcut).map(|item| item.title)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::json;

    use super::*;

    fn leaves(value: &Value, path: &str, into: &mut BTreeSet<String>) {
        match value {
            Value::Object(fields) => {
                for (name, value) in fields {
                    leaves(value, &format!("{path}.{name}"), into);
                }
            }
            _ => drop(into.insert(path.trim_start_matches('.').to_owned())),
        }
    }

    #[test]
    fn every_setting_can_be_changed_in_the_window() {
        let mut there_are = BTreeSet::new();
        leaves(&serde_json::to_value(Settings::default()).unwrap(), "", &mut there_are);
        let groups = view(&Known::default()).groups;
        let shown = groups.iter().flat_map(|group| &group.items).map(|item| item.key.to_owned()).collect();
        assert_eq!(there_are, shown);
    }

    #[test]
    fn every_setting_says_what_it_is() {
        for item in view(&Known::default()).groups.into_iter().flat_map(|group| group.items) {
            assert!(explain(item.key).is_some_and(|explained| explained.title == item.title), "{}", item.key);
        }
    }

    #[test]
    fn whatever_the_page_offers_is_accepted() {
        let settings = Settings::default();
        for item in view(&Known::default()).groups.into_iter().flat_map(|group| group.items) {
            let values = match item.kind {
                "switch" => vec![json!(!item.on)],
                "slider" => vec![json!(item.from), json!(item.to), json!(item.from + item.step)],
                "choice" => item.options.iter().map(|option| json!(option.key)).collect(),
                _ => vec![json!("Shift+F9")],
            };
            for value in values {
                assert!(changed(&settings, item.key, value.clone()).is_some(), "{} = {value}", item.key);
            }
        }
    }

    #[test]
    fn what_makes_no_sense_changes_nothing() {
        let settings = Settings::default();
        assert_eq!(changed(&settings, "reading.on_next", json!("sing")), None);
        assert_eq!(changed(&settings, "reading.colour", json!(true)), None);
    }

    #[test]
    fn pace_and_volume_take_the_short_way() {
        let settings = changed(&Settings::default(), "speech.pace", json!(1.5)).unwrap();
        assert_eq!(request(&settings, "speech.pace"), Request::SetPace { pace: 1.5 });
        assert!(matches!(request(&settings, "offline"), Request::SaveSettings { .. }));
    }

    #[test]
    fn a_loudspeaker_that_was_unplugged_is_still_named() {
        let mut known = Known { devices: vec!["Headphones".into()], ..Known::default() };
        known.settings.speech.device = Some("Old speaker".into());
        let sound = sound(&known);
        let options = &sound.items.iter().find(|item| item.key == "speech.device").unwrap().options;
        assert_eq!(options.last().unwrap().words, "Old speaker (not connected)");
    }

    #[test]
    fn a_shortcut_is_used_once() {
        let settings = Settings::default();
        assert_eq!(used_for(&settings, "Shift+F2", "shortcuts.skip"), Some("Pause, or go on"));
        assert_eq!(used_for(&settings, "Shift+F2", "shortcuts.pause"), None);
    }
}
