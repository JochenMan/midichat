use serde::Deserialize;
use std::fs;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub midi: MidiConfig,
    pub llm: Option<LlmConfig>,
    pub voice: Option<VoiceConfig>,
    pub drill: Option<DrillConfig>,
}

/// Drill Mode (Play What You Hear). When enabled, a deterministic director owns the
/// call-and-response loop and the LLM is not called at all.
#[derive(Clone, Debug, Deserialize)]
pub struct DrillConfig {
    pub enabled: bool,
}

/// Microphone / sung-pitch input (Flow Mode voice slice). Absent or `enabled = false`
/// leaves the app keyboard-only.
#[derive(Clone, Debug, Deserialize)]
pub struct VoiceConfig {
    pub enabled: bool,
    /// Substring match against an input device name; omit to use the system default.
    pub input_device: Option<String>,
    /// Show a live "♪ hearing <note>" readout to calibrate detection (default true).
    pub debug: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct MidiConfig {
    pub output_port: String,
    pub input_port: String,
}

/// Provider-agnostic LLM config (OpenAI-compatible endpoint, e.g. OpenRouter).
/// `base_url`/`model` are optional — defaults live in `crate::llm`.
#[derive(Clone, Deserialize)]
pub struct LlmConfig {
    pub api_key: String,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub max_tokens: Option<u32>,
}

impl std::fmt::Debug for LlmConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LlmConfig")
            .field("api_key", &"***REDACTED***")
            .field("base_url", &self.base_url)
            .field("model", &self.model)
            .field("max_tokens", &self.max_tokens)
            .finish()
    }
}

pub fn load_config() -> Option<Config> {
    let contents = fs::read_to_string("config.toml").ok()?;
    toml::from_str(&contents).ok()
}
