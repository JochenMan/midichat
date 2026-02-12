use anyhow::Result;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::events::SystemEvent;
use crate::midi::{setup_midi_collector, fetch_musical_events, collapse_between_rests, SharedCollector};
use crate::types::{MusicalEvent, ActiveNotes};

/// MIDI Monitor actor - continuously receives MIDI input and detects pause after playing.
///
/// This actor:
/// 1. Sets up MIDI input connection via existing midi::setup_midi_collector()
/// 2. Polls the collector every 100ms for new events
/// 3. Detects 1500ms pause after all notes released
/// 4. Emits UserFinishedPlaying with collapsed musical events when pause detected
/// 5. Shuts down gracefully on CancellationToken signal
pub async fn run(
    event_tx: mpsc::Sender<SystemEvent>,
    shutdown: CancellationToken,
) -> Result<()> {
    // Setup MIDI connection in blocking context (midir is blocking I/O)
    let setup_result = tokio::task::spawn_blocking(|| {
        setup_midi_collector()
    }).await?;

    let (collector, _conn_in) = setup_result;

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
                            // Check if 1500ms pause threshold reached
                            if note_off_time.elapsed() >= Duration::from_millis(1500) {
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
