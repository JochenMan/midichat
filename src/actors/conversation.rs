use anyhow::Result;
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use futures::StreamExt;
use serde_json::{json, Value};

use crate::chord::recognize_notes;
use crate::config::LlmConfig;
use crate::events::SystemEvent;
use crate::llm::{LlmClient, ToolCallAccum, DEFAULT_BASE_URL, DEFAULT_MODEL};
use crate::midi::{self, PlaybackGate, SharedCollector};
use crate::types::MusicalEvent;

/// Default chord hold time (ms) when the model omits `duration_ms`.
const DEFAULT_DURATION_MS: u64 = 1200;

/// Default per-note hold time (ms) for `play_melody` when the model omits `note_ms`.
const DEFAULT_NOTE_MS: u64 = 300;

/// Guard delay (ms) after playback to let trailing echoed note-offs arrive before
/// flushing the collector buffer (PLAY-02, Claude's Discretion per CONTEXT).
const PLAYBACK_GUARD_MS: u64 = 250;

/// Trade Fours: how long the player can be silent before the AI takes the lead again.
const IDLE_PIVOT_SECS: u64 = 6;

/// Cap on consecutive idle pivots so the AI doesn't jam with itself forever when
/// nobody is at the keyboard. Reset whenever the player actually plays.
const MAX_CONSECUTIVE_PIVOTS: u32 = 2;

/// Conversation Manager actor — drives a provider-agnostic (OpenAI-compatible) LLM in a
/// fast call-and-response, with a tool-use loop so the model can play via MIDI.
///
/// This actor:
/// 1. Forwards EVERY inbound event to the terminal UI (event forwarding pattern)
/// 2. Leads (Trade Fours): plays first on start, and pivots when the player goes quiet
/// 3. On UserFinishedPlaying (played OR sung), runs a streaming turn
/// 4. Maintains conversation history as OpenAI role messages (Vec<Value>)
/// 5. Emits ClaudeStreamDelta for real-time text, runs the tool loop for play_chord/play_melody
/// 6. Handles errors gracefully by emitting ClaudeError without crashing
#[allow(clippy::too_many_arguments)]
pub async fn run(
    mut event_rx: mpsc::Receiver<SystemEvent>,
    event_tx: mpsc::Sender<SystemEvent>,
    shutdown: CancellationToken,
    llm_config: LlmConfig,
    output: Option<Arc<Mutex<midir::MidiOutputConnection>>>,
    claude_is_playing: PlaybackGate,
    collector: Option<SharedCollector>,
) -> Result<()> {
    // Build the LLM client (OpenAI-compatible; default endpoint = OpenRouter).
    let client = LlmClient::new(
        llm_config.api_key.clone(),
        llm_config.base_url.clone().unwrap_or_else(|| DEFAULT_BASE_URL.to_string()),
        llm_config.model.clone().unwrap_or_else(|| DEFAULT_MODEL.to_string()),
        llm_config.max_tokens.unwrap_or(1024),
    );

    let system_prompt = create_bandmate_prompt();

    // Conversation history as OpenAI role messages (user / assistant / tool).
    let mut history: Vec<Value> = Vec::new();

    event_tx.send(SystemEvent::Info {
        message: format!("Conversation manager started (model: {}).", client.model),
    }).await?;

    // Trade Fours: the AI LEADS — open the session by playing first, before any input.
    let kickoff = "[Session start. You lead: open with a short, catchy musical idea \
        using your tools, then invite me in with a handful of words at most.]".to_string();
    if let Err(e) = run_turn(
        &client, &mut history, &system_prompt, kickoff, &event_tx,
        output.as_ref(), &claude_is_playing, collector.as_ref(),
    ).await {
        let _ = event_tx.send(SystemEvent::ClaudeError {
            error: format!("LLM error: {}", e),
        }).await;
    }

    // Idle-initiative timer: if the player goes quiet, the AI takes another turn and
    // pivots, capped at MAX_CONSECUTIVE_PIVOTS so it doesn't jam alone forever.
    let idle = tokio::time::sleep(Duration::from_secs(IDLE_PIVOT_SECS));
    tokio::pin!(idle);
    let mut consecutive_pivots: u32 = 0;

    loop {
        tokio::select! {
            Some(event) = event_rx.recv() => {
                // CRITICAL: Forward ALL events to terminal UI
                if event_tx.send(event.clone()).await.is_err() {
                    break; // Channel closed
                }

                match event {
                    SystemEvent::UserPlaying => {
                        // Player is actively playing — don't pivot underneath them.
                        idle.as_mut().reset(tokio::time::Instant::now() + Duration::from_secs(3600));
                    }
                    SystemEvent::UserFinishedPlaying { events } => {
                        consecutive_pivots = 0;
                        let user_content = format_musical_events_as_json(&events);
                        if let Err(e) = run_turn(
                            &client, &mut history, &system_prompt, user_content, &event_tx,
                            output.as_ref(), &claude_is_playing, collector.as_ref(),
                        ).await {
                            if event_tx.send(SystemEvent::ClaudeError {
                                error: format!("LLM error: {}", e),
                            }).await.is_err() {
                                break;
                            }
                        }
                        idle.as_mut().reset(tokio::time::Instant::now() + Duration::from_secs(IDLE_PIVOT_SECS));
                    }
                    _ => {}
                }
            }

            // Player went quiet — AI takes the lead and pivots (capped).
            _ = &mut idle => {
                if consecutive_pivots < MAX_CONSECUTIVE_PIVOTS {
                    consecutive_pivots += 1;
                    let pivot = "[I've gone quiet. Take the lead — change direction: \
                        play something new with your tools and nudge me in a few words.]".to_string();
                    if let Err(e) = run_turn(
                        &client, &mut history, &system_prompt, pivot, &event_tx,
                        output.as_ref(), &claude_is_playing, collector.as_ref(),
                    ).await {
                        let _ = event_tx.send(SystemEvent::ClaudeError {
                            error: format!("LLM error: {}", e),
                        }).await;
                    }
                    idle.as_mut().reset(tokio::time::Instant::now() + Duration::from_secs(IDLE_PIVOT_SECS));
                } else {
                    idle.as_mut().reset(tokio::time::Instant::now() + Duration::from_secs(3600));
                }
            }

            _ = shutdown.cancelled() => {
                break;
            }
        }
    }

    Ok(())
}

/// Run one streaming turn: push `user_content` to history, stream the model, drive the
/// OpenAI tool-call loop (play_chord / play_melody), and emit text deltas + completion.
#[allow(clippy::too_many_arguments)]
async fn run_turn(
    client: &LlmClient,
    history: &mut Vec<Value>,
    system_prompt: &str,
    user_content: String,
    event_tx: &mpsc::Sender<SystemEvent>,
    output: Option<&Arc<Mutex<midir::MidiOutputConnection>>>,
    claude_is_playing: &PlaybackGate,
    collector: Option<&SharedCollector>,
) -> Result<()> {
    history.push(json!({ "role": "user", "content": user_content }));

    // Offer the tools only when a MIDI output exists.
    let tools: Vec<Value> = if output.is_some() {
        vec![build_play_chord_tool(), build_play_melody_tool()]
    } else {
        Vec::new()
    };

    // Multi-turn tool loop: re-stream after each batch of tool calls until the model
    // finishes with plain text (no tool calls).
    loop {
        let resp = client.stream(system_prompt, history, &tools).await?;
        let mut stream = resp.bytes_stream();

        let mut buf: Vec<u8> = Vec::new();
        let mut text = String::new();
        let mut tool_calls: BTreeMap<u64, ToolCallAccum> = BTreeMap::new();
        let mut done = false;

        while let Some(chunk) = stream.next().await {
            buf.extend_from_slice(&chunk?);

            // Process complete SSE events (separated by a blank line).
            while let Some(pos) = find_subslice(&buf, b"\n\n") {
                let event_bytes: Vec<u8> = buf.drain(..pos + 2).collect();
                let event = String::from_utf8_lossy(&event_bytes[..event_bytes.len() - 2]);

                for line in event.lines() {
                    let line = line.trim_start();
                    let Some(data) = line.strip_prefix("data:") else { continue };
                    let data = data.trim();
                    if data.is_empty() {
                        continue;
                    }
                    if data == "[DONE]" {
                        done = true;
                        break;
                    }
                    let Ok(v) = serde_json::from_str::<Value>(data) else { continue };
                    let choice = &v["choices"][0];

                    if let Some(c) = choice["delta"]["content"].as_str() {
                        if !c.is_empty() {
                            text.push_str(c);
                            event_tx.send(SystemEvent::ClaudeStreamDelta { delta: c.to_string() }).await?;
                        }
                    }
                    if let Some(tcs) = choice["delta"]["tool_calls"].as_array() {
                        for tc in tcs {
                            let idx = tc["index"].as_u64().unwrap_or(0);
                            let acc = tool_calls.entry(idx).or_default();
                            if let Some(id) = tc["id"].as_str() {
                                acc.id.push_str(id);
                            }
                            if let Some(n) = tc["function"]["name"].as_str() {
                                acc.name.push_str(n);
                            }
                            if let Some(a) = tc["function"]["arguments"].as_str() {
                                acc.args.push_str(a);
                            }
                        }
                    }
                }
                if done {
                    break;
                }
            }
            if done {
                break;
            }
        }

        if tool_calls.is_empty() {
            // Plain text turn — finish the exchange.
            event_tx.send(SystemEvent::ClaudeResponseComplete).await?;
            history.push(json!({ "role": "assistant", "content": text }));
            break;
        }

        // Tool-call turn: append the assistant message preserving the tool calls...
        let calls: Vec<ToolCallAccum> = tool_calls.into_values().collect();
        let assistant_tool_calls: Vec<Value> = calls
            .iter()
            .map(|c| {
                json!({
                    "id": c.id,
                    "type": "function",
                    "function": { "name": c.name, "arguments": c.args }
                })
            })
            .collect();
        history.push(json!({
            "role": "assistant",
            "content": if text.is_empty() { Value::Null } else { Value::String(text.clone()) },
            "tool_calls": assistant_tool_calls,
        }));

        // ...execute each tool and append a tool result message.
        for c in &calls {
            let parsed: Option<Value> = serde_json::from_str(&c.args).ok();
            let result = match (c.name.as_str(), parsed.as_ref(), output) {
                (_, None, _) => "could not parse tool input".to_string(),
                ("play_chord", Some(input), Some(conn)) => {
                    match play_chord_tool(input, conn, claude_is_playing, collector, event_tx).await {
                        Ok(s) => s,
                        Err(e) => format!("playback failed: {}", e),
                    }
                }
                ("play_melody", Some(input), Some(conn)) => {
                    match play_melody_tool(input, conn, claude_is_playing, collector, event_tx).await {
                        Ok(s) => s,
                        Err(e) => format!("playback failed: {}", e),
                    }
                }
                (_, Some(_), None) => "no MIDI output available".to_string(),
                (other, Some(_), Some(_)) => format!("unknown tool: {}", other),
            };
            history.push(json!({
                "role": "tool",
                "tool_call_id": c.id,
                "content": result,
            }));
        }

        // Re-stream with the grown history.
    }

    Ok(())
}

/// Find the first occurrence of `needle` in `haystack`.
fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// Build the `play_chord` tool (OpenAI function format; notes sounded together).
fn build_play_chord_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "play_chord",
            "description": "Play notes together as a chord on the player's MIDI keyboard.",
            "parameters": {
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
            }
        }
    })
}

/// Build the `play_melody` tool (OpenAI function format; notes one after another).
fn build_play_melody_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "play_melody",
            "description": "Play notes one after another (a riff, phrase, or single notes) on the player's keyboard.",
            "parameters": {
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
            }
        }
    })
}

/// Execute a `play_chord` tool call: gated (PLAY-02) + non-blocking (PLAY-03) playback,
/// then emit the UI indicator (PLAY-04). Returns a short summary for the tool result.
async fn play_chord_tool(
    input: &Value,
    conn: &Arc<Mutex<midir::MidiOutputConnection>>,
    claude_is_playing: &PlaybackGate,
    collector: Option<&SharedCollector>,
    event_tx: &mpsc::Sender<SystemEvent>,
) -> Result<String> {
    let notes = parse_notes(input);
    if notes.is_empty() {
        anyhow::bail!("no valid MIDI notes in 0..=127");
    }
    let duration_ms = input["duration_ms"].as_u64().unwrap_or(DEFAULT_DURATION_MS);

    claude_is_playing.store(true, Ordering::Relaxed);
    let conn = Arc::clone(conn);
    let play_notes = notes.clone();
    let handle = tokio::task::spawn_blocking(move || {
        let mut c = conn.lock().unwrap();
        midi::play_simultaneous_notes_for_duration(&mut c, &play_notes, duration_ms);
    });
    let play_result = handle.await;

    tokio::time::sleep(Duration::from_millis(PLAYBACK_GUARD_MS)).await;
    if let Some(c) = collector {
        midi::clear_collector(c);
    }
    claude_is_playing.store(false, Ordering::Relaxed);
    play_result?;

    let name = recognize_notes(&notes);
    event_tx.send(SystemEvent::ClaudePlayedChord {
        name: name.clone(),
        notes: notes.clone(),
    }).await?;
    Ok(format!("Played {} {:?}", name, notes))
}

/// Execute a `play_melody` tool call: notes one after another, gated + non-blocking.
async fn play_melody_tool(
    input: &Value,
    conn: &Arc<Mutex<midir::MidiOutputConnection>>,
    claude_is_playing: &PlaybackGate,
    collector: Option<&SharedCollector>,
    event_tx: &mpsc::Sender<SystemEvent>,
) -> Result<String> {
    let notes = parse_notes(input);
    if notes.is_empty() {
        anyhow::bail!("no valid MIDI notes in 0..=127");
    }
    let note_ms = input["note_ms"].as_u64().unwrap_or(DEFAULT_NOTE_MS);

    claude_is_playing.store(true, Ordering::Relaxed);
    let conn = Arc::clone(conn);
    let play_notes = notes.clone();
    let handle = tokio::task::spawn_blocking(move || {
        let mut c = conn.lock().unwrap();
        for &n in &play_notes {
            midi::play_simultaneous_notes_for_duration(&mut c, &[n], note_ms);
        }
    });
    let play_result = handle.await;

    tokio::time::sleep(Duration::from_millis(PLAYBACK_GUARD_MS)).await;
    if let Some(c) = collector {
        midi::clear_collector(c);
    }
    claude_is_playing.store(false, Ordering::Relaxed);
    play_result?;

    event_tx.send(SystemEvent::ClaudePlayedChord {
        name: format!("phrase ({} notes)", notes.len()),
        notes: notes.clone(),
    }).await?;
    Ok(format!("Played phrase {:?}", notes))
}

/// Parse and validate `input["notes"]` to MIDI numbers in 0..=127, skipping invalid ones.
fn parse_notes(input: &Value) -> Vec<u8> {
    input["notes"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_i64())
                .filter(|n| (0..=127).contains(n))
                .map(|n| n as u8)
                .collect()
        })
        .unwrap_or_default()
}

/// Format played/sung events as a short user message for the model.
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
