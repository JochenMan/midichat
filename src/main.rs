use anyhow::Result;
use rmcp::schemars::JsonSchema;
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, tool::Parameters},
    model::*,
    tool, tool_handler, tool_router,
};
use serde::Deserialize;
use serde::Serialize;
use serde_json;
use midir::{MidiOutput, MidiOutputConnection, MidiInput, MidiInputConnection, Ignore};
use std::time::Duration;
use std::thread;
use std::fs;
use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use std::time::Instant;


#[derive(Debug, Deserialize)]
struct Config {
    midi: MidiConfig,
}

#[derive(Debug, Deserialize)]
struct MidiConfig {
    output_port: String,
    input_port: String,
}

#[derive(Serialize, Deserialize, JsonSchema)]
enum MusicalEvent {
    Notes { notes: Vec<u8>, duration_ms: u64},
    Rest { duration_ms: u64},
}

#[derive(Deserialize, JsonSchema)]
struct PlayEventsParams {
    events: Vec<MusicalEvent>,
}

#[derive(Deserialize, JsonSchema)]
struct FetchEventsParams {}

#[derive(Debug)]
struct ActiveNotes {
    notes: HashMap<u8, Instant>,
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

    collector: Arc<Mutex<MidiCollector>>,
    active_notes: Mutex<ActiveNotes>,
    last_note_off_time: Mutex<Option<Instant>>,
}

#[tool_router]
impl MidiChat {
    fn new(
        midi_out: MidiOutputConnection,
        collector: Arc<Mutex<MidiCollector>>,
        ) -> Self {
        Self {
            tool_router: Self::tool_router(),
            midi_out: std::sync::Mutex::new(midi_out),
            collector,
            active_notes: Mutex::new(ActiveNotes {
                notes: HashMap::new(),
            }),
            last_note_off_time: Mutex::new(None),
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

    #[tool(description = "Plays musical notes via a real MIDI output device.
        Use this tool whenever the user asks to play music or chords.")]
    async fn play_events(
        &self,
        params: Parameters<PlayEventsParams>,
    ) -> String {
        let events = &params.0.events;

        let mut conn_out = self.midi_out.lock().unwrap();
        play_musical_events(&mut conn_out, events);

        "Played musical events".to_string()
    }

    #[tool(description = "Fetch the collapsed chords that have been played by the user
        via the MIDI keyboard.")]
    async fn fetch_collapsed_events( &self, _params: Parameters<FetchEventsParams>,) -> String {
        let mut active_notes = self.active_notes.lock().unwrap();
        let mut last_note_off_time = self.last_note_off_time.lock().unwrap();
        let events = fetch_musical_events(
            &self.collector,
            &mut *active_notes,
            &mut *last_note_off_time,
            );
        let collapsed_events = collapse_between_rests(&events);
        serde_json::to_string(&collapsed_events).unwrap()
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

fn get_midi_input_port(midi_in: &MidiInput) -> usize {
    let ports = midi_in.ports();
    let config = load_config();

    resolve_midi_port(
        &ports,
        |p| midi_in.port_name(p).unwrap(),
        config.as_ref().map(|c| c.midi.input_port.as_str()),
        "input",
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

struct MidiCollector {
    messages: Vec<(std::time::Instant, Vec<u8>)>,
}

type SharedCollector = Arc<Mutex<MidiCollector>>;

fn collect_midi_callback(_stamp: u64, message: &[u8], state: &mut SharedCollector) {
    let mut guard = state.lock().unwrap();
    guard.messages.push((std::time::Instant::now(), message.to_vec()));
}

fn setup_midi_collector() -> (Arc<std::sync::Mutex<MidiCollector>>, MidiInputConnection<Arc<std::sync::Mutex<MidiCollector>>>) {
    let mut midi_in = MidiInput::new("voice-chat-for-harmony").unwrap();
    midi_in.ignore(Ignore::None);

    let in_port_index = get_midi_input_port(&midi_in);
    let in_ports = midi_in.ports();
    let in_port = &in_ports[in_port_index];

    let collector = Arc::new(Mutex::new(MidiCollector { messages: Vec::new(),}));
    // Arc::clone creates another pointer to the same allocation, increasing the strong
    // reference counter
    let conn_in = midi_in.connect(
        in_port,
        "voice-chat-for-harmony",
        collect_midi_callback,
        Arc::clone(&collector),
    ).unwrap();
    (collector, conn_in)
}

fn fetch_musical_events(collector: &SharedCollector, active_notes: &mut ActiveNotes, last_note_off_time: &mut Option<Instant>) -> Vec<MusicalEvent> {

    let mut musical_events = Vec::new();

    // This is our buffer, i.e. what MIDI messages happened since last fetch
    let messages = {
        let mut guard = collector.lock().unwrap();
        // This part _takes_ the buffer and empties it!
        std::mem::take(&mut guard.messages)
    };
    // TODO: handle empty buffers

    let buffer_start_time = messages[0].0;
    let buffer_stop_time = messages[messages.len() - 1].0;
    let started_with_a_rest = active_notes.notes.is_empty();
    let mut first_note_on_time: Option<Instant> = None;

    // do not change ownership of messages so its not dropped
    for (time, msg) in &messages {
        if msg.len() < 3 {
            // Throw away if not note on or note off
            continue;
        }
        let status = msg[0];
        let note = msg[1];
        let velocity = msg[2];

        // 0xF0 = 15 * 16^1 + 0 * 16^0 = 240
        // 0x90 = 9 *  16^1 + 0 * 16^0 = 144
        // Apply bitmask 0xF0 for discarding the channel information
        // 0xF0 = 1111 0000
        match (status & 0xF0, velocity) {
            // When the status without the channel info matches 0x90
            // then the value was 144 in dezimal, which means note ON
            (0x90, v) if v > 0 => {
                // Note ON
                if active_notes.notes.is_empty() {
                    // Breaking the Silence
                    if let Some(t_off) = last_note_off_time {
                        musical_events.push(
                            MusicalEvent::Rest {
                                duration_ms: (*time - *t_off).as_millis() as u64,
                            }
                        )
                    }
                    // i.e. a note is currently on
                    *last_note_off_time = None;
                }
                active_notes.notes.insert(note, *time);
                if first_note_on_time.is_none() {
                    // For checking full and preceding Rests
                    first_note_on_time = Some(*time);
                }
            }
            (0x80, _) | (0x90, 0) => {
                // 0x80 = 8 * 16^1 + 0 * 16^0 = 128 which means
                // Note OFF
                // Try to get the duration by closing an active note
                let duration = if let Some(start) = active_notes.notes.remove(&note)
                    {
                        Some(*time - start)
                    } else {
                        // TODO: Decide on behavior here
                        None
                    };
                if let Some(duration) = duration {
                    musical_events.push(
                        MusicalEvent::Notes {
                            notes: vec![note],
                            duration_ms: duration.as_millis() as u64,
                        }
                    );
                }
                if active_notes.notes.is_empty() {
                    *last_note_off_time = Some(*time);
                }
            }
            _ => {}
        }
    }
    if started_with_a_rest && first_note_on_time.is_none() {
        // started with a rest and played nothing, i.e. full rest
        musical_events.push(
            MusicalEvent::Rest {
                duration_ms: (buffer_stop_time - buffer_start_time).as_millis() as u64,
            }
        )
    }
    musical_events
}

fn collapse_between_rests(events: &[MusicalEvent]) -> Vec<MusicalEvent> {
    // Collapses everything between rests
    let mut collapsed_events = Vec::new();
    let mut current_notes: Vec<(u8, u64)> = Vec::new();
    for event in events.iter() {
        match event {
            MusicalEvent::Notes { notes, duration_ms} => {
                // add notes
                for note in notes {
                    current_notes.push((*note, *duration_ms));
                }
            }
            MusicalEvent::Rest { duration_ms } => {
                // add a rest
                if !current_notes.is_empty() {
                    let mut notes: Vec<u8> =
                        current_notes.iter().map(|(note, _)| *note).collect();

                    let total_duration: u64 =
                        current_notes.iter().map(|(_, d)| *d).sum();

                    let avg_duration: u64 =
                        total_duration / current_notes.len() as u64;

                    // Sort and deduplicate
                    notes.sort_unstable();
                    notes.dedup();

                    collapsed_events.push(
                        MusicalEvent::Notes {
                            notes,
                            duration_ms: avg_duration,
                        }
                    );
                    current_notes.clear();
                }
                collapsed_events.push(
                    MusicalEvent::Rest {
                        duration_ms: *duration_ms
                    }
                )
            }
        }
    }
    // Final flush so that we do not drop the last chord if there is no
    // rest in the end
    if !current_notes.is_empty() {
        let mut notes: Vec<u8> =
            current_notes.iter().map(|(note, _)| *note).collect();

        let total_duration: u64 =
            current_notes.iter().map(|(_, d)| *d).sum();

        let avg_duration =
            total_duration / current_notes.len() as u64;

        // Sort and deduplicate
        notes.sort_unstable();
        notes.dedup();

        collapsed_events.push(
            MusicalEvent::Notes {
                notes,
                duration_ms: avg_duration,
            }
        );
    };

    collapsed_events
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

    let (collector, _conn_in) = setup_midi_collector();
    let midichat = MidiChat::new(conn_out, collector);

    let transport = (tokio::io::stdin(), tokio::io::stdout());
    let service = midichat.serve(transport).await?;
    service.waiting().await?;
    Ok(())
}
