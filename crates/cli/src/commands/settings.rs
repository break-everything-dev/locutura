//! Settings by name, and the key of the assistant.

use std::io::{self, IsTerminal as _};

use locutura_core::Settings;
use locutura_protocol::{Answer, Request};
use serde_json::Value;

use super::{Done, NONSENSE, Session, print_json, say};
use crate::arguments::Key;
use crate::client::Trouble;
use crate::show;

impl Session {
    fn all_settings(&mut self) -> Result<Value, Trouble> {
        match self.client.ask(Request::Settings)? {
            Answer::Settings { settings } => {
                serde_json::to_value(settings).map_err(|error| error.to_string().into())
            }
            _ => Err(NONSENSE.into()),
        }
    }

    pub(super) fn settings(&mut self) -> Done {
        let settings = self.all_settings()?;
        if self.json { print_json(&settings) } else { say(&show::settings(&settings)) }
    }

    pub(super) fn setting(&mut self, key: &str) -> Done {
        let mut settings = self.all_settings()?;
        let value = place(&mut settings, key)?;
        if self.json { print_json(value) } else { say(&show::setting(key, value)) }
    }

    pub(super) fn set(&mut self, key: &str, text: &str) -> Done {
        let mut settings = self.all_settings()?;
        let before = place(&mut settings, key)?;
        let old = before.clone();
        // What looks like a number may be a name, as in `speech.device`.
        *before = match (&*before, serde_json::from_str(text)) {
            // The loudspeaker that the system uses has no name.
            _ if key == "speech.device" && text.is_empty() => Value::Null,
            (Value::String(_), _) | (_, Err(_)) => Value::String(text.to_owned()),
            (_, Ok(value)) => value,
        };
        let settings: Settings = serde_json::from_value(settings).map_err(|error| {
            format!("“{text}” does not fit there. {}", what_fits(key, &old, &error.to_string()))
        })?;
        self.tell(Request::SaveSettings { settings: Box::new(settings) })
    }

    pub(super) fn key(&mut self, key: &Key) -> Done {
        match key {
            Key::Show => self.show(Request::HasKey),
            Key::Forget => self.tell(Request::SaveKey { key: None }),
            Key::Set => {
                let key = if io::stdin().is_terminal() {
                    // Whoever looks over the player's shoulder, or at a recording, sees nothing.
                    rpassword::prompt_password("The key (nothing appears while you type): ")
                } else {
                    let mut line = String::new();
                    io::stdin().read_line(&mut line).map(|_| line)
                };
                let key = key.map_err(|error| error.to_string())?.trim().to_owned();
                self.tell(Request::SaveKey { key: Some(key) })
            }
        }
    }
}

/// What can be said there, in words for people.
fn what_fits(key: &str, before: &Value, error: &str) -> String {
    match before {
        Value::Bool(_) => format!("“{key}” is `true` or `false`."),
        Value::Number(_) => format!("“{key}” is a number, such as {}.", show::value(before)),
        _ => match error.split_once("expected one of ").or_else(|| error.split_once("expected ")) {
            Some((_, choices)) if choices.contains('`') => format!("“{key}” is one of these: {choices}."),
            _ => format!("“{key}” is now {}.", show::value(before)),
        },
    }
}

/// The setting of that name, such as `speech.pace`.
fn place<'a>(settings: &'a mut Value, key: &str) -> Result<&'a mut Value, Trouble> {
    let mut here = Some(settings);
    for part in key.split('.') {
        here = here.and_then(|value| value.get_mut(part));
    }
    here.filter(|value| !value.is_object())
        .ok_or_else(|| format!("There is no setting “{key}”. `locutura settings` lists them.").into())
}

#[cfg(test)]
mod tests {
    use locutura_core::EXPLAINED;

    use super::*;

    #[test]
    fn whoever_mistypes_a_setting_is_told_what_fits() {
        let settings = serde_json::to_value(Settings::default()).unwrap();
        let try_out = |group: &str, name: &str, value: &str| {
            let mut wrong = settings.clone();
            let before = wrong[group][name].clone();
            wrong[group][name] = value.into();
            let error = serde_json::from_value::<Settings>(wrong).unwrap_err().to_string();
            what_fits(&format!("{group}.{name}"), &before, &error)
        };
        assert_eq!(try_out("reading", "press_next", "ja"), "“reading.press_next” is `true` or `false`.");
        assert_eq!(
            try_out("reading", "on_next", "halt"),
            "“reading.on_next” is one of these: `stop`, `finish_sentence`, `finish_all`."
        );
        assert_eq!(try_out("speech", "pace", "fast"), "“speech.pace” is a number, such as 1.");
    }

    #[test]
    fn every_setting_is_explained() {
        fn names(value: &Value, path: &str, into: &mut Vec<String>) {
            match value {
                Value::Object(fields) => {
                    for (name, value) in fields {
                        names(value, &format!("{path}.{name}"), into);
                    }
                }
                _ => into.push(path.trim_start_matches('.').to_owned()),
            }
        }
        let (mut there_are, settings) = (Vec::new(), serde_json::to_value(Settings::default()).unwrap());
        names(&settings, "", &mut there_are);
        let mut explained: Vec<_> = EXPLAINED.iter().map(|explained| explained.key.to_owned()).collect();
        there_are.sort();
        explained.sort();
        assert_eq!(there_are, explained);
        assert!(
            EXPLAINED.iter().all(|explained| !explained.title.is_empty() && !explained.values.is_empty())
        );
    }

    #[test]
    fn settings_are_found_by_name() {
        let mut settings = serde_json::to_value(Settings::default()).unwrap();
        assert_eq!(place(&mut settings, "speech.engine").unwrap(), "auto");
        assert_eq!(place(&mut settings, "offline").unwrap(), false);
        for wrong in ["speech", "speech.speed", "", "speech.engine.x"] {
            assert!(place(&mut settings, wrong).is_err(), "{wrong}");
        }
    }
}
