//! The player's own language model, on this computer or elsewhere.

use locutura_core::{Assistant, AssistantKind};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Address, Findings, Http, Key, Request, ResearchError, answer, http::ask};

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
        let model = self.settings.model.trim();
        if self.settings.kind == AssistantKind::None || model.is_empty() {
            return Err(ResearchError::NoAssistant);
        }
        let address: Address = self.settings.address.parse().map_err(|_| ResearchError::NoAssistant)?;
        let messages = json!([{ "role": "user", "content": answer::question(title) }]);
        let text = match self.settings.kind {
            AssistantKind::None => return Err(ResearchError::NoAssistant),
            AssistantKind::Ollama => self.ollama(&address, model, &messages)?,
            AssistantKind::Compatible => self.compatible(&address, model, &messages)?,
        };
        answer::read_answer(title, &text, model)
    }

    fn ollama(&self, address: &Address, model: &str, messages: &Value) -> Result<String, ResearchError> {
        let body = json!({
            "model": model,
            "messages": messages,
            "stream": false,
            "format": "json",
            // The same question should get the same answer.
            "options": { "temperature": 0 },
        });
        let answer: FromOllama = ask(self.http, &Request::assistant(address, "/api/chat", &body, None))?;
        Ok(answer.message.content)
    }

    fn compatible(&self, address: &Address, model: &str, messages: &Value) -> Result<String, ResearchError> {
        if self.key.is_some() && !address.is_private() {
            return Err(ResearchError::Unprotected(address.to_string()));
        }
        // No format is asked for: not every server knows the word, and the answer is read with care anyway.
        let body = json!({ "model": model, "messages": messages, "stream": false, "temperature": 0 });
        let path = if address.ends_with("/v1") { "/chat/completions" } else { "/v1/chat/completions" };
        let answer: FromCompatible = ask(self.http, &Request::assistant(address, path, &body, self.key))?;
        Ok(answer.choices.into_iter().next().map(|choice| choice.message.content).unwrap_or_default())
    }
}
