# Phase 5: MIDI Output & Tool Use Integration - Context

**Gathered:** 2026-06-23
**Status:** Ready for planning
**Source:** Direct grounding from codebase + verified claudius 0.16.0 source (see 05-RESEARCH.md)

<domain>
## Phase Boundary

Claude can demonstrate chords by playing them on the user's MIDI keyboard, via Claude tool use
inside the existing streaming conversation loop. The playback engine already exists in
`midi.rs` but is wired to nothing; this phase connects Claude → tool → MIDI output, prevents
the resulting feedback loop, keeps playback non-blocking, and shows a UI indicator.

In scope: PLAY-01..PLAY-04. Chords only (one simultaneous note group per tool call).
Out of scope: multi-chord sequences/melodies, voicing/inversion arguments from Claude,
real-time recognition during playing (all deferred to v3 per ROADMAP/PROJECT).
</domain>

<decisions>
## Implementation Decisions (LOCKED)

### Dependencies
- **No new crates.** Tool input schema is a hand-written `serde_json::json!` `Value` passed to
  `ToolParam::new` — `schemars` is NOT added. Chord naming reuses existing
  `chord::recognize_notes`, so no extra `music-note` usage.

### Tool definition
- Single custom tool `play_chord` with input `{ notes: [int 0..127], duration_ms?: int }`,
  `notes` required, `duration_ms` default 1200. Attached via
  `MessageCreateParams::with_tools(vec![ToolUnionParam::CustomTool(...)])`. `tool_choice` left
  at default (auto) — Claude decides when to demonstrate.

### Tool loop (in `conversation.rs`)
- Replace the text-only stream handler with a loop that handles `ContentBlockStart`
  (capture tool_use id/name by index), `InputJsonDelta` (accumulate partial_json),
  `ContentBlockStop` (parse JSON), and `MessageDelta.stop_reason`.
- On `stop_reason == ToolUse`: append assistant turn (Array of ContentBlocks incl. the
  ToolUse + any text), execute playback, append user turn with a `ToolResultBlock`
  (string content like `"Played Dm7 [62,65,69]"`), then re-stream. Repeat until a non-ToolUse
  stop reason; then push final assistant text as a String turn (matches current behavior).
- Defensive JSON parse: on `MaxTokens`/parse failure return a `ToolResultBlock.with_error(true)`
  so the conversation never dead-airs.

### MIDI output wiring
- New `midi::setup_midi_output() -> Option<MidiOutputConnection>` mirroring
  `setup_midi_collector`, returning `Option` so a missing output port disables the tool
  gracefully (no panic; app still runs input-only and Claude simply gets no `play_chord` tool).
- Created at startup inside `spawn_blocking` (midir is blocking). Held by the conversation
  manager as `Arc<Mutex<MidiOutputConnection>>`.

### Non-blocking playback (PLAY-03)
- Playback runs in `tokio::task::spawn_blocking` (existing
  `play_simultaneous_notes_for_duration` uses `thread::sleep`).

### Feedback-loop prevention (PLAY-02)
- Shared `Arc<AtomicBool>` "claude_is_playing" created in `main.rs`. `collect_midi_callback`
  in `midi.rs` drops incoming messages while the flag is set. Conversation manager sets it
  before playback, holds through a ~250 ms guard delay after, clears the collector's buffered
  messages, then clears the flag.

### UI indicator (PLAY-04)
- New `SystemEvent::ClaudePlayedChord { name: String, notes: Vec<u8> }`. Conversation manager
  emits it at playback; `terminal_ui.rs` adds a render arm (alongside the existing
  `handle_event` match at line 70) showing e.g. `♪ Claude played: Dm7 [62, 65, 69]`. `name`
  via `recognize_notes(&notes)`.

### Claude's Discretion
- Exact guard-delay constant, wording of the tool description and UI line, internal struct
  layout for tracking in-flight tool_use blocks by index.
</decisions>

<canonical_refs>
## Canonical References

**Downstream agents MUST read these before planning or implementing.**

### Verified API + approach
- `.planning/phases/05-midi-output-tool-use-integration/05-RESEARCH.md` — verified claudius
  0.16.0 tool-use API (exact type names, the full streaming tool loop, feedback prevention)

### Integration points (current code)
- `src/actors/conversation.rs` — stream loop to rewrite; `_ => {}` at the match drops tool events
- `src/midi.rs` — `play_simultaneous_notes_for_duration`, `collect_midi_callback`,
  `setup_midi_collector`, `get_midi_output_port` (panics if unconfigured — wrap)
- `src/actors/midi_monitor.rs` — owns the collector; `_conn_in` must stay alive
- `src/actors/terminal_ui.rs` — `handle_event` match (line ~70) for the new render arm
- `src/events.rs` — `SystemEvent` enum
- `src/main.rs` — actor spawn + dual-channel wiring
- `src/chord.rs` — `recognize_notes(&[u8]) -> String`
</canonical_refs>

<specifics>
## Specific Ideas
- Tool result strings should name the chord (reuse `recognize_notes`) so Claude can reference
  what it demonstrated in follow-up text.
- README already documents separate `input_port`/`output_port` in config.toml — the output
  port config already exists; this phase just consumes it.
</specifics>

<deferred>
## Deferred Ideas
- Multi-chord sequence/melody playback (v3)
- Voicing/inversion arguments in the tool schema (v3)
- Fine-grained tool streaming (`eager_input_streaming`) — optional polish, not required
</deferred>

---
*Phase: 05-midi-output-tool-use-integration*
*Context gathered: 2026-06-23 — grounded from verified claudius source*
