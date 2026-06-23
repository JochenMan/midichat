---
gsd_state_version: 1.0
milestone: v2.0
milestone_name: AI Playback & Chord Recognition
status: executing
stopped_at: Completed 05-02-PLAN.md
last_updated: "2026-06-23T12:46:53.591Z"
progress:
  total_phases: 2
  completed_phases: 1
  total_plans: 5
  completed_plans: 4
  percent: 80
---

# Project State: MidiChat

**Last Updated:** 2026-02-26

## Project Reference

**Core Value:** Seamless, always-listening MIDI conversation with an AI — play something on your keyboard and get instant feedback and demonstrations without any manual triggering.

**Current Focus:** Phase 05 — MIDI Output & Tool Use Integration

## Current Position

**Phase:** 05 of 05 (MIDI Output & Tool Use Integration) — EXECUTING
**Plan:** 3 of 3 in current phase (05-01, 05-02 complete)
**Status:** Executing Phase 05 — 1 plan remaining (05-03)
**Progress:** [████████░░] 80%

### Active Requirements

- CHORD-01: SATISFIED — Terminal displays recognized chord names (C major, Dm7, C4)
- CHORD-02: SATISFIED — Single notes, intervals, all 12 chord qualities handled by recognize_notes()
- CHORD-03: SATISFIED — Claude receives "C major [60, 64, 67] (500ms)" instead of raw JSON MIDI
- PLAY-01: PRIMITIVE READY — setup_midi_output() exists (non-panicking); full wiring in Plan 05-03
- PLAY-02: PRIMITIVE READY — PlaybackGate + gated callback + clear_collector exist; driven by Plan 05-03
- PLAY-03: SCOPE — blocking playback left as-is; Plan 05-03 wraps in spawn_blocking
- PLAY-04: SATISFIED — SystemEvent::ClaudePlayedChord + Magenta terminal indicator (Plan 05-02); emitter wired in Plan 05-03

## Performance Metrics

**Previous Milestone:** v1.0 — Always-Listening Conversation Loop (COMPLETE)

- Total phases: 3
- Total plans: 5
- All 7 LOOP requirements satisfied
- Shipped: 2026-02-12

**Current Milestone:** v2.0 — AI Playback & Chord Recognition

- Total phases: 2 (Phases 4-5)
- Requirements: 7 total (CHORD-01 to CHORD-03, PLAY-01 to PLAY-04)
- Progress: 4/7 requirements complete (CHORD-01..03 + PLAY-04 done; PLAY-01/02/03 primitives ready, wiring in 05-03)
- Phase coverage: 100% (all requirements mapped)

**Phase 4 Plans Completed:**

| Plan | Name | Duration | Tasks | Files |
|------|------|----------|-------|-------|
| 04-01 | Chord Recognition Core Algorithm | 11 min | 2 (TDD) | 4 |
| 04-02 | Chord Recognition Integration | 1 min | 2 | 2 |

**Phase 5 Plans Completed:**

| Plan | Name | Duration | Tasks | Files |
|------|------|----------|-------|-------|
| 05-01 | MIDI Output & Feedback-Loop Primitives | 6 min | 2 | 2 |
| 05-02 | Terminal UI ClaudePlayedChord Indicator | 2 min | 2 | 2 |

## Accumulated Context

### Key Decisions

| Date | Decision | Rationale | Impact |
|------|----------|-----------|--------|
| 2026-02-11 | Actor model with Tokio | Standard pattern for concurrent MIDI + API + UI | Foundation for all features |
| 2026-02-12 | Dual-channel topology | Conversation manager forwards events to terminal UI | Event routing architecture |
| 2026-02-12 | Jazz theory teacher prompt | Direct teaching style with MIDI note suggestions | Claude persona established |
| 2026-02-12 | Claude tool use for MIDI playback | Natural pattern — Claude decides when to demonstrate | v2 architectural decision |
| 2026-02-12 | Chords only for v2 | Keep scope focused, sequences in v3 | Milestone boundary |
| 2026-02-13 | Chord recognition before tool use | De-risk algorithms, immediate user value, zero dependencies | Phase ordering for v2 |
| 2026-02-13 | Inline tool execution | Synchronous within streaming loop, not separate actor | Tool use architecture |
| 2026-02-26 | Sharp-first enharmonic spelling | music-note Pitch Display uses C#/D#/etc. by default — matches jazz notation | chord.rs formatting |
| 2026-02-26 | Try-each-root chord algorithm | Iterate unique pitch classes as candidates, compute intervals, match patterns | Inversion detection works naturally |
| 2026-02-26 | nix-native cargo (1.92.0) for builds | rustup 1.93.1 wrapper failed with Nix fingerprint issue; native package works | Build process for Phase 4+ |
| 2026-02-26 | Include chord name + MIDI in Claude messages | Name for quick understanding, raw MIDI for precise analysis | Claude conversation context |
| 2026-02-26 | Remove MIDI reference table from system prompt | Chord names now provided automatically per message, mapping redundant | System prompt clean-up |
| 2026-06-23 | Playback gate as (SharedCollector, PlaybackGate) callback tuple | Drop Claude's own echo at the midir callback via Ordering::Relaxed load, no new struct | Feedback-loop prevention (PLAY-02) |
| 2026-06-23 | Share SharedCollector out of midi_monitor via tokio oneshot | main.rs (Plan 03) hands the same handle to the conversation manager for clear_collector | Collector ownership for echo flush |
| 2026-06-23 | Non-panicking setup_midi_output returning Option | Missing/unconfigured output port disables playback tool gracefully instead of crashing | PLAY-01, threat T-05-02 |
| 2026-06-23 | ClaudePlayedChord carries name + notes; UI renders pre-computed name | Emitter computes name via recognize_notes; render arm uses it directly (no re-call), Magenta line resets in_claude_response | PLAY-04 UI indicator |

### Architecture Notes

- Actor model: MIDI Monitor, Conversation Manager, Terminal UI, Main Orchestrator
- Message passing via bounded mpsc channels (capacity 32)
- Dual-channel: MIDI → [primary] → Conversation Manager → [ui] → Terminal UI
- claudius crate v0.16.0 for Claude API (Model::Custom for Sonnet 4.5)
- Existing midi.rs: play_events(), setup_midi_collector(), fetch_musical_events()
- 100ms polling with Arc<Mutex<MidiCollector>> for MIDI monitoring
- TerminalGuard RAII for panic-safe terminal restoration
- chord.rs: recognize_notes(&[u8]) -> String — pure function, no async, no side effects
- music-note 0.3.1: MidiNote::from_byte(midi) -> pitch()+octave() for note naming
- terminal_ui.rs: format_musical_events uses recognize_notes, displays "C major (500ms)"
- conversation.rs: format_musical_events_as_json uses recognize_notes, sends "C major [60,64,67] (500ms)" to Claude

### Watch For

**Phase 4 (Chord Recognition) — RESOLVED:**

- Inversion detection: correct, handled by try-each-root algorithm
- Enharmonic spelling: sharp-first via music-note crate (C#, not Db)
- Single note vs interval vs chord: all handled by recognize_notes() branch logic

**Phase 5 (MIDI Output & Tool Use):**

- MIDI feedback loop prevention is CRITICAL (separate ports or source tracking flag)
- Tool use stream event handling complex (ContentBlockStart/Delta/Stop)
- Blocking MIDI I/O must not stall streaming (spawn_blocking required)
- Complete tool loop: tool_use → execute → tool_result → continue streaming

## Session Continuity

### Last Session Summary

**Date:** 2026-06-23
**Activities:** Executed Phase 5 Plan 02 — added SystemEvent::ClaudePlayedChord { name: String, notes: Vec<u8> } and a terminal_ui handle_event render arm that appends a distinct Magenta line "♪ Claude played: {name} {notes:?}" and resets in_claude_response. PLAY-04 satisfied.
**Outcome:** Plan 05-02 complete. events.rs + terminal_ui.rs free of compiler errors; the match in handle_event is exhaustive again. The single remaining build error stays localized to main.rs:94 (old midi_monitor::run signature from 05-01) and is resolved by Plan 05-03 as designed. cargo test deferred to the final gate (binary-only crate, blocked by the same main.rs error).
**Stopped at:** Completed 05-02-PLAN.md

### Next Session Goals

1. Execute Plan 05-03: conversation tool loop + main.rs wiring (gate, oneshot, setup_midi_output, spawn_blocking playback, emit ClaudePlayedChord) — closes the main.rs build error
2. Run the final whole-crate `cargo build` + `cargo test` gate (26 chord tests green)
3. Complete v2.0 milestone

---

*State initialized: 2026-02-11 | Last reset: 2026-02-13 for Phase 4 planning*
