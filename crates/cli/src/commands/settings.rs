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
        if self.json { print_json(value) } else { say(&show::value(value)) }
    }

    pub(super) fn set(&mut self, key: &str, text: &str) -> Done {
        let mut settings = self.all_settings()?;
        let before = place(&mut settings, key)?;
        // What looks like a number may be a name, as in `speech.device`.
        *before = match (&*before, serde_json::from_str(text)) {
            (Value::String(_), _) | (_, Err(_)) => Value::String(text.to_owned()),
            (_, Ok(value)) => value,
        };
        let settings: Settings = serde_json::from_value(settings)
            .map_err(|error| format!("“{text}” does not fit there: {error}. See docs/cli.md."))?;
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
    use super::*;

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
