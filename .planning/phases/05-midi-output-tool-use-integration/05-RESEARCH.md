# Phase 5 Research: MIDI Output & Tool Use Integration

**Researched:** 2026-06-23
**Confidence:** HIGH (claudius 0.16.0 API verified against vendored crate source, not docs)
**Requirements:** PLAY-01, PLAY-02, PLAY-03, PLAY-04

## Summary

Phase 5 wires Claude's tool use into the existing streaming conversation loop so Claude
can play chords on the user's MIDI keyboard. All required pieces exist:

- **Playback engine** already exists in `midi.rs` (`play_simultaneous_notes_for_duration`,
  `play_musical_events`) but is **not wired to any actor** — there is no `MidiOutputConnection`
  created anywhere today.
- **Chord naming** already exists (`chord::recognize_notes(&[u8]) -> String`) — reuse it to
  label what Claude plays ("Claude played: Dm7") for both the UI and the tool_result text.
- **claudius 0.16.0 supports custom tools and streaming tool events** — confirmed by reading
  the crate source. No version bump needed.

**No new dependencies.** The tool input schema is a small hand-written `serde_json::Value`
(claudius `ToolParam` takes a raw JSON-Schema `Value`), so `schemars` is **not** needed.
`recognize_notes()` covers naming, so no extra `music-note` usage is needed.

## Verified claudius 0.16.0 tool-use API

All types below are confirmed present in claudius 0.16.0 source.

### Defining the tool (request side)

```rust
use claudius::{ToolParam, ToolUnionParam, MessageCreateParams};
use serde_json::json;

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
            "description": "How long to hold the chord, in milliseconds (default 1200)"
        }
    },
    "required": ["notes"]
});

let play_chord = ToolUnionParam::CustomTool(
    ToolParam::new("play_chord".to_string(), schema)
        .with_description("Play a chord ... on the student's MIDI keyboard to demonstrate.".to_string())
);

let params = MessageCreateParams::new_streaming(max_tokens, history.clone(), model.clone())
    .with_system_string(system_prompt.to_string())
    .with_tools(vec![play_chord]);          // <-- attach tools
    // optional: .with_tool_choice(ToolChoice::auto())
```

- `ToolParam { input_schema: serde_json::Value, name: String, cache_control, description }`
  — constructor `ToolParam::new(name, input_schema)`, builder `.with_description(..)`.
- `ToolUnionParam::CustomTool(ToolParam)` — also `ToolUnionParam::new_custom_tool(name, schema)`.
- `MessageCreateParams.with_tools(Vec<ToolUnionParam>)` and `.with_tool_choice(ToolChoice)`.
- `ToolChoice::auto()` is the default behavior; fine to omit.

### Reading tool calls (streaming side)

`client.stream(params).await?` yields `MessageStreamEvent` (verified variants):

```
MessageStreamEvent::Ping
MessageStreamEvent::MessageStart(MessageStartEvent)
MessageStreamEvent::ContentBlockStart(ContentBlockStartEvent { content_block: ContentBlock, index })
MessageStreamEvent::ContentBlockDelta(ContentBlockDeltaEvent { delta: ContentBlockDelta, index })
MessageStreamEvent::ContentBlockStop(ContentBlockStopEvent { index })
MessageStreamEvent::MessageDelta(MessageDeltaEvent { delta: MessageDelta { stop_reason, .. }, usage })
MessageStreamEvent::MessageStop(MessageStopEvent)
```

The current code in `conversation.rs` only handles `ContentBlockDelta::TextDelta` and
`MessageStop`, dropping everything else in `_ => {}`. **That catch-all is the bug** — tool
events fall into it. We must additionally handle:

- **`ContentBlockStart`** → `event.content_block` is a `ContentBlock`. When it is
  `ContentBlock::ToolUse(ToolUseBlock { id, name, input, .. })`, record `id` + `name` keyed by
  `event.index`, and start an empty JSON-accumulator string for that index. (At start, `input`
  is an empty object — the real input arrives via deltas.)
- **`ContentBlockDelta` → `ContentBlockDelta::InputJsonDelta(InputJsonDelta { partial_json })`**
  → append `partial_json` to the accumulator for `event.index`.
- **`ContentBlockStop { index }`** → if that index was a tool_use block, `serde_json::from_str`
  the accumulated string into the tool input `Value`. (Guard against empty string → treat as `{}`.)
- **`MessageDelta`** → `event.delta.stop_reason: Option<StopReason>`. Capture it.
  `StopReason::ToolUse` means Claude is waiting for tool results.
- **`MessageStop`** → end of this stream turn.

Verified leaf types:
- `ContentBlock` enum has `ToolUse(ToolUseBlock)`, `Text(TextBlock)`, `ToolResult(ToolResultBlock)`, …
  plus helpers `as_tool_use()`, `is_tool_use()`.
- `ToolUseBlock { id: String, input: serde_json::Value, name: String, cache_control }`,
  ctor `ToolUseBlock::new(id, name, input)`.
- `ContentBlockDelta` enum: `TextDelta(TextDelta{text})`, `InputJsonDelta(InputJsonDelta{partial_json})`,
  plus thinking/citations/signature variants (ignore those).
- `StopReason` enum: `EndTurn, MaxTokens, StopSequence, ToolUse, PauseTurn, Refusal`.

### Completing the tool loop (multi-turn)

After a stream ends with `stop_reason == ToolUse`:

1. Build the **assistant turn** preserving tool_use, as a block array:
   ```rust
   MessageParam {
       role: MessageRole::Assistant,
       content: MessageParamContent::Array(vec![
           // include accumulated text first (if any) as ContentBlock::Text(TextBlock::new(text))
           ContentBlock::ToolUse(ToolUseBlock::new(id.clone(), name.clone(), input.clone())),
       ]),
   }
   ```
2. Execute the tool (play the chord — see playback section), produce a short result string.
3. Build the **user turn** with the result:
   ```rust
   MessageParam {
       role: MessageRole::User,
       content: MessageParamContent::Array(vec![
           ContentBlock::ToolResult(
               ToolResultBlock::new(id).with_string_content("Played Dm7 [62,65,69]".to_string())
           ),
       ]),
   }
   ```
4. Push both turns to history and **re-stream** with the same params (history grows). Repeat
   until a stream ends with a non-`ToolUse` stop reason — then push the final assistant text
   (as a `String` turn, matching existing behavior) and finish.

Verified types: `MessageParamContent::{String, Array(Vec<ContentBlock>)}`,
`ToolResultBlock::new(tool_use_id).with_string_content(String)` (also `.with_error(bool)`),
`TextBlock::new(impl Into<String>)`.

**Pitfall — incomplete JSON on MaxTokens:** if `stop_reason == MaxTokens` mid-tool-input, the
accumulated JSON may be unparyable. Parse defensively; on parse error, send a `tool_result`
with `.with_error(true)` and a message so the conversation does not dead-air.

## Playback wiring (PLAY-01, PLAY-03)

- Add `setup_midi_output() -> Option<MidiOutputConnection>` to `midi.rs`, mirroring
  `setup_midi_collector()` but using `MidiOutput` + `get_midi_output_port`. Return `Option`
  so a missing/!configured output port disables the tool gracefully instead of panicking
  (current `get_midi_output_port` panics — wrap so the app still runs input-only).
- Created once at startup. `midir` setup is blocking → create inside `spawn_blocking` in
  `main.rs` (the MIDI monitor already does this for input).
- Ownership: hand the connection to the conversation manager wrapped as
  `Arc<Mutex<MidiOutputConnection>>` (midir `MidiOutputConnection` is `Send`). The tool tool
  schema gives MIDI note numbers directly, so playback is just
  `play_simultaneous_notes_for_duration(&mut conn, &notes, duration_ms)`.
- **Non-blocking (PLAY-03):** `play_simultaneous_notes_for_duration` calls `thread::sleep`.
  Run it inside `tokio::task::spawn_blocking(move || { let mut c = conn.lock().unwrap(); play... })`
  and `.await` the handle. The streaming task naturally pauses for the tool result anyway, but
  spawn_blocking keeps the Tokio worker free and avoids stalling other actors / the UI.

## Feedback-loop prevention (PLAY-02)

Risk: Claude plays out → the keyboard (or loopback) echoes those note-ons back into the input
port → the MIDI monitor captures them → pause detection fires → they get sent to Claude as if
the user played them → loop.

**Chosen mechanism: shared `Arc<AtomicBool>` output gate.**
- Create `Arc<AtomicBool>` ("claude_is_playing") in `main.rs`. Pass a clone into
  `setup_midi_collector` so `collect_midi_callback` **drops** incoming messages while the flag
  is set. Pass another clone to the conversation manager.
- Around playback: set the flag `true`, play (in spawn_blocking), then a short guard delay
  (~250 ms) to let trailing echoed note-offs arrive, then **clear the collector buffer**
  (`std::mem::take` the messages) and set the flag `false`. This both blocks live capture and
  discards anything that slipped through.
- This is more robust than relying on separate input/output ports alone (some devices echo).

## Terminal UI indicator (PLAY-04)

- Add a `SystemEvent::ClaudePlayedChord { name: String, notes: Vec<u8> }` variant (or reuse a
  generic Info). Conversation manager emits it right before/after playback; terminal UI renders
  e.g. "♪ Claude played: Dm7 [62, 65, 69]". Reuse `chord::recognize_notes(&notes)` for `name`.
- Existing event-forwarding pattern (conversation manager forwards all events to UI) means the
  UI only needs a new render arm; check `terminal_ui.rs` for the existing match on SystemEvent.

## Files in play

| File | Change |
|------|--------|
| `src/midi.rs` | add `setup_midi_output() -> Option<MidiOutputConnection>`; gate `collect_midi_callback` on the AtomicBool; optionally a buffer-clear helper |
| `src/events.rs` | add `ClaudePlayedChord { name, notes }` (PLAY-04) |
| `src/actors/conversation.rs` | define `play_chord` tool, attach via `.with_tools`; rewrite stream loop to handle tool events + multi-turn loop; execute playback gated + spawn_blocking |
| `src/actors/midi_monitor.rs` | accept the shared `Arc<AtomicBool>` + collector wiring (callback already gated in midi.rs) |
| `src/actors/terminal_ui.rs` | render `ClaudePlayedChord` |
| `src/main.rs` | create `Arc<AtomicBool>`, create output connection in spawn_blocking, pass both into actors |

## Confidence

| Area | Confidence | Notes |
|------|------------|-------|
| claudius tool API | HIGH | Read directly from vendored 0.16.0 source (tool_param, tool_union_param, message_create_params, message_stream_event, content_block*, tool_use_block, tool_result_block, stop_reason, message_param) |
| Playback engine | HIGH | Functions exist and are exercised by the original MCP version |
| Feedback prevention | MEDIUM-HIGH | AtomicBool gate is standard; exact guard-delay value may need tuning on real hardware |
| Non-blocking | HIGH | spawn_blocking is the documented Tokio pattern; monitor already uses it |
