//! The settings on the disk.
#![allow(clippy::unwrap_used)] // Everything in here is a test.

use std::{fs, path::PathBuf};

use locutura_casting::{SettingsFile, StoreError};
use locutura_core::{AssistantKind, Settings, Theme};
use tempfile::TempDir;

fn file(text: Option<&str>) -> (TempDir, PathBuf, SettingsFile) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("settings.toml");
    if let Some(text) = text {
        fs::write(&path, text).unwrap();
    }
    (folder, path.clone(), SettingsFile::at(path))
}

#[test]
fn without_a_file_everything_is_as_usual() {
    let (_folder, _, settings) = file(None);
    let loaded = settings.load().unwrap();
    assert_eq!((loaded.settings, loaded.remarks), (Settings::default(), Vec::new()));
}

#[test]
fn settings_come_back_as_they_were_kept() {
    let (_folder, path, file) = file(None);
    let mut settings = Settings::default();
    settings.speech.pace = 1.3;
    settings.speech.device = Some("Headphones".into());
    settings.window.theme = Theme::Dark;
    file.save(&settings).unwrap();
    assert_eq!(file.load().unwrap().settings, settings);
    let text = fs::read_to_string(path).unwrap();
    assert!(text.contains("[speech]\n") && text.contains("pace = 1.3\n"), "{text}");
}

#[test]
fn comments_and_words_from_a_newer_version_stay() {
    let text =
        "# mine\n[speech]\npace = 1.5 # for the evening\ndevice = \"Headphones\"\n\n[holograms]\non = true\n";
    let (_folder, path, file) = file(Some(text));
    let mut settings = file.load().unwrap().settings;
    settings.speech.pace = 1.2;
    settings.speech.device = None;
    file.save(&settings).unwrap();
    let text = fs::read_to_string(path).unwrap();
    for part in ["# mine", "pace = 1.2 # for the evening", "[holograms]\non = true"] {
        assert!(text.contains(part), "{part}\n is missing in\n{text}");
    }
    assert_eq!(file.load().unwrap().settings, settings);
}

#[test]
fn nonsense_is_replaced_and_named() {
    let (_folder, _, file) = file(Some(
        "[speech]\npace = 9\nvolume = -1\n[shortcuts]\npause = \"shift + f1\"\n\
         [assistant]\nkind = \"ollama\"\naddress = \"my computer\"\n",
    ));
    let loaded = file.load().unwrap();
    let usual = Settings::default();
    assert!((loaded.settings.speech.pace - usual.speech.pace).abs() < f32::EPSILON);
    assert_eq!(loaded.settings.assistant.address, usual.assistant.address);
    assert_eq!(loaded.settings.shortcuts.pause, "");
    assert_eq!(
        loaded.remarks,
        [
            "The pace is 9, but has to lie between 0.5 and 3.",
            "The volume is -1, but has to lie between 0 and 1.",
            "‘my computer’ is not the address of an assistant. It has to look like http://localhost:11434.",
            "The shortcut shift + f1 cannot stand for the panel and pause.",
        ]
    );
}

#[test]
fn nonsense_is_not_kept() {
    let (_folder, path, file) = file(None);
    let mut settings = Settings::default();
    settings.speech.pace = f32::NAN;
    assert!(matches!(file.save(&settings), Err(StoreError::Nonsense(_))));
    settings.speech.pace = 1.0;
    settings.assistant.kind = AssistantKind::Compatible;
    settings.assistant.address = "http://me:secret@models.example".into();
    assert!(matches!(file.save(&settings), Err(StoreError::Nonsense(_))));
    assert!(!path.exists());
}

#[test]
fn a_file_with_a_mistake_is_reported_and_left_alone() {
    let text = "[window]\ntheme = \"purple\"\n";
    let (_folder, path, file) = file(Some(text));
    let report = file.load().unwrap_err().to_string();
    assert!(report.contains("Line 2") && report.contains("purple") && report.contains("dark"), "{report}");
    assert!(matches!(file.save(&Settings::default()), Err(StoreError::Broken { .. })));
    assert_eq!(fs::read_to_string(path).unwrap(), text);
}
