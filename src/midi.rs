use crate::types::{MusicalEvent, ActiveNotes};
use crate::config::load_config;
use midir::{MidiOutput, MidiOutputConnection, MidiInput, MidiInputConnection, Ignore};
use std::time::{Duration, Instant};
use std::thread;
use std::sync::{Arc, Mutex};

pub(crate) struct MidiCollector {
    pub messages: Vec<(Instant, Vec<u8>)>,
}

pub(crate) type SharedCollector = Arc<Mutex<MidiCollector>>;

pub(crate) fn collect_midi_callback(_stamp: u64, message: &[u8], state: &mut SharedCollector) {
    let mut guard = state.lock().unwrap();
    guard.messages.push((Instant::now(), message.to_vec()));
}

pub fn setup_midi_collector() -> (Arc<Mutex<MidiCollector>>, MidiInputConnection<Arc<Mutex<MidiCollector>>>) {
    let mut midi_in = MidiInput::new("voice-chat-for-harmony").unwrap();
    midi_in.ignore(Ignore::None);

    let in_port_index = get_midi_input_port(&midi_in);
    let in_ports = midi_in.ports();
    let in_port = &in_ports[in_port_index];

    let collector = Arc::new(Mutex::new(MidiCollector { messages: Vec::new() }));
    let conn_in = midi_in.connect(
        in_port,
        "voice-chat-for-harmony",
        collect_midi_callback,
        Arc::clone(&collector),
    ).unwrap();
    (collector, conn_in)
}

pub fn fetch_musical_events(
    collector: &SharedCollector,
    active_notes: &mut ActiveNotes,
    last_note_off_time: &mut Option<Instant>,
) -> Vec<MusicalEvent> {
    let mut musical_events = Vec::new();

    let messages = {
        let mut guard = collector.lock().unwrap();
        std::mem::take(&mut guard.messages)
    };

    if messages.is_empty() {
        return musical_events;
    }

    let buffer_start_time = messages[0].0;
    let buffer_stop_time = messages[messages.len() - 1].0;
    let started_with_a_rest = active_notes.notes.is_empty();
    let mut first_note_on_time: Option<Instant> = None;

    for (time, msg) in &messages {
        if msg.len() < 3 {
            continue;
        }
        let status = msg[0];
        let note = msg[1];
        let velocity = msg[2];

        match (status & 0xF0, velocity) {
            (0x90, v) if v > 0 => {
                if active_notes.notes.is_empty() {
                    if let Some(t_off) = last_note_off_time {
                        musical_events.push(
                            MusicalEvent::Rest {
                                duration_ms: (*time - *t_off).as_millis() as u64,
                            }
                        )
                    }
                    *last_note_off_time = None;
                }
                active_notes.notes.insert(note, *time);
                if first_note_on_time.is_none() {
                    first_note_on_time = Some(*time);
                }
            }
            (0x80, _) | (0x90, 0) => {
                let duration = if let Some(start) = active_notes.notes.remove(&note) {
                    Some(*time - start)
                } else {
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
        musical_events.push(
            MusicalEvent::Rest {
                duration_ms: (buffer_stop_time - buffer_start_time).as_millis() as u64,
            }
        )
    }
    musical_events
}

pub fn collapse_between_rests(events: &[MusicalEvent]) -> Vec<MusicalEvent> {
    let mut collapsed_events = Vec::new();
    let mut current_notes: Vec<(u8, u64)> = Vec::new();
    for event in events.iter() {
        match event {
            MusicalEvent::Notes { notes, duration_ms } => {
                for note in notes {
                    current_notes.push((*note, *duration_ms));
                }
            }
            MusicalEvent::Rest { duration_ms } => {
                if !current_notes.is_empty() {
                    let mut notes: Vec<u8> =
                        current_notes.iter().map(|(note, _)| *note).collect();

                    let total_duration: u64 =
                        current_notes.iter().map(|(_, d)| *d).sum();

                    let avg_duration: u64 =
                        total_duration / current_notes.len() as u64;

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
    if !current_notes.is_empty() {
        let mut notes: Vec<u8> =
            current_notes.iter().map(|(note, _)| *note).collect();

        let total_duration: u64 =
            current_notes.iter().map(|(_, d)| *d).sum();

        let avg_duration =
            total_duration / current_notes.len() as u64;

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

pub fn play_musical_events(conn_out: &mut MidiOutputConnection, events: &[MusicalEvent]) {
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

pub fn play_simultaneous_notes_for_duration(conn_out: &mut MidiOutputConnection, notes: &[u8], duration_ms: u64) {
    let velocity = 100u8;

    for &note in notes {
        conn_out.send(&[0x90, note, velocity]).unwrap();
    }

    thread::sleep(Duration::from_millis(duration_ms));

    for &note in notes {
        conn_out.send(&[0x80, note, 0]).unwrap();
    }

    eprintln!("Played {:?} for {} millisecond(s).", notes, duration_ms);
}

pub fn rest_for_duration(duration_ms: u64) {
    thread::sleep(Duration::from_millis(duration_ms));
}

pub fn get_midi_output_port(midi_out: &MidiOutput) -> usize {
    let ports = midi_out.ports();
    let config = load_config();

    resolve_midi_port(
        &ports,
        |p| midi_out.port_name(p).unwrap(),
        config.as_ref().map(|c| c.midi.output_port.as_str()),
        "output",
    )
}

pub fn get_midi_input_port(midi_in: &MidiInput) -> usize {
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
