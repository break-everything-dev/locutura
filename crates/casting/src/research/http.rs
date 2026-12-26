//! What a question over the internet consists of, whoever carries it.

use std::{fmt, str::FromStr, time::Duration};

use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{HOSTS, Host, Key, ResearchError};

/// How long a host may take.
const PATIENCE: Duration = Duration::from_secs(30);
/// How long a language model may take. On a processor alone it writes a few words in a second.
const PATIENCE_WITH_MODELS: Duration = Duration::from_secs(600);
/// How long to wait before asking a busy host again, if it does not say so itself.
const WAITS: [Duration; 3] = [Duration::from_secs(3), Duration::from_secs(10), Duration::from_secs(30)];
/// Longer than this nobody should have to wait without a word.
const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// Carries questions to hosts. [`super::Web`] does it in earnest; tests answer themselves.
pub trait Http: Send + Sync {
    /// Asks once. An answer with an error in it is an answer; `Err` says why there was none.
    fn send(&self, request: &Request) -> Result<Response, String>;

    /// Lets time pass before a busy host is asked again.
    fn wait(&self, how_long: Duration) {
        std::thread::sleep(how_long);
    }
}

/// A question. It can only be made for one of the known [`super::HOSTS`] or for the player's assistant.
#[derive(Debug, Clone)]
pub struct Request {
    who: String,
    address: String,
    body: Option<String>,
    key: Option<Key>,
    patience: Duration,
}

/// What came back.
#[derive(Debug, Clone, Default)]
pub struct Response {
    /// The number that says how it went, such as 200.
    pub status: u16,
    /// How long a busy host wants to be left alone.
    pub retry_after: Option<Duration>,
    /// The answer itself.
    pub body: Vec<u8>,
}

impl Request {
    /// A question in the address.
    pub(super) fn get(host: &Host, path: &str, query: &[(&str, &str)]) -> Self {
        let query: Vec<String> = query
            .iter()
            .map(|(name, value)| format!("{name}={}", utf8_percent_encode(value, NON_ALPHANUMERIC)))
            .collect();
        Self::to(host, &format!("{path}?{}", query.join("&")), None)
    }

    /// A question in the body.
    pub(super) fn post(host: &Host, path: &str, body: &Value) -> Self {
        Self::to(host, path, Some(body.to_string()))
    }

    /// A question for a language model.
    pub(super) fn assistant(address: &Address, path: &str, body: &Value, key: Option<&Key>) -> Self {
        Self {
            who: format!("The assistant at {address}"),
            address: format!("{address}{path}"),
            body: Some(body.to_string()),
            key: key.cloned(),
            patience: PATIENCE_WITH_MODELS,
        }
    }

    fn to(host: &Host, path: &str, body: Option<String>) -> Self {
        Self {
            who: host.name.to_owned(),
            address: format!("https://{}{path}", host.host),
            body,
            key: None,
            patience: PATIENCE,
        }
    }

    /// Where it goes.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// The question in JSON, if it is not in the address.
    pub fn body(&self) -> Option<&str> {
        self.body.as_deref()
    }

    /// The key that opens the door.
    pub const fn key(&self) -> Option<&Key> {
        self.key.as_ref()
    }

    /// After what time to give up.
    pub const fn patience(&self) -> Duration {
        self.patience
    }
}

/// Asks, waits politely if the host is busy, and reads the answer.
pub(super) fn ask<T: DeserializeOwned>(http: &dyn Http, request: &Request) -> Result<T, ResearchError> {
    let who = || request.who.clone();
    let mut waits = WAITS.into_iter();
    let response = loop {
        let response = http.send(request).map_err(|why| ResearchError::Unreachable { who: who(), why })?;
        if response.status != 429 {
            break response;
        }
        let Some(usual) = waits.next() else { return Err(ResearchError::Busy(who())) };
        let wait = response.retry_after.unwrap_or(usual);
        if wait > LONGEST_WAIT {
            return Err(ResearchError::Busy(who()));
        }
        http.wait(wait);
    };
    let hint = match response.status {
        200..=299 => {
            return serde_json::from_slice(&response.body).map_err(|why| {
                // Neither the address of an assistant nor a piece of its answer belongs in the log.
                let known = HOSTS.iter().map(|host| host.name).find(|name| *name == request.who);
                let (from, why) = (known.unwrap_or("the assistant"), why.classify());
                tracing::warn!(from, ?why, "an answer cannot be read");
                ResearchError::Unexpected(who())
            });
        }
        401 | 403 => "Check the key, if it needs one.",
        404 => "Check the address and the name of the model.",
        500..=599 => "Try again later.",
        _ => "Look for a new version of Locutura.",
    };
    Err(ResearchError::Refused { who: who(), status: response.status, hint })
}

/// The address of an assistant: a server, perhaps with a path, and nothing else.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    text: String,
    private: bool,
}

/// Why something is not the address of an assistant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("The address of an assistant looks like http://localhost:11434.")]
pub struct AddressError;

impl Address {
    /// Whether a key can travel there without strangers reading it: encrypted, or not further than the
    /// player's own network.
    pub const fn is_private(&self) -> bool {
        self.private
    }

    /// Whether the path ends like this already.
    pub(super) fn ends_with(&self, path: &str) -> bool {
        self.text.ends_with(path)
    }
}

impl FromStr for Address {
    type Err = AddressError;

    fn from_str(text: &str) -> Result<Self, AddressError> {
        let text = text.trim().trim_end_matches('/');
        let (scheme, rest) = text.split_once("://").ok_or(AddressError)?;
        let encrypted = match scheme.to_ascii_lowercase().as_str() {
            "https" => true,
            "http" => false,
            _ => return Err(AddressError),
        };
        // A name and password in the address would be stored in plain sight.
        let is_plain = |letter: char| letter.is_ascii_graphic() && !"@?#\\\"<>".contains(letter);
        let server = rest.split('/').next().unwrap_or_default();
        if server.is_empty() || !rest.chars().all(is_plain) {
            return Err(AddressError);
        }
        Ok(Self { text: text.to_owned(), private: encrypted || is_at_home(server) })
    }
}

impl fmt::Display for Address {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

/// Whether a server is this computer or in the same private network.
fn is_at_home(server: &str) -> bool {
    use std::net::IpAddr;
    let server = server.to_ascii_lowercase();
    let host = match server.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or_default(),
        None => server.rsplit_once(':').map_or(server.as_str(), |(host, _)| host),
    };
    match host.parse() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
        Err(_) => !host.contains('.') || host.rsplit('.').next() == Some("local"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_a_server_and_perhaps_a_path() {
        for good in ["http://localhost:11434", "https://models.example/v1/", "http://[::1]:8080"] {
            assert!(good.parse::<Address>().is_ok(), "{good}");
        }
        for bad in ["localhost:11434", "file:///etc", "http://", "http://me:secret@host", "http://a b", ""] {
            assert_eq!(bad.parse::<Address>(), Err(AddressError), "{bad}");
        }
        assert_eq!(
            "https://models.example/v1/".parse::<Address>().unwrap().to_string(),
            "https://models.example/v1"
        );
    }

    #[test]
    fn a_key_travels_encrypted_or_stays_at_home() {
        for (address, private) in [
            ("https://models.example", true),
            ("http://models.example", false),
            ("http://127.0.0.1:1234", true),
            ("http://[::1]:1234", true),
            ("http://workshop:1234", true),
            ("http://203.0.113.7", false),
        ] {
            assert_eq!(address.parse::<Address>().unwrap().is_private(), private, "{address}");
        }
    }

    #[test]
    fn a_title_cannot_leave_its_place_in_the_address() {
        let request = Request::get(&super::super::hosts::STEAM, "/search", &[("term", "a&b=c/../ü")]);
        assert_eq!(
            request.address(),
            "https://store.steampowered.com/search?term=a%26b%3Dc%2F%2E%2E%2F%C3%BC"
        );
    }

    /// Somebody who says the same to everybody.
    struct Parrot(&'static str);

    impl Http for Parrot {
        fn send(&self, _: &Request) -> Result<Response, String> {
            Ok(Response { status: 200, retry_after: None, body: self.0.into() })
        }
    }

    #[test]
    fn the_log_keeps_the_assistant_and_its_words_to_itself() {
        let (read, write) = std::io::pipe().unwrap();
        let log =
            tracing_subscriber::fmt().with_ansi(false).with_writer(std::sync::Mutex::new(write)).finish();
        tracing::subscriber::with_default(log, || {
            let address: Address = "http://workshop:1234".parse().unwrap();
            let request = Request::assistant(&address, "/chat", &Value::Null, None);
            assert!(ask::<u32>(&Parrot("\"She is the murderer.\""), &request).is_err());
        });
        let log = std::io::read_to_string(read).unwrap();
        assert!(log.contains("cannot be read") && log.contains("the assistant"), "{log}");
        assert!(!log.contains("workshop") && !log.contains("murderer"), "{log}");
    }
}
