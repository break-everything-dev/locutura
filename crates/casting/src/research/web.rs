use std::{io::Read, time::Duration};

use ureq::{
    Agent,
    http::header::{AUTHORIZATION, CONTENT_TYPE, RETRY_AFTER},
    tls::{RootCerts, TlsConfig},
};

use super::{Http, Request, Response};

/// More than the largest answer: a hundred characters with everything that is said about them.
const LARGEST_ANSWER: u64 = 8 * 1024 * 1024;

/// The internet, as it really is.
///
/// Certificates are checked as the system does it, so that Locutura trusts whom the rest of the computer
/// trusts. Redirections are not followed: they could lead to a host that is not on the list.
pub struct Web {
    agent: Agent,
}

impl Web {
    /// A connection that is opened when it is needed.
    pub fn new() -> Self {
        Self { agent: connection() }
    }
}

/// How Locutura connects to anybody: it says who it is, checks certificates, and does not follow when it is
/// sent elsewhere. An answer with an error in it is an answer.
pub fn connection() -> Agent {
    let program = concat!("Locutura/", env!("CARGO_PKG_VERSION"), " (+", env!("CARGO_PKG_REPOSITORY"), ")");
    let config = Agent::config_builder()
        .user_agent(program)
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(15)))
        .tls_config(encryption())
        .build();
    config.new_agent()
}

impl Default for Web {
    fn default() -> Self {
        Self::new()
    }
}

/// On Windows the system does the encryption itself.
#[cfg(windows)]
fn encryption() -> TlsConfig {
    TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build()
}

#[cfg(not(windows))]
fn encryption() -> TlsConfig {
    #[expect(
        deprecated,
        reason = "it is not safe from the computers of a distant future, but needs no C library \
                                   that takes minutes to build, and nothing here is still a secret by then"
    )]
    let provider = rustls::crypto::ring::default_provider();
    TlsConfig::builder()
        .unversioned_rustls_crypto_provider(std::sync::Arc::new(provider))
        .root_certs(RootCerts::PlatformVerifier)
        .build()
}

impl Http for Web {
    fn send(&self, request: &Request) -> Result<Response, String> {
        let patience = Some(request.patience());
        let answer = match request.body() {
            None => self.agent.get(request.address()).config().timeout_global(patience).build().call(),
            Some(body) => {
                let mut question =
                    self.agent.post(request.address()).header(CONTENT_TYPE, "application/json");
                if let Some(key) = request.key() {
                    question = question.header(AUTHORIZATION, format!("Bearer {}", key.reveal()));
                }
                question.config().timeout_global(patience).build().send(body)
            }
        };
        let mut answer = answer.map_err(|why| why.to_string())?;
        let retry_after = answer.headers().get(RETRY_AFTER).and_then(|wait| wait.to_str().ok()?.parse().ok());
        let mut body = Vec::new();
        let mut reader = answer.body_mut().as_reader().take(LARGEST_ANSWER + 1);
        reader.read_to_end(&mut body).map_err(|why| why.to_string())?;
        if body.len() as u64 > LARGEST_ANSWER {
            return Err("the answer is far too long".to_owned());
        }
        Ok(Response {
            status: answer.status().as_u16(),
            retry_after: retry_after.map(Duration::from_secs),
            body,
        })
    }
}
