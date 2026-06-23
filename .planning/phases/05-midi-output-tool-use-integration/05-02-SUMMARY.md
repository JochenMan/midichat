---
phase: 05-midi-output-tool-use-integration
plan: 02
subsystem: terminal-ui
tags: [event, ui, play-04, indicator]
requires:
  - "SystemEvent enum (src/events.rs)"
  - "handle_event match in terminal_ui.rs"
  - "chord::recognize_notes (used by the emitter, not here)"
provides:
  - "SystemEvent::ClaudePlayedChord { name: String, notes: Vec<u8> } variant"
  - "terminal_ui handle_event render arm for ClaudePlayedChord (Magenta line)"
affects:
  - "Plan 05-03 conversation manager will EMIT SystemEvent::ClaudePlayedChord"
tech-stack:
  added: []
  patterns:
    - "ratatui styled line via append_line + Style::default().fg(Color::Magenta)"
    - "in_claude_response reset after non-stream UI events"
key-files:
  created: []
  modified:
    - "src/events.rs"
    - "src/actors/terminal_ui.rs"
decisions:
  - "UI line wording: '♪ Claude played: {name} {notes:?}' in Magenta (Claude's Discretion per 05-CONTEXT.md)"
  - "Render arm uses the passed-in name directly — does NOT re-call recognize_notes (the emitter computes it)"
metrics:
  duration: "~2 min"
  completed: "2026-06-23"
  tasks: 2
  files: 2
---

# Phase 5 Plan 02: Terminal UI ClaudePlayedChord Indicator Summary

Added the user-facing PLAY-04 indicator: a `SystemEvent::ClaudePlayedChord { name, notes }` event variant and a distinct Magenta terminal-UI render arm (`♪ Claude played: Dm7 [62, 65, 69]`).

## What Was Built

- **`SystemEvent::ClaudePlayedChord { name: String, notes: Vec<u8> }`** (`src/events.rs`) — new variant in the Claude section carrying the recognized chord name plus the raw MIDI notes. Uses std types only; the enum still derives `Debug, Clone` (no derive or import change).
- **Render arm in `handle_event`** (`src/actors/terminal_ui.rs`) — appends a Magenta line `"♪ Claude played: {name} {notes:?}"` and resets `self.in_claude_response = false` so a subsequent Claude text stream starts a fresh "Claude: " line instead of appending onto the indicator. The arm uses the passed-in `name` directly and does NOT re-call `recognize_notes`. The `match` is exhaustive again.

This plan is fully independent of the MIDI output plumbing (05-01) and the conversation tool loop (05-03); those plans only EMIT this event later.

## Tasks Completed

| Task | Name | Commit | Files |
|------|------|--------|-------|
| 1 | Add SystemEvent::ClaudePlayedChord variant | `71f4782` | src/events.rs |
| 2 | Render ClaudePlayedChord in the terminal UI | `5af79fc` | src/actors/terminal_ui.rs |

## Verification

Per the phase build notes, a clean whole-crate `cargo build` is NOT expected until Plan 05-03 — `main.rs:94` carries an intentional build error from 05-01's `midi_monitor::run` signature change. Verification therefore confirms the two modified files compile cleanly and the residual error is localized to `main.rs`.

- `grep -nE "ClaudePlayedChord \{ name: String, notes: Vec<u8> \}" src/events.rs` → line 25 (PASS)
- `grep -c "derive(Debug, Clone)" src/events.rs` → 1 (PASS)
- `grep -c "ClaudePlayedChord" src/actors/terminal_ui.rs` → 1 (PASS)
- `cargo build 2>&1 | grep -E "events.rs|terminal_ui.rs"` → NONE (PASS — target files clean)
- Sole build error: `src/main.rs:94` E0061 (expected; resolved by 05-03)
- `recognize_notes` in terminal_ui.rs appears only at the import (line 17) and `format_musical_events` (line 196), plus a comment (line 120) — NOT inside the new arm (PASS)
- The new arm calls `self.append_line(` and sets `self.in_claude_response = false;` (PASS)

`cargo test` (binary target) is currently blocked by the same `main.rs:94` error — this crate is binary-only (no lib target), so `cargo test --lib` reports "no library targets found." The 26 chord tests live in the binary test build and will run green once 05-03 fixes `main.rs`. Deferred to the final phase gate as designed.

## Deviations from Plan

None — plan executed exactly as written. The plan's `cargo build`/`cargo test --lib` acceptance was adapted per the phase build notes (intentional pre-existing main.rs error owned by 05-03); both modified files verified compiler-clean.

## TDD Gate Compliance

Not applicable — plan type is `execute` (not `tdd`); tasks are `type="auto"` with no `tdd="true"` flag.

## Self-Check: PASSED

- FOUND: src/events.rs (variant at line 25)
- FOUND: src/actors/terminal_ui.rs (render arm)
- FOUND commit: 71f4782
- FOUND commit: 5af79fc
