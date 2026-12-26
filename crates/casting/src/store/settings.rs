use std::{io, path::PathBuf};

use locutura_core::{AssistantKind, LETTERS, PACES, Settings};
use toml_edit::DocumentMut;

use super::{StoreError, files, layout, limits::LONGEST_NAME};
use crate::{research::Address, text::list};

/// Kilobytes. A page of comments fits as well.
const LARGEST_FILE: u64 = 256;
/// Milliseconds. Whoever waits longer will think that nothing happens.
const LONGEST_PAUSE: u32 = 60_000;

/// The settings on the disk.
#[derive(Debug, Clone)]
pub struct SettingsFile {
    file: PathBuf,
}

/// Settings that can be used, whatever the file says.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LoadedSettings {
    /// What the file says, and what is usual where it says nothing or nonsense.
    pub settings: Settings,
    /// What made no sense, as sentences. Empty if all is well.
    pub remarks: Vec<String>,
}

impl SettingsFile {
    /// That file. It need not exist yet.
    pub fn at(file: PathBuf) -> Self {
        Self { file }
    }

    /// The settings. Without a file they are as usual.
    pub fn load(&self) -> Result<LoadedSettings, StoreError> {
        let mut settings: Settings = match self.text()? {
            Some(text) => super::parse(&text, &self.file)?,
            None => Settings::default(),
        };
        let remarks = mend(&mut settings);
        Ok(LoadedSettings { settings, remarks })
    }

    /// Keeps the settings, unless they make no sense or the file has a mistake that somebody has to look
    /// at first. Comments in the file stay.
    pub fn save(&self, settings: &Settings) -> Result<(), StoreError> {
        let remarks = mend(&mut settings.clone());
        if !remarks.is_empty() {
            return Err(StoreError::Nonsense(remarks.join(" ")));
        }
        self.load()?;
        let before = self.text()?.and_then(|text| text.parse::<DocumentMut>().ok());
        let text =
            layout::of_settings(settings, before).map_err(|why| StoreError::Nonsense(why.to_string()))?;
        files::replace(&self.file, &text)
    }

    fn text(&self) -> Result<Option<String>, StoreError> {
        match files::read(&self.file, LARGEST_FILE) {
            Ok(text) => Ok(Some(text)),
            Err(StoreError::Disk { why, .. }) if why.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(other) => Err(other),
        }
    }
}

/// Puts what is usual in place of what makes no sense, and says so.
fn mend(settings: &mut Settings) -> Vec<String> {
    let usual = Settings::default();
    let mut remarks = Vec::new();
    let (reading, speech, window) = (&mut settings.reading, &mut settings.speech, &mut settings.window);
    for (what, value, allowed, usual) in [
        ("pace", &mut speech.pace, PACES, usual.speech.pace),
        ("volume", &mut speech.volume, 0.0..=1.0, usual.speech.volume),
        ("fastest pace for catching up", &mut reading.fastest, 1.0..=*PACES.end(), usual.reading.fastest),
        ("size of the letters", &mut window.letters, LETTERS, usual.window.letters),
    ] {
        if !allowed.contains(value) {
            let (least, most) = allowed.into_inner();
            remarks.push(format!("The {what} is {value}, but has to lie between {least} and {most}."));
            *value = usual;
        }
    }
    if reading.press_next_after > LONGEST_PAUSE {
        let pause = reading.press_next_after;
        remarks.push(format!("The pause before pressing “next” is {pause} ms, but at most {LONGEST_PAUSE}."));
        reading.press_next_after = usual.reading.press_next_after;
    }
    if speech.engine.trim().is_empty() || speech.engine.len() > LONGEST_NAME {
        remarks.push("The engine has no name. Use ‘auto’ for the best one that there is.".to_owned());
        speech.engine = usual.speech.engine;
    }
    let assistant = &mut settings.assistant;
    if assistant.kind != AssistantKind::None && assistant.address.parse::<Address>().is_err() {
        remarks.push(format!(
            "‘{}’ is not the address of an assistant. It has to look like {}.",
            assistant.address, usual.assistant.address
        ));
        assistant.address = usual.assistant.address;
    }
    remarks.extend(twice(settings));
    remarks
}

/// Switches every shortcut off that another one has before it.
fn twice(settings: &mut Settings) -> Vec<String> {
    let keys = &mut settings.shortcuts;
    let shortcuts = [
        ("the panel", &mut keys.panel),
        ("pause", &mut keys.pause),
        ("repeat", &mut keys.repeat),
        ("skip", &mut keys.skip),
        ("slower", &mut keys.slower),
        ("faster", &mut keys.faster),
        ("describe", &mut keys.describe),
    ];
    let mut seen: Vec<(String, &str)> = Vec::new();
    let mut remarks = Vec::new();
    for (what, shortcut) in shortcuts {
        let plain: String = shortcut.to_lowercase().split_whitespace().collect();
        if plain.is_empty() {
            continue;
        }
        if let Some((_, other)) = seen.iter().find(|(known, _)| *known == plain) {
            remarks.push(format!("The shortcut {shortcut} cannot stand for {}.", list(&[*other, what])));
            shortcut.clear();
        } else {
            seen.push((plain, what));
        }
    }
    remarks
}
