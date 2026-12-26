//! The key of the player's assistant. It is never written to a file of ours and never to a log.

use std::fmt;

use keyring::v1::{Entry, Error};
use thiserror::Error;

/// Where the key is taken from before the system is asked, for computers without a credential store.
const VARIABLE: &str = "LOCUTURA_ASSISTANT_KEY";
const SERVICE: &str = "locutura";
const USER: &str = "assistant";

/// A secret. Printing it shows that there is one, not what it is.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(String);

/// Why the key could not be read or kept.
#[derive(Debug, Error)]
pub enum KeyError {
    /// Something that no server would accept as a key.
    #[error("A key consists of letters, digits and signs without spaces. Copy it again.")]
    Malformed,
    /// The credential store does not work.
    #[error(
        "The credential store of the system does not answer: {0}. You can put the key into the variable LOCUTURA_ASSISTANT_KEY instead."
    )]
    Store(String),
}

impl Key {
    /// A key as it was copied from somewhere.
    pub fn new(text: &str) -> Result<Self, KeyError> {
        let text = text.trim();
        if text.is_empty() || text.len() > 1000 || !text.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(KeyError::Malformed);
        }
        Ok(Self(text.to_owned()))
    }

    /// The secret itself, for the one place that sends it.
    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Key(…)")
    }
}

/// The key of the assistant, if there is one: from the variable `LOCUTURA_ASSISTANT_KEY`, or else from the
/// credential store of the system.
pub fn assistant_key() -> Result<Option<Key>, KeyError> {
    if let Ok(key) = std::env::var(VARIABLE) {
        return Key::new(&key).map(Some);
    }
    kept(SERVICE)
}

/// Keeps the key in the credential store of the system, or takes it out.
pub fn save_assistant_key(key: Option<&Key>) -> Result<(), KeyError> {
    keep(SERVICE, key)
}

fn kept(service: &str) -> Result<Option<Key>, KeyError> {
    match Entry::new(service, USER).and_then(|entry| entry.get_password()) {
        Ok(key) => Key::new(&key).map(Some),
        Err(Error::NoEntry) => Ok(None),
        Err(why) => Err(KeyError::Store(describe(&why))),
    }
}

fn keep(service: &str, key: Option<&Key>) -> Result<(), KeyError> {
    let done = Entry::new(service, USER).and_then(|entry| match key {
        Some(key) => entry.set_password(key.reveal()),
        None => entry.delete_credential(),
    });
    match done {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        // Where nothing can be kept, nothing has been.
        Err(why) if key.is_none() && there_is_no_store(&why) => Ok(()),
        Err(why) => Err(KeyError::Store(describe(&why))),
    }
}

/// Whether the system has nothing that could keep a key, as opposed to something that does not answer or is locked.
fn there_is_no_store(why: &Error) -> bool {
    matches!(why, Error::NoDefaultStore)
}

/// Some of these errors carry what was in the store. That must not get into a message.
fn describe(why: &Error) -> String {
    match why {
        Error::BadEncoding(_) | Error::BadDataFormat(..) => "what it contains cannot be read".to_owned(),
        Error::NoDefaultStore => "there is none".to_owned(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_does_not_show_in_print() {
        let key = Key::new(" secret-123\n").unwrap();
        assert_eq!(key.reveal(), "secret-123");
        assert!(!format!("{key:?}").contains("secret"));
    }

    #[test]
    fn a_key_cannot_smuggle_anything_into_a_header() {
        for bad in ["", "two words", "a\r\nHost: elsewhere"] {
            assert!(Key::new(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    #[ignore = "needs a credential store"]
    fn the_system_keeps_a_key_and_forgets_it() {
        // Not the service of the program: that would cost whoever runs this their key.
        let (service, key) = ("locutura-test", Key::new("only-for-a-test").unwrap());
        keep(service, Some(&key)).unwrap();
        assert_eq!(kept(service).unwrap(), Some(key));
        keep(service, None).unwrap();
        assert_eq!(kept(service).unwrap(), None);
        keep(service, None).unwrap();
    }
}
