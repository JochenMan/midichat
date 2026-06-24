//! Provider-agnostic LLM client speaking the OpenAI-compatible Chat Completions API.
//!
//! Points at any OpenAI-compatible endpoint (default: OpenRouter), so the model/provider
//! is just a config string — switch between Gemini Flash, DeepSeek, GPT, etc. without code
//! changes. Tool calling uses the OpenAI `tools` / `tool_calls` shape, which OpenRouter
//! normalizes across all models. (Replaces the Anthropic-locked `claudius` core.)

use anyhow::{anyhow, Result};
use serde_json::{json, Value};

/// Default OpenAI-compatible endpoint when config omits `base_url`.
pub const DEFAULT_BASE_URL: &str = "https://openrouter.ai/api/v1";
/// Default model when config omits `model` (top-ranked cheap tool-caller).
pub const DEFAULT_MODEL: &str = "google/gemini-2.5-flash";

/// A streaming OpenAI-compatible chat client.
pub struct LlmClient {
    http: reqwest::Client,
    base_url: String,
    api_key: String,
    pub model: String,
    pub max_tokens: u32,
}

impl LlmClient {
    pub fn new(api_key: String, base_url: String, model: String, max_tokens: u32) -> Self {
        Self {
            http: reqwest::Client::new(),
            base_url,
            api_key,
            model,
            max_tokens,
        }
    }

    /// POST a streaming chat-completions request. `messages` are role objects
    /// (user/assistant/tool); the `system` prompt is prepended here. `tools` is the
    /// OpenAI tool array (empty = no tools offered). Returns the streaming response;
    /// the caller reads the SSE body.
    pub async fn stream(
        &self,
        system: &str,
        messages: &[Value],
        tools: &[Value],
    ) -> Result<reqwest::Response> {
        let mut full = Vec::with_capacity(messages.len() + 1);
        full.push(json!({ "role": "system", "content": system }));
        full.extend(messages.iter().cloned());

        let mut body = json!({
            "model": self.model,
            "messages": full,
            "max_tokens": self.max_tokens,
            "stream": true,
        });
        if !tools.is_empty() {
            body["tools"] = Value::Array(tools.to_vec());
        }

        let url = format!("{}/chat/completions", self.base_url.trim_end_matches('/'));
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&self.api_key)
            .header("Content-Type", "application/json")
            // Optional OpenRouter attribution headers (harmless elsewhere).
            .header("HTTP-Referer", "https://github.com/JochenMan/midichat")
            .header("X-Title", "midichat")
            .json(&body)
            .send()
            .await?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(anyhow!("LLM API error {}: {}", status, text));
        }
        Ok(resp)
    }
}

/// A tool call assembled from streaming `delta.tool_calls` fragments (keyed by index).
#[derive(Default, Clone)]
pub struct ToolCallAccum {
    pub id: String,
    pub name: String,
    /// JSON arguments, accumulated as a string across delta fragments.
    pub args: String,
}
