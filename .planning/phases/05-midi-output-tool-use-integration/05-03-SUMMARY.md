---
phase: 05-midi-output-tool-use-integration
plan: 03
subsystem: conversation
tags: [claudius, tool-use, streaming, spawn-blocking, atomicbool, feedback-prevention, midi-output]

# Dependency graph
requires:
  - phase: 05-midi-output-tool-use-integration
    provides: "Plan 01 — setup_midi_output, PlaybackGate, clear_collector, gated setup_midi_collector(gate), midi_monitor::run(gate, oneshot collector)"
  - phase: 05-midi-output-tool-use-integration
    provides: "Plan 02 — SystemEvent::ClaudePlayedChord variant + terminal UI render arm"
  - phase: 04-chord-recognition
    provides: "chord::recognize_notes used to label what Claude plays"
provides:
  - "play_chord custom tool (hand-written JSON Schema) offered only when a MIDI output exists"
  - "streaming tool-use loop in conversation.rs (ContentBlockStart/InputJsonDelta/ContentBlockStop/MessageDelta)"
  - "multi-turn tool_use -> tool_result -> re-stream loop until non-ToolUse stop reason"
  - "gated (AtomicBool + 250ms guard + clear_collector) non-blocking (spawn_blocking) playback"
  - "ClaudePlayedChord emission for the terminal UI indicator"
  - "full actor wiring in main.rs (gate + output Option + shared collector handshake)"
affects: [phase-complete]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Accumulate streaming tool_use input by content-block index in a HashMap<usize, PendingToolUse>"
    - "Defensive serde parse of accumulated tool JSON -> ToolResultBlock.with_error(true) on failure (no playback)"
    - "Gate set true -> spawn_blocking playback -> guard delay -> clear_collector -> gate false (always cleared)"
    - "MIDI output shared as Option<Arc<Mutex<MidiOutputConnection>>>; locked inside the spawn_blocking closure"

key-files:
  created:
    - .planning/phases/05-midi-output-tool-use-integration/05-03-SUMMARY.md
  modified:
    - src/main.rs
    - src/actors/conversation.rs

key-decisions:
  - "Track in-flight tool_use by content-block index (PendingToolUse{id,name,json_acc}); empty accumulator treated as {}"
  - "play_chord_tool clears the gate before propagating a playback-panic error so input always resumes"
  - "Guard delay constant = 250ms (CONTEXT Claude's-Discretion ballpark); duration_ms default = 1200"
  - "Assistant turn stores text (if any) + ToolUse blocks as MessageParamContent::Array; tool_result turn as Array of ToolResult; final answer pushed as String turn (matches prior behavior)"
  - "Tool offered only when output.is_some() so no-output mode runs as a normal text conversation"

patterns-established:
  - "Pattern: streaming custom-tool loop for claudius 0.16.0 (per-index json accumulator + stop_reason-driven re-stream)"
  - "Pattern: gated non-blocking MIDI playback inside a Tokio actor via spawn_blocking + std Mutex"

metrics:
  duration_sec: 189
  completed_date: 2026-06-23
  tasks_completed: 2
  files_changed: 2
---

# Phase 5 Plan 03: MIDI Output & Tool Use Integration Summary

Claude can now call a `play_chord` tool mid-stream and the requested notes are played on the
student's MIDI keyboard, via a full claudius 0.16.0 streaming tool-use loop with gated,
non-blocking playback and feedback-loop prevention — completing Phase 5.

## What Was Built

- **`build_play_chord_tool()`** (conversation.rs): a `ToolUnionParam::CustomTool(ToolParam::new(...))`
  with a hand-written `serde_json::json!` schema (`notes` required array of 0..127 ints,
  optional `duration_ms`). No `schemars`, no new crates. Attached via `.with_tools(...)`
  **only when `output.is_some()`** — when no MIDI output exists, the tool is simply not offered
  and the conversation runs as plain text (graceful no-output path, T-05-02).

- **Streaming tool loop** (rewritten `handle_user_playing`): replaces the old `_ => {}` catch-all
  that silently dropped tool events. Per-stream state tracks `accumulated_text`, a
  `HashMap<usize, PendingToolUse>` keyed by content-block index, completed tool_use blocks, and
  `stop_reason`. Handles:
  - `ContentBlockStart` → record `id`+`name` and open a JSON accumulator for ToolUse blocks
  - `ContentBlockDelta::TextDelta` → push text + emit `ClaudeStreamDelta` (unchanged behavior)
  - `ContentBlockDelta::InputJsonDelta` → append `partial_json` to that index's accumulator
  - `ContentBlockStop` → parse the accumulated JSON (empty → `{}`), record parse failures
  - `MessageDelta` → capture `stop_reason`
  - `MessageStop` → end the per-stream read

  On `stop_reason == ToolUse` with completed blocks: pushes the assistant turn
  (`MessageParamContent::Array` of optional `Text` + each `ToolUse`), executes each `play_chord`,
  pushes the user `ToolResult` turn, and **re-streams**. Loops until a non-ToolUse stop, then
  emits `ClaudeResponseComplete` and pushes the final assistant text as a `String` turn.

- **Gated non-blocking playback** (`play_chord_tool`): validates notes to 0..=127 (skips invalid),
  `duration_ms` default 1200; sets the gate `true` (Ordering::Relaxed); runs
  `play_simultaneous_notes_for_duration` inside `tokio::task::spawn_blocking` (locking the std
  `Mutex` inside the closure, never across an await); 250ms guard delay; `clear_collector` to flush
  echo; gate cleared **before** propagating any playback-panic error so input always resumes;
  emits `ClaudePlayedChord { name: recognize_notes(&notes), notes }` (PLAY-04).

- **main.rs wiring**: creates the `Arc<AtomicBool>` gate; builds the output connection via
  `spawn_blocking(setup_midi_output)` wrapped as `Option<Arc<Mutex<MidiOutputConnection>>>`; emits
  an Info event reflecting play_chord enabled/disabled; spawns the MIDI monitor **first** with the
  gate clone + `oneshot` sender, awaits the shared collector, then spawns the conversation manager
  with `output`, the gate clone, and the collector. The `forward_events` fallback is unchanged.

## Requirements Satisfied

- **PLAY-01** — play_chord tool + playback wired end-to-end (notes reach the output connection).
- **PLAY-02** — feedback prevented: gate set during playback (callback drops input) + 250ms guard + clear_collector flush.
- **PLAY-03** — playback runs in `spawn_blocking`; the async runtime / UI is never stalled.
- **PLAY-04** — `ClaudePlayedChord` emitted; terminal UI (Plan 02) renders the indicator.

## Deviations from Plan

None — both tasks executed as written. Per the build notes, `cargo test --lib` (binary-only crate
reports "no library targets") was substituted with plain `cargo test`, which builds the binary test
target and runs all 26 existing chord tests.

## Verification

`cargo build` (whole crate, exit 0):
```
   Compiling midichat v0.1.0 (/home/jochen/git/midichat-vibe-coding)
warning: variants `Shutdown` and `Error` are never constructed
...
warning: `midichat` (bin "midichat") generated 4 warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.63s
```
(The 4 warnings are pre-existing dead-code on `Shutdown`/`Error` enum variants and unused
`play_musical_events`/`rest_for_duration`/`get_midi_output_port` helpers — out of scope, untouched.)

`cargo test` (26 passed):
```
test chord::tests::test_single_note_c4 ... ok
test chord::tests::test_single_note_c_sharp_4 ... ok

test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### Hardware-dependent acceptance (manual, post-merge)
Audible chord on play_chord, no feedback turn, smooth text during playback, and the
"♪ Claude played: <chord>" line require a connected MIDI device + ALSA and are verified by the
developer on hardware — not in headless CI.

## Commits

- `21b0c88` feat(05-03): wire playback gate, MIDI output, and shared collector in main.rs
- `5c5b563` feat(05-03): add play_chord tool and streaming tool-use loop in conversation.rs

## Self-Check: PASSED

- FOUND: src/main.rs
- FOUND: src/actors/conversation.rs
- FOUND: .planning/phases/05-midi-output-tool-use-integration/05-03-SUMMARY.md
- FOUND commit: 21b0c88
- FOUND commit: 5c5b563
