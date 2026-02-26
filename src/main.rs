mod types;
mod events;
mod config;
mod midi;
mod actors;
mod chord;

use anyhow::Result;
use tokio::sync::mpsc;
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

    // 6. Spawn conversation actor (or forwarder if no Claude config)
    let conv_shutdown = shutdown_token.clone();
    let conv_ui_tx = ui_tx.clone();
    let conv_handle = if let Some(ref cfg) = config {
        if let Some(ref claude_config) = cfg.claude {
            // Spawn full conversation manager
            ui_tx.send(SystemEvent::Info {
                message: "Claude API connected - conversation mode enabled.".to_string(),
            }).await?;

            let claude_cfg = claude_config.clone();
            Some(tokio::spawn(async move {
                actors::conversation::run(event_rx, conv_ui_tx, conv_shutdown, claude_cfg).await
            }))
        } else {
            // No Claude config - spawn simple forwarder
            ui_tx.send(SystemEvent::Info {
                message: "No Claude API key configured, running without AI responses.".to_string(),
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

    // 7. Spawn MIDI monitor actor
    let midi_event_tx = event_tx.clone();
    let midi_shutdown = shutdown_token.clone();
    let midi_handle = tokio::spawn(async move {
        actors::midi_monitor::run(midi_event_tx, midi_shutdown).await
    });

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
