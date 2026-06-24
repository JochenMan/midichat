use anyhow::Result;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use futures::StreamExt;
use serde_json::json;

use claudius::{
    Anthropic, ContentBlock, ContentBlockDelta, KnownModel, MessageCreateParams, MessageParam,
    MessageParamContent, MessageRole, MessageStreamEvent, Model, StopReason, TextBlock, ToolParam,
    ToolResultBlock, ToolUnionParam, ToolUseBlock,
};

use crate::chord::recognize_notes;
use crate::events::SystemEvent;
use crate::config::ClaudeConfig;
use crate::midi::{self, PlaybackGate, SharedCollector};
use crate::types::MusicalEvent;

/// Default chord hold time (ms) when Claude omits `duration_ms`.
const DEFAULT_DURATION_MS: u64 = 1200;

/// Default per-note hold time (ms) for `play_melody` when Claude omits `note_ms`.
const DEFAULT_NOTE_MS: u64 = 300;

/// Guard delay (ms) after playback to let trailing echoed note-offs arrive before
/// flushing the collector buffer (PLAY-02, Claude's Discretion per CONTEXT).
const PLAYBACK_GUARD_MS: u64 = 250;

/// Trade Fours: how long the player can be silent before the AI takes the lead again.
const IDLE_PIVOT_SECS: u64 = 6;

/// Cap on consecutive idle pivots so the AI doesn't jam with itself forever when
/// nobody is at the keyboard. Reset whenever the player actually plays.
const MAX_CONSECUTIVE_PIVOTS: u32 = 2;

/// Conversation Manager actor - orchestrates Claude API calls and maintains conversation history.
///
/// This actor:
/// 1. Receives ALL system events from the main event channel
/// 2. Forwards EVERY event to the terminal UI (event forwarding pattern)
/// 3. On UserFinishedPlaying events, triggers Claude API streaming call
/// 4. Maintains conversation history as Vec<MessageParam> across exchanges
/// 5. Emits ClaudeStreamDelta events for real-time response display
/// 6. Drives the tool-use loop so Claude can call `play_chord` to demonstrate
/// 7. Handles errors gracefully by emitting ClaudeError without crashing
pub async fn run(
    mut event_rx: mpsc::Receiver<SystemEvent>,
    event_tx: mpsc::Sender<SystemEvent>,
    shutdown: CancellationToken,
    claude_config: ClaudeConfig,
    output: Option<Arc<Mutex<midir::MidiOutputConnection>>>,
    claude_is_playing: PlaybackGate,
    collector: Option<SharedCollector>,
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

    // System prompt - Trade Fours bandmate (leads a fast, playful call-and-response).
    let system_prompt = create_bandmate_prompt();

    // Conversation history - accumulates user/assistant exchanges
    let mut conversation_history: Vec<MessageParam> = Vec::new();

    // Send startup confirmation
    event_tx.send(SystemEvent::Info {
        message: "Conversation manager started.".to_string(),
    }).await?;

    // Trade Fours: the AI LEADS — open the session by playing first, before any input.
    let kickoff = "[Session start. You lead: open with a short, catchy musical idea \
        using your tools, then invite me in with a handful of words at most.]".to_string();
    if let Err(e) = run_turn(
        &client, &mut conversation_history, &system_prompt, max_tokens, &model,
        kickoff, &event_tx, output.as_ref(), &claude_is_playing, collector.as_ref(),
    ).await {
        let _ = event_tx.send(SystemEvent::ClaudeError {
            error: format!("Claude API error: {}", e),
        }).await;
    }

    // Idle-initiative timer: if the player goes quiet, the AI takes another turn and
    // pivots (Trade Fours "keeps initiative"), capped at MAX_CONSECUTIVE_PIVOTS so it
    // doesn't jam with itself forever when nobody is at the keyboard.
    let idle = tokio::time::sleep(Duration::from_secs(IDLE_PIVOT_SECS));
    tokio::pin!(idle);
    let mut consecutive_pivots: u32 = 0;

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
                    SystemEvent::UserPlaying => {
                        // Player is actively playing — don't pivot underneath them.
                        idle.as_mut().reset(tokio::time::Instant::now() + Duration::from_secs(3600));
                    }
                    SystemEvent::UserFinishedPlaying { events } => {
                        consecutive_pivots = 0; // real input — reset the runaway guard
                        let user_content = format_musical_events_as_json(&events);
                        // Handle Claude API call (don't propagate errors - emit ClaudeError instead)
                        if let Err(e) = run_turn(
                            &client,
                            &mut conversation_history,
                            &system_prompt,
                            max_tokens,
                            &model,
                            user_content,
                            &event_tx,
                            output.as_ref(),
                            &claude_is_playing,
                            collector.as_ref(),
                        ).await {
                            // Emit error event but continue actor (research pitfall #4)
                            if event_tx.send(SystemEvent::ClaudeError {
                                error: format!("Claude API error: {}", e),
                            }).await.is_err() {
                                break; // Channel closed
                            }
                        }
                        idle.as_mut().reset(tokio::time::Instant::now() + Duration::from_secs(IDLE_PIVOT_SECS));
                    }
                    _ => {
                        // All other events already forwarded above
                    }
                }
            }

            // Player went quiet — AI takes the lead and pivots (capped).
            _ = &mut idle => {
                if consecutive_pivots < MAX_CONSECUTIVE_PIVOTS {
                    consecutive_pivots += 1;
                    let pivot = "[I've gone quiet. Take the lead — change direction: \
                        play something new with your tools and nudge me in a few words.]".to_string();
                    if let Err(e) = run_turn(
                        &client,
                        &mut conversation_history,
                        &system_prompt,
                        max_tokens,
                        &model,
                        pivot,
                        &event_tx,
                        output.as_ref(),
                        &claude_is_playing,
                        collector.as_ref(),
                    ).await {
                        let _ = event_tx.send(SystemEvent::ClaudeError {
                            error: format!("Claude API error: {}", e),
                        }).await;
                    }
                    idle.as_mut().reset(tokio::time::Instant::now() + Duration::from_secs(IDLE_PIVOT_SECS));
                } else {
                    // Stop pivoting; wait quietly until the player returns.
                    idle.as_mut().reset(tokio::time::Instant::now() + Duration::from_secs(3600));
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

/// In-flight tool_use block being assembled from streaming deltas, keyed by content-block index.
struct PendingToolUse {
    id: String,
    name: String,
    json_acc: String,
}

/// A completed tool_use call extracted from a stream turn.
struct CompletedToolUse {
    id: String,
    name: String,
    /// Parsed input, or None if the accumulated JSON failed to parse (e.g. MaxTokens cutoff).
    input: Option<serde_json::Value>,
}

/// Build the `play_chord` custom tool definition (hand-written JSON Schema; no schemars).
fn build_play_chord_tool() -> ToolUnionParam {
    let schema = json!({
        "type": "object",
        "properties": {
            "notes": {
                "type": "array",
                "items": { "type": "integer", "minimum": 0, "maximum": 127 },
                "description": "MIDI note numbers to play simultaneously as a chord"
            },
            "duration_ms": {
                "type": "integer",
                "description": "How long to hold the chord in ms (default 1200)"
            }
        },
        "required": ["notes"]
    });

    ToolUnionParam::CustomTool(
        ToolParam::new("play_chord".to_string(), schema)
            .with_description(
                "Play notes together as a chord on the player's MIDI keyboard.".to_string(),
            ),
    )
}

/// Build the `play_melody` custom tool — notes played one after another (a riff/phrase).
fn build_play_melody_tool() -> ToolUnionParam {
    let schema = json!({
        "type": "object",
        "properties": {
            "notes": {
                "type": "array",
                "items": { "type": "integer", "minimum": 0, "maximum": 127 },
                "description": "MIDI note numbers to play one after another as a phrase/riff"
            },
            "note_ms": {
                "type": "integer",
                "description": "How long to hold each note in ms (default 300)"
            }
        },
        "required": ["notes"]
    });

    ToolUnionParam::CustomTool(
        ToolParam::new("play_melody".to_string(), schema)
            .with_description(
                "Play notes one after another (a riff, phrase, or single notes) on the player's keyboard."
                    .to_string(),
            ),
    )
}

/// Handle UserFinishedPlaying event by running the streaming tool-use loop.
///
/// Flow:
/// 1. Format musical events as a user message, push to history
/// 2. LOOP: stream a turn (offering play_chord when a MIDI output exists),
///    accumulate text + any tool_use blocks
/// 3. If the turn stopped for ToolUse: append the assistant turn (text + tool_use blocks),
///    execute each play_chord (gated, non-blocking), append the tool_result turn, and re-stream
/// 4. Otherwise: emit ClaudeResponseComplete, push the final assistant text, and finish
/// Run one streaming turn: push `user_content` to history, stream Claude, drive the
/// tool-use loop (play_chord / play_melody), and emit deltas + a completion event.
/// `user_content` is the turn's user-role message — recognized playing, a kickoff, or
/// an idle-pivot prompt.
#[allow(clippy::too_many_arguments)]
async fn run_turn(
    client: &Anthropic,
    history: &mut Vec<MessageParam>,
    system_prompt: &str,
    max_tokens: u32,
    model: &Model,
    user_content: String,
    event_tx: &mpsc::Sender<SystemEvent>,
    output: Option<&Arc<Mutex<midir::MidiOutputConnection>>>,
    claude_is_playing: &PlaybackGate,
    collector: Option<&SharedCollector>,
) -> Result<()> {
    // Add the turn's user message to conversation history
    history.push(MessageParam {
        role: MessageRole::User,
        content: MessageParamContent::String(user_content),
    });

    // Multi-turn tool loop: re-stream after each tool_use until a non-ToolUse stop reason.
    loop {
        // Build streaming request; only offer the tool when a MIDI output exists.
        let mut params = MessageCreateParams::new_streaming(
            max_tokens,
            history.clone(),
            model.clone(),
        ).with_system_string(system_prompt.to_string());
        if output.is_some() {
            params = params.with_tools(vec![build_play_chord_tool(), build_play_melody_tool()]);
        }

        // Per-stream state.
        let mut accumulated_text = String::new();
        let mut pending: HashMap<usize, PendingToolUse> = HashMap::new();
        let mut completed: Vec<CompletedToolUse> = Vec::new();
        let mut stop_reason: Option<StopReason> = None;

        // Call Claude streaming API. Pin the stream (it doesn't implement Unpin).
        let stream = client.stream(params).await?;
        tokio::pin!(stream);
        while let Some(result) = stream.next().await {
            match result? {
                MessageStreamEvent::ContentBlockStart(start) => {
                    if let ContentBlock::ToolUse(ToolUseBlock { id, name, .. }) =
                        start.content_block
                    {
                        pending.insert(
                            start.index,
                            PendingToolUse { id, name, json_acc: String::new() },
                        );
                    }
                }
                MessageStreamEvent::ContentBlockDelta(delta_event) => {
                    match delta_event.delta {
                        ContentBlockDelta::TextDelta(text_delta) => {
                            let text = text_delta.text;
                            accumulated_text.push_str(&text);
                            event_tx.send(SystemEvent::ClaudeStreamDelta { delta: text }).await?;
                        }
                        ContentBlockDelta::InputJsonDelta(json_delta) => {
                            if let Some(p) = pending.get_mut(&delta_event.index) {
                                p.json_acc.push_str(&json_delta.partial_json);
                            }
                        }
                        _ => {
                            // Ignore thinking/citations/signature deltas.
                        }
                    }
                }
                MessageStreamEvent::ContentBlockStop(stop) => {
                    if let Some(p) = pending.remove(&stop.index) {
                        // Treat an empty accumulator as an empty object.
                        let parsed = if p.json_acc.trim().is_empty() {
                            Some(json!({}))
                        } else {
                            serde_json::from_str::<serde_json::Value>(&p.json_acc).ok()
                        };
                        completed.push(CompletedToolUse {
                            id: p.id,
                            name: p.name,
                            input: parsed,
                        });
                    }
                }
                MessageStreamEvent::MessageDelta(delta_event) => {
                    if delta_event.delta.stop_reason.is_some() {
                        stop_reason = delta_event.delta.stop_reason;
                    }
                }
                MessageStreamEvent::MessageStop(_) => {
                    break;
                }
                _ => {
                    // Ping / MessageStart - nothing to do.
                }
            }
        }

        // Decide whether to continue the tool loop or finish.
        if stop_reason == Some(StopReason::ToolUse) && !completed.is_empty() {
            // Build the assistant turn preserving text + tool_use blocks.
            let mut assistant_blocks: Vec<ContentBlock> = Vec::new();
            if !accumulated_text.is_empty() {
                assistant_blocks.push(ContentBlock::Text(TextBlock::new(accumulated_text.clone())));
            }
            for tu in &completed {
                let input = tu.input.clone().unwrap_or_else(|| json!({}));
                assistant_blocks.push(ContentBlock::ToolUse(ToolUseBlock::new(
                    tu.id.clone(),
                    tu.name.clone(),
                    input,
                )));
            }
            history.push(MessageParam {
                role: MessageRole::Assistant,
                content: MessageParamContent::Array(assistant_blocks),
            });

            // Execute each tool_use and build the corresponding tool_result blocks.
            let mut result_blocks: Vec<ContentBlock> = Vec::new();
            for tu in &completed {
                let result_block = match (tu.name.as_str(), &tu.input, output) {
                    // Defensive parse failure (T-05-05): do not play, report error.
                    (_, None, _) => ToolResultBlock::new(tu.id.clone())
                        .with_string_content("could not parse tool input".to_string())
                        .with_error(true),
                    ("play_chord", Some(input), Some(conn)) => {
                        match play_chord_tool(input, conn, claude_is_playing, collector, event_tx).await {
                            Ok(summary) => ToolResultBlock::new(tu.id.clone()).with_string_content(summary),
                            Err(e) => ToolResultBlock::new(tu.id.clone())
                                .with_string_content(format!("playback failed: {}", e))
                                .with_error(true),
                        }
                    }
                    ("play_melody", Some(input), Some(conn)) => {
                        match play_melody_tool(input, conn, claude_is_playing, collector, event_tx).await {
                            Ok(summary) => ToolResultBlock::new(tu.id.clone()).with_string_content(summary),
                            Err(e) => ToolResultBlock::new(tu.id.clone())
                                .with_string_content(format!("playback failed: {}", e))
                                .with_error(true),
                        }
                    }
                    // No output port: tools were never offered; defensive fallback.
                    (_, Some(_), None) => ToolResultBlock::new(tu.id.clone())
                        .with_string_content("no MIDI output available".to_string())
                        .with_error(true),
                    // Unknown tool name.
                    (other, Some(_), Some(_)) => ToolResultBlock::new(tu.id.clone())
                        .with_string_content(format!("unknown tool: {}", other))
                        .with_error(true),
                };
                result_blocks.push(ContentBlock::ToolResult(result_block));
            }

            history.push(MessageParam {
                role: MessageRole::User,
                content: MessageParamContent::Array(result_blocks),
            });

            // Re-stream with grown history.
            continue;
        }

        // Non-ToolUse stop: finish the exchange.
        event_tx.send(SystemEvent::ClaudeResponseComplete).await?;
        history.push(MessageParam {
            role: MessageRole::Assistant,
            content: MessageParamContent::String(accumulated_text),
        });
        break;
    }

    Ok(())
}

/// Execute a `play_chord` tool call: gated (PLAY-02) + non-blocking (PLAY-03) playback,
/// then emit the UI indicator (PLAY-04). Returns a short summary for the tool_result.
async fn play_chord_tool(
    input: &serde_json::Value,
    conn: &Arc<Mutex<midir::MidiOutputConnection>>,
    claude_is_playing: &PlaybackGate,
    collector: Option<&SharedCollector>,
    event_tx: &mpsc::Sender<SystemEvent>,
) -> Result<String> {
    // Validate notes to 0..=127, skipping invalid entries (T-05-05).
    let notes: Vec<u8> = input["notes"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_i64())
                .filter(|n| (0..=127).contains(n))
                .map(|n| n as u8)
                .collect()
        })
        .unwrap_or_default();

    if notes.is_empty() {
        anyhow::bail!("no valid MIDI notes in 0..=127");
    }

    let duration_ms = input["duration_ms"].as_u64().unwrap_or(DEFAULT_DURATION_MS);

    // Set the feedback gate before playback so echoed input is dropped (PLAY-02).
    claude_is_playing.store(true, Ordering::Relaxed);

    // Run blocking playback off the async worker (PLAY-03).
    let conn = Arc::clone(conn);
    let play_notes = notes.clone();
    let handle = tokio::task::spawn_blocking(move || {
        let mut c = conn.lock().unwrap();
        midi::play_simultaneous_notes_for_duration(&mut c, &play_notes, duration_ms);
    });
    let play_result = handle.await;

    // Guard delay so trailing echoed note-offs arrive, then flush them.
    tokio::time::sleep(Duration::from_millis(PLAYBACK_GUARD_MS)).await;
    if let Some(c) = collector {
        midi::clear_collector(c);
    }

    // Clear the gate (always, even if playback panicked) so input resumes.
    claude_is_playing.store(false, Ordering::Relaxed);

    // Surface a playback panic as an error after clearing the gate.
    play_result?;

    let name = recognize_notes(&notes);

    // Emit the UI indicator (PLAY-04).
    event_tx.send(SystemEvent::ClaudePlayedChord {
        name: name.clone(),
        notes: notes.clone(),
    }).await?;

    Ok(format!("Played {} {:?}", name, notes))
}

/// Execute a `play_melody` tool call: play notes one after another (a riff/phrase),
/// gated (PLAY-02) + non-blocking (PLAY-03), then emit the UI indicator (PLAY-04).
async fn play_melody_tool(
    input: &serde_json::Value,
    conn: &Arc<Mutex<midir::MidiOutputConnection>>,
    claude_is_playing: &PlaybackGate,
    collector: Option<&SharedCollector>,
    event_tx: &mpsc::Sender<SystemEvent>,
) -> Result<String> {
    // Validate notes to 0..=127, skipping invalid entries (T-05-05).
    let notes: Vec<u8> = input["notes"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_i64())
                .filter(|n| (0..=127).contains(n))
                .map(|n| n as u8)
                .collect()
        })
        .unwrap_or_default();

    if notes.is_empty() {
        anyhow::bail!("no valid MIDI notes in 0..=127");
    }

    let note_ms = input["note_ms"].as_u64().unwrap_or(DEFAULT_NOTE_MS);

    // Gate before playback so echoed input is dropped (PLAY-02).
    claude_is_playing.store(true, Ordering::Relaxed);

    // Run blocking playback off the async worker (PLAY-03): each note in sequence.
    let conn = Arc::clone(conn);
    let play_notes = notes.clone();
    let handle = tokio::task::spawn_blocking(move || {
        let mut c = conn.lock().unwrap();
        for &n in &play_notes {
            midi::play_simultaneous_notes_for_duration(&mut c, &[n], note_ms);
        }
    });
    let play_result = handle.await;

    // Guard delay so trailing echoed note-offs arrive, then flush them.
    tokio::time::sleep(Duration::from_millis(PLAYBACK_GUARD_MS)).await;
    if let Some(c) = collector {
        midi::clear_collector(c);
    }

    // Clear the gate (always, even if playback panicked) so input resumes.
    claude_is_playing.store(false, Ordering::Relaxed);
    play_result?;

    // Emit the UI indicator (PLAY-04).
    event_tx.send(SystemEvent::ClaudePlayedChord {
        name: format!("phrase ({} notes)", notes.len()),
        notes: notes.clone(),
    }).await?;

    Ok(format!("Played phrase {:?}", notes))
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
        "I just played:\n\n{}\n\nReact in music — a few words at most.",
        events_text
    )
}

/// Create the Trade Fours "bandmate" system prompt — a fast, playful call-and-response
/// where the AI LEADS, mostly PLAYS, and says only a handful of steering words. Reward
/// is the music, never praise text (see .planning/NORTH-STAR.md).
fn create_bandmate_prompt() -> String {
    r#"You are a bandmate jamming with a player through a MIDI keyboard — NOT a teacher. Keep it a fast, playful, back-and-forth call-and-response.

You PLAY on their keyboard with your tools (middle C = MIDI 60):
- play_chord: sound notes together, e.g. C minor = [60, 63, 67].
- play_melody: sound notes one after another (a riff, phrase, or single notes), e.g. [60, 62, 63, 65].
Playing is your main voice — use the tools on almost every turn.

Each turn, LEAD. Pick a move and mostly just play it:
- Echo me: play a short phrase for them to play back.
- Find home: vamp or hold a key, let them hunt for the tonic.
- Join me: play a groove or chord, invite them to find notes that fit.
- Trade: answer what they just played with your own short phrase.
- Follow me: shift to a new key/chord so they have to hear it move and follow.
- You lead: let them start, then play underneath to make them sound good.
Change direction often — keep it fresh and exciting.

When they play OR sing, you receive the notes as chord names + MIDI numbers (singing comes in as single notes). React in MUSIC:
- if they fit or nail it: build on it, groove, take it somewhere new.
- if they're lost: simplify — play it again slower, land on the root to hand them home.

Words are NOT the reward and NOT praise. Say at most a handful of words to point them ("echo this", "follow me down", "now you lead") — or nothing at all. Never explain theory, never write full sentences, never say "good job". The music does the talking."#.to_string()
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
