mod types;
mod events;
mod config;
mod midi;
mod actors;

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

    // 3. Create main event channel (all actors send events here)
    let (event_tx, event_rx) = mpsc::channel::<SystemEvent>(32);

    // 4. Send startup info messages
    event_tx.send(SystemEvent::Info {
        message: "MidiChat starting...".to_string(),
    }).await?;

    // Load config for MIDI port information
    match load_config() {
        Some(config) => {
            event_tx.send(SystemEvent::Info {
                message: format!("MIDI input: {}", config.midi.input_port),
            }).await?;
        }
        None => {
            event_tx.send(SystemEvent::Info {
                message: "No config.toml found, MIDI monitor may fail.".to_string(),
            }).await?;
        }
    }

    event_tx.send(SystemEvent::Info {
        message: "Listening for MIDI input... play something!".to_string(),
    }).await?;

    event_tx.send(SystemEvent::Info {
        message: "Press 'q' to quit.".to_string(),
    }).await?;

    // 5. Spawn MIDI monitor actor
    let midi_event_tx = event_tx.clone();
    let midi_shutdown = shutdown_token.clone();
    let midi_handle = tokio::spawn(async move {
        actors::midi_monitor::run(midi_event_tx, midi_shutdown).await
    });

    // 6. Spawn terminal UI actor (owns event_rx, renders to screen)
    let ui_shutdown = shutdown_token.clone();
    let ui_handle = tokio::spawn(async move {
        actors::terminal_ui::run(event_rx, ui_shutdown).await
    });

    // 7. Wait for shutdown signal
    shutdown_token.cancelled().await;

    // 8. Drop event_tx so actors' recv() returns None and they exit
    drop(event_tx);

    // 9. Wait for MIDI monitor actor to finish cleanup
    match midi_handle.await {
        Ok(Ok(())) => {},
        Ok(Err(e)) => eprintln!("MIDI monitor error: {}", e),
        Err(e) => eprintln!("MIDI monitor panicked: {}", e),
    }

    // 10. Wait for UI actor to finish cleanup
    match ui_handle.await {
        Ok(Ok(())) => {},
        Ok(Err(e)) => eprintln!("UI actor error: {}", e),
        Err(e) => eprintln!("UI actor panicked: {}", e),
    }

    Ok(())
}
