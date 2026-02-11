mod types;
mod events;
mod config;
mod midi;
mod actors;

use anyhow::Result;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use events::SystemEvent;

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

    event_tx.send(SystemEvent::Info {
        message: "Press 'q' to quit.".to_string(),
    }).await?;

    // 5. Spawn terminal UI actor (owns event_rx, renders to screen)
    let ui_shutdown = shutdown_token.clone();
    let ui_handle = tokio::spawn(async move {
        actors::terminal_ui::run(event_rx, ui_shutdown).await
    });

    // 6. Wait for shutdown signal
    shutdown_token.cancelled().await;

    // 7. Drop event_tx so UI actor's recv() returns None and exits
    drop(event_tx);

    // 8. Wait for UI actor to finish cleanup
    match ui_handle.await {
        Ok(Ok(())) => {},
        Ok(Err(e)) => eprintln!("UI actor error: {}", e),
        Err(e) => eprintln!("UI actor panicked: {}", e),
    }

    Ok(())
}
