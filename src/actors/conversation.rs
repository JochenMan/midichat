use anyhow::Result;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use futures::StreamExt;

use claudius::{
    Anthropic, ContentBlockDelta, KnownModel, MessageCreateParams, MessageParam,
    MessageParamContent, MessageRole, MessageStreamEvent, Model,
};

use crate::chord::recognize_notes;
use crate::events::SystemEvent;
use crate::config::ClaudeConfig;
use crate::types::MusicalEvent;

/// Conversation Manager actor - orchestrates Claude API calls and maintains conversation history.
///
/// This actor:
/// 1. Receives ALL system events from the main event channel
/// 2. Forwards EVERY event to the terminal UI (event forwarding pattern)
/// 3. On UserFinishedPlaying events, triggers Claude API streaming call
/// 4. Maintains conversation history as Vec<MessageParam> across exchanges
/// 5. Emits ClaudeStreamDelta events for real-time response display
/// 6. Handles errors gracefully by emitting ClaudeError without crashing
pub async fn run(
    mut event_rx: mpsc::Receiver<SystemEvent>,
    event_tx: mpsc::Sender<SystemEvent>,
    shutdown: CancellationToken,
    claude_config: ClaudeConfig,
) -> Result<()> {
    // Initialize Claude API client
    let client = match Anthropic::new(Some(claude_config.api_key.clone())) {
        Ok(client) => client,
        Err(e) => {
            event_tx.send(SystemEvent::ClaudeError {
                error: format!("Failed to initialize Claude client: {}", e),
            }).await?;
            return Err(e.into());
        }
    };

    // Parse model configuration (default to Sonnet 4.5)
    let model = if let Some(model_str) = &claude_config.model {
        parse_model(model_str)
    } else {
        Model::Custom("claude-sonnet-4-5-20250929".to_string())
    };

    // Max tokens configuration (default to 1024)
    let max_tokens = claude_config.max_tokens.unwrap_or(1024);

    // System prompt - music teacher persona
    let system_prompt = create_music_teacher_prompt();

    // Conversation history - accumulates user/assistant exchanges
    let mut conversation_history: Vec<MessageParam> = Vec::new();

    // Send startup confirmation
    event_tx.send(SystemEvent::Info {
        message: "Conversation manager started.".to_string(),
    }).await?;

    // Actor event loop
    loop {
        tokio::select! {
            // Receive events from main channel
            Some(event) = event_rx.recv() => {
                // CRITICAL: Forward ALL events to terminal UI
                // This maintains the display pipeline even when conversation manager
                // is the primary event consumer (research Pattern 1)
                if event_tx.send(event.clone()).await.is_err() {
                    break; // Channel closed
                }

                // Process specific events
                match event {
                    SystemEvent::UserFinishedPlaying { events } => {
                        // Handle Claude API call (don't propagate errors - emit ClaudeError instead)
                        if let Err(e) = handle_user_playing(
                            &client,
                            &mut conversation_history,
                            &system_prompt,
                            max_tokens,
                            &model,
                            events,
                            &event_tx,
                        ).await {
                            // Emit error event but continue actor (research pitfall #4)
                            if event_tx.send(SystemEvent::ClaudeError {
                                error: format!("Claude API error: {}", e),
                            }).await.is_err() {
                                break; // Channel closed
                            }
                        }
                    }
                    _ => {
                        // All other events already forwarded above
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
}

/// Handle UserFinishedPlaying event by calling Claude streaming API.
///
/// Flow:
/// 1. Format musical events as JSON user message
/// 2. Add user message to history
/// 3. Create streaming request with current history
/// 4. Process stream, emitting deltas to terminal UI
/// 5. On success, add assistant response to history
/// 6. On error, return Err (caller emits ClaudeError event)
async fn handle_user_playing(
    client: &Anthropic,
    history: &mut Vec<MessageParam>,
    system_prompt: &str,
    max_tokens: u32,
    model: &Model,
    musical_events: Vec<MusicalEvent>,
    event_tx: &mpsc::Sender<SystemEvent>,
) -> Result<()> {
    // Format musical events as JSON (research Pattern 3)
    let user_content = format_musical_events_as_json(&musical_events);

    // Add user message to conversation history
    history.push(MessageParam {
        role: MessageRole::User,
        content: MessageParamContent::String(user_content),
    });

    // Create streaming request parameters
    let params = MessageCreateParams::new_streaming(
        max_tokens,
        history.clone(),
        model.clone(),
    ).with_system_string(system_prompt.to_string());

    // Call Claude streaming API
    let stream = client.stream(params).await?;
    let mut accumulated_text = String::new();

    // Process stream events (research Pattern 2)
    // Pin the stream to allow calling .next() (stream doesn't implement Unpin)
    tokio::pin!(stream);
    while let Some(result) = stream.next().await {
        match result? {
            MessageStreamEvent::ContentBlockDelta(delta_event) => {
                // Extract text delta from content block delta
                if let ContentBlockDelta::TextDelta(text_delta) = delta_event.delta {
                    let text = text_delta.text;
                    accumulated_text.push_str(&text);

                    // Emit streaming delta to terminal UI
                    event_tx.send(SystemEvent::ClaudeStreamDelta {
                        delta: text,
                    }).await?;
                }
            }
            MessageStreamEvent::MessageStop(_) => {
                // Stream complete - emit completion event
                event_tx.send(SystemEvent::ClaudeResponseComplete).await?;
                break;
            }
            _ => {
                // Ignore other event types (research pitfall #3)
            }
        }
    }

    // Add assistant response to conversation history (research pitfall #4 - only on success)
    history.push(MessageParam {
        role: MessageRole::Assistant,
        content: MessageParamContent::String(accumulated_text),
    });

    Ok(())
}

/// Format musical events as human-readable text for Claude API input.
///
/// Includes chord names alongside MIDI note numbers so Claude has both
/// the recognized chord name (for quick understanding) and raw MIDI data
/// (for precise analysis). Short rests (< 500ms) are filtered as polling artifacts.
fn format_musical_events_as_json(events: &[MusicalEvent]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for event in events {
        match event {
            MusicalEvent::Notes { notes, duration_ms } => {
                let name = recognize_notes(notes);
                parts.push(format!("- {} {:?} ({}ms)", name, notes, duration_ms));
            }
            MusicalEvent::Rest { duration_ms } => {
                if *duration_ms >= 500 {
                    parts.push(format!("- rest ({}ms)", duration_ms));
                }
            }
        }
    }
    let events_text = if parts.is_empty() {
        "some notes".to_string()
    } else {
        parts.join("\n")
    };
    format!(
        "I just played these musical events:\n\n{}\n\nPlease respond as my piano teacher.",
        events_text
    )
}

/// Create music teacher system prompt.
///
/// Defines Claude's persona, role, and response format expectations
/// (research Pattern 4).
fn create_music_teacher_prompt() -> String {
    r#"You are a jazz piano teacher having a real-time conversation through MIDI. The student plays something on their keyboard and you receive chord names with MIDI note numbers and durations — for example "C major [60, 64, 67] (500ms)".

Your job:
- Identify what they played: chord quality, voicing, key context (e.g., "Dm7 — that's a ii chord in C major")
- Teach chord progressions: ii-V-I, circle of fifths, turnarounds, tritone substitutions
- Connect what they just played to what they played before — build on the conversation
- Suggest what to play next: "Now try the V7 — G7 would be [67, 71, 74, 77]"
- When suggesting chords, include the MIDI note numbers so they know exactly what to play
- Explain the theory: why progressions work, voice leading, common patterns

Keep responses short (2-4 sentences). Be direct, not cheesy. Talk like a musician, not a motivational poster. Skip the praise unless they do something genuinely interesting."#.to_string()
}

/// Parse model string into claudius Model enum.
///
/// Supports common model names and full model IDs. Defaults to Sonnet 4.5.
fn parse_model(model_str: &str) -> Model {
    match model_str.to_lowercase().as_str() {
        "sonnet" | "sonnet-4.5" => Model::Custom("claude-sonnet-4-5-20250929".to_string()),
        "haiku" | "haiku-4.5" => Model::Custom("claude-haiku-4-5-20251001".to_string()),
        "opus" | "opus-4.6" => Model::Custom("claude-opus-4-6".to_string()),
        "sonnet-4" => Model::Known(KnownModel::ClaudeSonnet420250514),
        "opus-4" => Model::Known(KnownModel::ClaudeOpus40),
        "haiku-3.5" => Model::Known(KnownModel::Claude35HaikuLatest),
        _ => {
            // Treat as a full model ID string (e.g., "claude-sonnet-4-5-20250929")
            Model::Custom(model_str.to_string())
        }
    }
}
