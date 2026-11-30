mod types;
mod events;
mod config;
mod midi;
mod actors;
mod chord;
mod llm;

use anyhow::Result;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tokio::sync::oneshot;
use tokio_util::sync::CancellationToken;

use events::SystemEvent;
use config::load_config;

#[tokio::main]
async fn main() -> Result<()> {
    // 1. Create shutdown coordination token
    let shutdown_token = CancellationToken::new();

    // 2. Spawn Ctrl+C handler
    let shutdown = shutdown_token.clone();
    tokio::spawn(async move {
        tokio::signal::ctrl_c().await.unwrap();
        shutdown.cancel();
    });

    // 3. Create dual-channel topology
    // Primary channel: MIDI monitor -> Conversation manager
    let (event_tx, event_rx) = mpsc::channel::<SystemEvent>(32);
    // UI channel: Conversation manager -> Terminal UI
    let (ui_tx, ui_rx) = mpsc::channel::<SystemEvent>(32);

    // 4. Load config early to extract Claude configuration
    let config = load_config();

    // 4a. Shared "Claude is playing" feedback gate (PLAY-02). While set, the MIDI
    // input callback drops messages so Claude's playback echo does not feed back.
    let claude_is_playing: midi::PlaybackGate = Arc::new(AtomicBool::new(false));

    // 4b. Create the MIDI output connection in a blocking context (midir is blocking).
    // Returns None when no output port is configured/found -> play_chord tool is
    // simply not offered and the app runs input-only (no panic; PLAY-01, T-05-02).
    let output_conn = tokio::task::spawn_blocking(|| midi::setup_midi_output()).await?;
    let output: Option<Arc<Mutex<midir::MidiOutputConnection>>> =
        output_conn.map(|c| Arc::new(Mutex::new(c)));

    if output.is_some() {
        ui_tx.send(SystemEvent::Info {
            message: "MIDI output connected - Claude can play chords (play_chord enabled).".to_string(),
        }).await?;
    } else {
        ui_tx.send(SystemEvent::Info {
            message: "No MIDI output port - running input-only (play_chord disabled).".to_string(),
        }).await?;
    }

    // 4c. Oneshot to receive the shared collector handle back from the MIDI monitor,
    // so the conversation manager can flush echoed events after playback (PLAY-02).
    let (collector_tx, collector_rx) = oneshot::channel::<midi::SharedCollector>();

    // 5. Send startup info messages directly to UI channel
    ui_tx.send(SystemEvent::Info {
        message: "MidiChat starting...".to_string(),
    }).await?;

    if let Some(ref cfg) = config {
        ui_tx.send(SystemEvent::Info {
            message: format!("MIDI input: {}", cfg.midi.input_port),
        }).await?;
    } else {
        ui_tx.send(SystemEvent::Info {
            message: "No config.toml found, MIDI monitor may fail.".to_string(),
        }).await?;
    }

    ui_tx.send(SystemEvent::Info {
        message: "Listening for MIDI input... play something!".to_string(),
    }).await?;

    ui_tx.send(SystemEvent::Info {
        message: "Press 'q' to quit.".to_string(),
    }).await?;

    // 6. Spawn MIDI monitor actor first so it can hand back the shared collector
    // handle via the oneshot before the conversation manager is started.
    let midi_event_tx = event_tx.clone();
    let midi_shutdown = shutdown_token.clone();
    let monitor_gate = Arc::clone(&claude_is_playing);
    let midi_handle = tokio::spawn(async move {
        actors::midi_monitor::run(midi_event_tx, midi_shutdown, monitor_gate, collector_tx).await
    });

    // 6a. Obtain the shared collector handle from the monitor (None if it failed to send).
    let shared_collector = collector_rx.await.ok();

    // 7. Pick the director. Drill Mode (Play What You Hear) owns the call-and-response
    // loop deterministically and never calls the LLM -- no latency, no drift, runs in
    // the background indefinitely (drill-mode-slice-1-SPEC.md). It needs a MIDI output,
    // since the whole drill is "listen, then copy".
    let drill_on = config
        .as_ref()
        .and_then(|c| c.drill.as_ref())
        .map(|d| d.enabled)
        .unwrap_or(false);

    let conv_shutdown = shutdown_token.clone();
    let conv_ui_tx = ui_tx.clone();

    let conv_handle = if drill_on && output.is_some() {
        let drill_output = output.clone().expect("checked is_some");
        let drill_gate = Arc::clone(&claude_is_playing);
        let drill_collector = shared_collector.clone();
        Some(tokio::spawn(async move {
            actors::drill::run(
                event_rx,
                conv_ui_tx,
                conv_shutdown,
                drill_output,
                drill_gate,
                drill_collector,
            ).await
        }))
    } else if let Some(ref cfg) = config {
        if drill_on {
            ui_tx.send(SystemEvent::Info {
                message: "Drill mode needs a MIDI output - falling back.".to_string(),
            }).await?;
        }
        if let Some(ref llm_config) = cfg.llm {
            // Spawn full conversation manager
            ui_tx.send(SystemEvent::Info {
                message: "LLM connected - conversation mode enabled.".to_string(),
            }).await?;

            let llm_cfg = llm_config.clone();
            let conv_gate = Arc::clone(&claude_is_playing);
            let conv_output = output.clone();
            let conv_collector = shared_collector.clone();
            Some(tokio::spawn(async move {
                actors::conversation::run(
                    event_rx,
                    conv_ui_tx,
                    conv_shutdown,
                    llm_cfg,
                    conv_output,
                    conv_gate,
                    conv_collector,
                ).await
            }))
        } else {
            // No LLM config - spawn simple forwarder
            ui_tx.send(SystemEvent::Info {
                message: "No LLM API key configured, running without AI responses.".to_string(),
            }).await?;

            Some(tokio::spawn(async move {
                forward_events(event_rx, conv_ui_tx, conv_shutdown).await
            }))
        }
    } else {
        // No config at all - spawn forwarder
        Some(tokio::spawn(async move {
            forward_events(event_rx, conv_ui_tx, conv_shutdown).await
        }))
    };

    // 7.5. Spawn voice monitor (Flow Mode voice slice) when enabled in config.
    // It turns singing into the same UserFinishedPlaying note stream as the keyboard,
    // and shares the playback gate so the mic doesn't hear Claude's playback.
    let voice_handle = match config.as_ref().and_then(|c| c.voice.as_ref()) {
        Some(vc) if vc.enabled => {
            ui_tx.send(SystemEvent::Info {
                message: "Voice input enabled - starting microphone...".to_string(),
            }).await?;
            let voice_tx = event_tx.clone();
            let voice_shutdown = shutdown_token.clone();
            let voice_gate = Arc::clone(&claude_is_playing);
            let device = vc.input_device.clone();
            let debug = vc.debug.unwrap_or(true);
            Some(tokio::spawn(async move {
                actors::voice_monitor::run(voice_tx, voice_shutdown, voice_gate, device, debug).await
            }))
        }
        _ => None,
    };

    // 8. Spawn terminal UI actor (receives from ui_rx)
    let ui_shutdown = shutdown_token.clone();
    let ui_handle = tokio::spawn(async move {
        actors::terminal_ui::run(ui_rx, ui_shutdown).await
    });

    // 9. Wait for shutdown signal
    shutdown_token.cancelled().await;

    // 10. Drop channels to signal actors
    drop(event_tx); // Signals conversation manager/forwarder
    drop(ui_tx);    // Signals terminal UI (but conversation manager holds a clone)

    // 11. Wait for conversation manager/forwarder to finish
    if let Some(handle) = conv_handle {
        match handle.await {
            Ok(Ok(())) => {},
            Ok(Err(e)) => eprintln!("Conversation manager error: {}", e),
            Err(e) => eprintln!("Conversation manager panicked: {}", e),
        }
    }

    // 12. Wait for MIDI monitor actor to finish cleanup
    match midi_handle.await {
        Ok(Ok(())) => {},
        Ok(Err(e)) => eprintln!("MIDI monitor error: {}", e),
        Err(e) => eprintln!("MIDI monitor panicked: {}", e),
    }

    // 13. Wait for UI actor to finish cleanup
    match ui_handle.await {
        Ok(Ok(())) => {},
        Ok(Err(e)) => eprintln!("UI actor error: {}", e),
        Err(e) => eprintln!("UI actor panicked: {}", e),
    }

    // 14. Wait for the voice monitor (if any) to stop its audio thread.
    if let Some(handle) = voice_handle {
        match handle.await {
            Ok(Ok(())) => {},
            Ok(Err(e)) => eprintln!("Voice monitor error: {}", e),
            Err(e) => eprintln!("Voice monitor panicked: {}", e),
        }
    }

    Ok(())
}

/// Simple event forwarder when Claude is not configured.
/// Forwards all events from event_rx to ui_tx without processing.
async fn forward_events(
    mut event_rx: mpsc::Receiver<SystemEvent>,
    ui_tx: mpsc::Sender<SystemEvent>,
    shutdown: CancellationToken,
) -> Result<()> {
    loop {
        tokio::select! {
            Some(event) = event_rx.recv() => {
                if ui_tx.send(event).await.is_err() {
                    break; // UI channel closed
                }
            }
            _ = shutdown.cancelled() => {
                break;
            }
        }
    }
    Ok(())
}
