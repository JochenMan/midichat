mod types;
mod events;
mod config;
mod midi;
mod actors;

use anyhow::Result;
use config::load_config;

#[tokio::main]
async fn main() -> Result<()> {
    // Load configuration
    let config = load_config().expect("Failed to load config.toml");

    eprintln!("MidiChat starting...");
    eprintln!("MIDI output port: {}", config.midi.output_port);
    eprintln!("MIDI input port: {}", config.midi.input_port);

    if let Some(claude_config) = &config.claude {
        eprintln!("Claude API key configured: {}...", &claude_config.api_key[..8.min(claude_config.api_key.len())]);
    } else {
        eprintln!("No Claude API key configured");
    }

    eprintln!("Foundation architecture ready. Actor system will be initialized in Plan 02.");

    Ok(())
}
