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

#[derive(Debug, Deserialize)]
pub struct ClaudeConfig {
    pub api_key: String,
}

pub fn load_config() -> Option<Config> {
    let contents = fs::read_to_string("config.toml").ok()?;
    toml::from_str(&contents).ok()
}
