use anyhow::Result;
use rmcp::schemars::JsonSchema;
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, tool::Parameters},
    model::*,
    tool, tool_handler, tool_router,
};
use serde::Deserialize;
use midir::{MidiOutput, MidiOutputConnection};
use std::time::Duration;
use std::thread;
use std::fs;

#[derive(Debug, Deserialize)]
struct Config {
    midi: MidiConfig,
}

#[derive(Debug, Deserialize)]
struct MidiConfig {
    output_port: String,
}

#[derive(Deserialize, JsonSchema)]
enum MusicalEvent {
    Notes { notes: Vec<u8>, duration_ms: u64},
    Rest { duration_ms: u64},
}

#[derive(Deserialize, JsonSchema)]
struct PlayEventsParams {
    events: Vec<MusicalEvent>,
}

#[derive(Deserialize, JsonSchema)]
pub struct HelloWorldParams {}

#[derive(Deserialize, JsonSchema)]
pub struct EchoParams {
    message: String,
}

pub struct MidiChat {
    tool_router: ToolRouter<MidiChat>,
    midi_out: std::sync::Mutex<MidiOutputConnection>,
}

#[tool_router]
impl MidiChat {
    fn new(midi_out: MidiOutputConnection) -> Self {
        Self {
            tool_router: Self::tool_router(),
            midi_out: std::sync::Mutex::new(midi_out),
        }
    }

    #[tool(description = "Returns a friendly greeting.")]
    async fn hello_world(&self, _params: Parameters<HelloWorldParams>) -> String {
        "Bigauuuuuu!".to_string()
    }

    #[tool(description = "Echo back a message sent by the AI.")]
    async fn echo(&self, params: Parameters<EchoParams>) -> String {
        format!("You said: {}", params.0.message)
    }

    #[tool(description = "Plays musical notes via a real MIDI output device. Use this tool whenever the user asks to play music or chords.")]
    async fn play_events(
        &self,
        params: Parameters<PlayEventsParams>,
    ) -> String {
        let events = &params.0.events;

        let mut conn_out = self.midi_out.lock().unwrap();
        play_musical_events(&mut conn_out, events);

        "Played musical events".to_string()
    }
}

#[tool_handler]
impl ServerHandler for MidiChat {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        }
    }
}

fn play_musical_events(conn_out: &mut MidiOutputConnection, events: &[MusicalEvent]) {
    for event in events {
        match event {
            MusicalEvent::Notes { notes, duration_ms } => {
                play_simultaneous_notes_for_duration(conn_out, notes, *duration_ms);
            }
            MusicalEvent::Rest { duration_ms } => {
                rest_for_duration(*duration_ms);
            }
        }
    }
}

fn play_simultaneous_notes_for_duration(conn_out: &mut MidiOutputConnection, notes: &[u8], duration_ms: u64) {

    // C major chord: C E G
    let velocity = 100u8;

    // Note ON
    for &note in notes {
        conn_out.send(&[0x90, note, velocity]).unwrap();
    }

    // Hold for 3000 milliseconds
    thread::sleep(Duration::from_millis(duration_ms));

    // Note OFF
    for &note in notes {
        conn_out.send(&[0x80, note, 0]).unwrap();
    }

    eprintln!("Played {:?} for {} millisecond(s).", notes, duration_ms);
}

fn rest_for_duration(duration_ms: u64) {
    thread::sleep(Duration::from_millis(duration_ms));
}

fn get_midi_output_port(midi_out: &MidiOutput) -> usize {
    let ports = midi_out.ports();
    let config = load_config();

    resolve_midi_port(
        &ports,
        |p| midi_out.port_name(p).unwrap(),
        config.as_ref().map(|c| c.midi.output_port.as_str()), "output",
    )
}

fn resolve_midi_port<T>(
    ports: &[T],
    name_fn: impl Fn(&T) -> String,
    desired_name: Option<&str>,
    kind: &str,
) -> usize {
    let name = desired_name.unwrap_or_else(|| {
        panic!("No MIDI {} port configured in config.toml", kind)
    });

    if let Some((index, _)) = ports
        .iter()
        .enumerate()
        .find(|(_, p)| name_fn(p).trim() == name.trim())
    {
        eprintln!("Using configured MIDI {} port: {}", kind, name);
        return index;
    }

    eprintln!("Available MIDI {} ports:", kind);
    for (i, p) in ports.iter().enumerate() {
        eprintln!("  {}: {}", i, name_fn(p));
    }

    panic!(
        "Configured MIDI {} port '{}' not found",
        kind,
        name
    );
}

fn load_config() -> Option<Config> {
    let contents = fs::read_to_string("config.toml").ok()?;
    toml::from_str(&contents).ok()
}

#[tokio::main]
async fn main() -> Result<()> {
    let midi_out = MidiOutput::new("voice-chat-for-harmony-out").unwrap();
    let out_port_index = get_midi_output_port(&midi_out);
    let out_ports = midi_out.ports();
    if out_ports.is_empty() {
        panic!("No MIDI output ports available");
    }

    // Connect to the selected port
    let conn_out: MidiOutputConnection = midi_out
        .connect(&out_ports[out_port_index], "voice-chat-for-harmony-out")
        .unwrap();

    let midichat = MidiChat::new(conn_out);

    let transport = (tokio::io::stdin(), tokio::io::stdout());
    let service = midichat.serve(transport).await?;
    service.waiting().await?;
    Ok(())
}
