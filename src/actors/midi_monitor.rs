use anyhow::Result;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use crate::events::SystemEvent;
use crate::midi::{self, setup_midi_collector, fetch_musical_events, collapse_between_rests};
use crate::types::{MusicalEvent, ActiveNotes};

/// Pause (ms) after the last note-off before the player counts as "done" with a phrase.
/// Trade Fours wants fast trading, so this is short (was 1500ms in v2).
const PAUSE_MS: u64 = 600;

/// MIDI Monitor actor - continuously receives MIDI input and detects pause after playing.
///
/// This actor:
/// 1. Sets up MIDI input connection via existing midi::setup_midi_collector(gate)
/// 2. Shares the collector handle with the caller via `collector_out` so the
///    conversation manager (Plan 03) can call `clear_collector` to flush echo
/// 3. Polls the collector every 100ms for new events
/// 4. Detects 1500ms pause after all notes released
/// 5. Emits UserFinishedPlaying with collapsed musical events when pause detected
/// 6. Shuts down gracefully on CancellationToken signal
///
/// The `gate` only affects the input callback (in midi.rs): while it is set,
/// incoming messages are dropped. When the gate is clear, behavior is identical
/// to before this change.
pub async fn run(
    event_tx: mpsc::Sender<SystemEvent>,
    shutdown: CancellationToken,
    gate: midi::PlaybackGate,
    collector_out: oneshot::Sender<midi::SharedCollector>,
) -> Result<()> {
    // Setup MIDI connection in blocking context (midir is blocking I/O).
    // Move the gate in so the collector callback is gated for feedback prevention.
    let monitor_gate = Arc::clone(&gate);
    let setup_result = tokio::task::spawn_blocking(move || {
        setup_midi_collector(gate)
    }).await?;

    let (collector, _conn_in) = setup_result;

    // Share the collector handle so the conversation manager (Plan 03) can hold
    // the SAME SharedCollector and clear buffered echo after Claude playback.
    let _ = collector_out.send(Arc::clone(&collector));

    // CRITICAL: _conn_in must stay alive for entire actor lifetime.
    // If dropped, MIDI callbacks stop immediately (research pitfall #4).
    // The underscore prefix acknowledges it's "unused" but necessary.

    // Send startup confirmation
    event_tx.send(SystemEvent::Info {
        message: "MIDI monitor started.".to_string(),
    }).await?;

    // Actor state variables
    let mut active_notes = ActiveNotes {
        notes: HashMap::new(),
    };
    let mut last_note_off_time: Option<Instant> = None;
    let mut events_buffer: Vec<MusicalEvent> = Vec::new();
    let mut is_playing = false;

    // Polling interval for pause detection (100ms granularity)
    let mut tick_interval = tokio::time::interval(Duration::from_millis(100));

    // Actor event loop
    loop {
        tokio::select! {
            // Pause detection timer tick
            _ = tick_interval.tick() => {
                // While the AI is playing, the input callback drops everything --
                // including the note-off of a key still held when playback started.
                // That note would stay "active" forever and wedge pause detection,
                // so drop the half-finished phrase instead of carrying it across.
                if monitor_gate.load(std::sync::atomic::Ordering::Relaxed) {
                    if !active_notes.notes.is_empty() || is_playing {
                        active_notes.notes.clear();
                        last_note_off_time = None;
                        events_buffer.clear();
                        is_playing = false;
                    }
                    continue;
                }

                // Fetch any new MIDI events from collector
                let new_events = fetch_musical_events(
                    &collector,
                    &mut active_notes,
                    &mut last_note_off_time,
                );

                // Append to buffer
                events_buffer.extend(new_events);

                // Check for active playing status
                if !active_notes.notes.is_empty() {
                    if !is_playing {
                        // Send UserPlaying once when notes start
                        if event_tx.send(SystemEvent::UserPlaying).await.is_err() {
                            break; // Channel closed
                        }
                        is_playing = true;
                    }
                } else {
                    // No active notes - check for pause detection
                    if !events_buffer.is_empty() {
                        if let Some(note_off_time) = last_note_off_time {
                            // Check if the pause threshold reached
                            if note_off_time.elapsed() >= Duration::from_millis(PAUSE_MS) {
                                // Pause detected! Collapse events and emit
                                let collapsed = collapse_between_rests(&events_buffer);

                                if event_tx.send(SystemEvent::UserFinishedPlaying {
                                    events: collapsed,
                                }).await.is_err() {
                                    break; // Channel closed
                                }

                                // Reset state for next playing session
                                events_buffer.clear();
                                last_note_off_time = None;
                                is_playing = false;
                            }
                        }
                    }
                }
            }

            // Shutdown signal from orchestrator
            _ = shutdown.cancelled() => {
                break;
            }
        }
    }

    Ok(())
    // _conn_in drops here, closing MIDI connection
}
