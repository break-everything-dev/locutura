//! The player's own language model, on this computer or elsewhere.

use base64::prelude::{BASE64_STANDARD, Engine as _};
use locutura_core::{Assistant, AssistantKind};
use serde::Deserialize;
use serde_json::json;

use super::{Address, Findings, Http, Key, Request, ResearchError, answer, http::ask};
use crate::text::tidy;

/// The question that goes with a picture. The answer is read aloud in the middle of a game.
const DESCRIBE: &str = "This is a picture from a video game. Describe the place, who can be seen and what they \
    do in one plain sentence of at most 25 words, for somebody who listens and cannot see it. Do not read out \
    any text on it, do not guess names, and answer with the sentence only.";
/// Letters. Some models do not know what a sentence is.
const LONGEST_DESCRIPTION: usize = 300;

/// Puts the question to the model that the settings name.
pub struct Asking<'a> {
    http: &'a dyn Http,
    settings: &'a Assistant,
    key: Option<&'a Key>,
}

#[derive(Deserialize)]
struct FromOllama {
    message: Message,
}

#[derive(Deserialize)]
struct FromCompatible {
    choices: Vec<Choice>,
}

#[derive(Deserialize)]
struct Choice {
    message: Message,
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    content: String,
}

impl<'a> Asking<'a> {
    pub const fn new(http: &'a dyn Http, settings: &'a Assistant, key: Option<&'a Key>) -> Self {
        Self { http, settings, key }
    }

    /// Asks who is in the game.
    pub fn ask(&self, title: &str) -> Result<Findings, ResearchError> {
        let text = self.put(&answer::question(title), None)?;
        answer::read_answer(title, &text, self.model())
    }

    /// Asks what can be seen on a picture, a PNG.
    pub fn describe(&self, png: &[u8]) -> Result<String, ResearchError> {
        let text = tidy(&self.put(DESCRIBE, Some(png))?, LONGEST_DESCRIPTION);
        // Models like to put what they say into quotation marks, and a voice would stumble over them.
        let text = text.trim_matches(['"', '“', '”', '*']).trim();
        if text.is_empty() { Err(ResearchError::NoDescription) } else { Ok(text.to_owned()) }
    }

    fn model(&self) -> &str {
        self.settings.model.trim()
    }

    /// Puts a question, perhaps with a picture, and returns what the model says.
    fn put(&self, question: &str, png: Option<&[u8]>) -> Result<String, ResearchError> {
        if self.model().is_empty() {
            return Err(ResearchError::NoAssistant);
        }
        let address: Address = self.settings.address.parse().map_err(|_| ResearchError::NoAssistant)?;
        let picture = png.map(|png| BASE64_STANDARD.encode(png));
        match self.settings.kind {
            AssistantKind::None => Err(ResearchError::NoAssistant),
            AssistantKind::Ollama => self.ollama(&address, question, picture),
            AssistantKind::Compatible => self.compatible(&address, question, picture),
        }
    }

    fn ollama(
        &self,
        address: &Address,
        question: &str,
        picture: Option<String>,
    ) -> Result<String, ResearchError> {
        let mut body = json!({
            "model": self.model(),
            "stream": false,
            // The same question should get the same answer.
            "options": { "temperature": 0 },
        });
        match picture {
            // A description is a sentence, everything else an object.
            Some(picture) => {
                body["messages"] = json!([{ "role": "user", "content": question, "images": [picture] }]);
            }
            None => {
                body["messages"] = json!([{ "role": "user", "content": question }]);
                body["format"] = json!("json");
            }
        }
        let answer: FromOllama = ask(self.http, &Request::assistant(address, "/api/chat", &body, None))?;
        Ok(answer.message.content)
    }

    fn compatible(
        &self,
        address: &Address,
        question: &str,
        picture: Option<String>,
    ) -> Result<String, ResearchError> {
        if self.key.is_some() && !address.is_private() {
            return Err(ResearchError::Unprotected(address.to_string()));
        }
        let content = match picture {
            None => json!(question),
            Some(picture) => json!([
                { "type": "text", "text": question },
                { "type": "image_url", "image_url": { "url": format!("data:image/png;base64,{picture}") } },
            ]),
        };
        // No format is asked for: not every server knows the word, and the answer is read with care anyway.
        let body = json!({
            "model": self.model(),
            "messages": [{ "role": "user", "content": content }],
            "stream": false,
            "temperature": 0,
        });
        let path = if address.ends_with("/v1") { "/chat/completions" } else { "/v1/chat/completions" };
        let answer: FromCompatible = ask(self.http, &Request::assistant(address, path, &body, self.key))?;
        Ok(answer.choices.into_iter().next().map(|choice| choice.message.content).unwrap_or_default())
    }
}
