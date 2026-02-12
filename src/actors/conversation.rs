use anyhow::Result;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use futures::StreamExt;

use claudius::{
    Anthropic, ContentBlockDelta, KnownModel, MessageCreateParams, MessageParam,
    MessageParamContent, MessageRole, MessageStreamEvent, Model,
};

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

    // Parse model configuration (default to Sonnet 3.7 latest)
    let model = if let Some(model_str) = &claude_config.model {
        parse_model(model_str)
    } else {
        Model::Known(KnownModel::Claude37SonnetLatest)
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

/// Format musical events as JSON for Claude API input.
///
/// Converts MusicalEvent Vec into Claude-understandable structured format
/// with clear context about the data structure (research Pattern 3).
fn format_musical_events_as_json(events: &[MusicalEvent]) -> String {
    // Use serde_json for proper escaping and formatting
    let json = serde_json::to_string_pretty(&events)
        .unwrap_or_else(|_| "[]".to_string());

    format!(
        "I just played these musical events:\n\n```json\n{}\n```\n\nPlease respond as my piano teacher.",
        json
    )
}

/// Create music teacher system prompt.
///
/// Defines Claude's persona, role, and response format expectations
/// (research Pattern 4).
fn create_music_teacher_prompt() -> String {
    r#"You are a supportive and knowledgeable piano teacher. The user is learning piano and will play notes/chords, which you'll receive as JSON arrays of MIDI note numbers with durations.

Your role:
- Recognize what they played (e.g., "That's a C major chord!")
- Provide encouraging, specific feedback
- Suggest next steps or improvements when appropriate
- Keep responses concise (1-3 sentences typically)
- Be conversational and warm

Musical context:
- MIDI note 60 = Middle C
- Notes are integers 0-127
- Durations are in milliseconds
- A "chord" is multiple notes played simultaneously

Response style:
- Write in flowing prose, not bullet points
- Be encouraging and specific
- Keep it conversational"#.to_string()
}

/// Parse model string into claudius Model enum.
///
/// Supports common model names, defaults to Sonnet 3.7 latest on unknown.
fn parse_model(model_str: &str) -> Model {
    match model_str.to_lowercase().as_str() {
        "opus" | "opus-4" | "claude-4-opus" => Model::Known(KnownModel::Claude4Opus20250514),
        "sonnet" | "sonnet-4" | "claude-4-sonnet" => Model::Known(KnownModel::Claude4Sonnet20250514),
        "sonnet-3.7" | "claude-3-7-sonnet" => Model::Known(KnownModel::Claude37SonnetLatest),
        "sonnet-3.5" | "claude-3-5-sonnet" => Model::Known(KnownModel::Claude35SonnetLatest),
        "haiku" | "haiku-3.5" | "claude-3-5-haiku" => Model::Known(KnownModel::Claude35HaikuLatest),
        _ => {
            eprintln!("Unknown model '{}', defaulting to Sonnet 3.7", model_str);
            Model::Known(KnownModel::Claude37SonnetLatest)
        }
    }
}
