use std::io::Read;
use std::time::Duration;

use super::{FetchError, host_of};

/// How often a host may send us on.
const DIVERSIONS: u32 = 5;

/// After this time a connection is given up. The next one goes on where it stopped.
const LONGEST: Duration = Duration::from_secs(600);

/// Hosts that may be asked for files: those in the list, and the ones to which they send us on. A name with a
/// dot in front stands for all hosts under it.
const KNOWN: [&str; 4] = ["huggingface.co", ".huggingface.co", ".hf.co", "api.nuget.org"];

/// Fetches a part of a file from the internet.
pub trait Carrier: Send + Sync {
    /// The bytes of the file at `address` from `from` on, `count` of them. If the host cannot send a part,
    /// it is all of them, and the second value is 0 instead of `from`.
    fn bring(&self, address: &str, from: u64, count: u64) -> Result<(Box<dyn Read>, u64), FetchError>;

    /// Lets time pass before a busy host is asked again.
    fn wait(&self, how_long: Duration) {
        std::thread::sleep(how_long);
    }
}

/// The internet, as it really is.
pub struct Web {
    agent: ureq::Agent,
}

impl Web {
    /// A connection that is opened when it is needed.
    pub fn new() -> Self {
        Self { agent: locutura_casting::connection() }
    }
}

impl Carrier for Web {
    fn bring(&self, address: &str, from: u64, count: u64) -> Result<(Box<dyn Read>, u64), FetchError> {
        let range = format!("bytes={from}-{}", from + count.max(1) - 1);
        let mut address = address.to_owned();
        for _ in 0..DIVERSIONS {
            let host = host_of(&address);
            let unreachable = |why: String| FetchError::Unreachable { host: host.clone(), why };
            let question = self.agent.get(&address).header("Range", &range);
            let answer = question.config().timeout_recv_body(Some(LONGEST)).build().call();
            let answer = answer.map_err(|error| unreachable(error.to_string()))?;
            match answer.status().as_u16() {
                200 => return Ok((Box::new(answer.into_body().into_reader()), 0)),
                206 => return Ok((Box::new(answer.into_body().into_reader()), from)),
                301 | 302 | 303 | 307 | 308 => {
                    let header = answer.headers().get("Location").and_then(|place| place.to_str().ok());
                    let place = header.ok_or_else(|| unreachable("it sends us nowhere".to_owned()))?;
                    let next = if place.starts_with('/') {
                        format!("https://{host}{place}")
                    } else {
                        place.to_owned()
                    };
                    if !is_known(&next) {
                        return Err(FetchError::Strange { from: host, to: host_of(&next) });
                    }
                    address = next;
                }
                429 | 503 => {
                    let wait =
                        answer.headers().get("Retry-After").and_then(|wait| wait.to_str().ok()?.parse().ok());
                    return Err(FetchError::Busy { host, wait: wait.map(Duration::from_secs) });
                }
                status => return Err(FetchError::Refused { host, status }),
            }
        }
        Err(FetchError::Unreachable { host: host_of(&address), why: "it sends us in circles".to_owned() })
    }
}

fn is_known(address: &str) -> bool {
    let host = host_of(address);
    let is = |known: &str| host == known || (known.starts_with('.') && host.ends_with(known));
    address.starts_with("https://") && KNOWN.into_iter().any(is)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_sends_us_to_strangers() {
        for known in ["https://cdn-lfs.huggingface.co/x?y=1", "https://cas-bridge.xethub.hf.co/x"] {
            assert!(is_known(known), "{known}");
        }
        for strange in [
            "http://huggingface.co/x",
            "https://nothuggingface.co/x",
            "https://huggingface.co.example/x",
            "https://example/huggingface.co",
            "https://huggingface.co@example/x",
            "https://evil.example#.hf.co/",
            "https://evil.example\\.hf.co/",
            "https://evil.example?.hf.co/",
            "nonsense",
        ] {
            assert!(!is_known(strange), "{strange}");
        }
    }
}
