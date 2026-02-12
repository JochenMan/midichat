use serde::Deserialize;
use std::fs;

#[derive(Debug, Deserialize)]
pub struct Config {
    pub midi: MidiConfig,
    pub claude: Option<ClaudeConfig>,
}

#[derive(Debug, Deserialize)]
pub struct MidiConfig {
    pub output_port: String,
    pub input_port: String,
}

#[derive(Clone, Deserialize)]
pub struct ClaudeConfig {
    pub api_key: String,
    pub model: Option<String>,
    pub max_tokens: Option<u32>,
}

impl std::fmt::Debug for ClaudeConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ClaudeConfig")
            .field("api_key", &"***REDACTED***")
            .field("model", &self.model)
            .field("max_tokens", &self.max_tokens)
            .finish()
    }
}

pub fn load_config() -> Option<Config> {
    let contents = fs::read_to_string("config.toml").ok()?;
    toml::from_str(&contents).ok()
}
