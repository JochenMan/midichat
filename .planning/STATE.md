# Project State: MidiChat

**Last Updated:** 2026-02-26

## Project Reference

**Core Value:** Seamless, always-listening MIDI conversation with an AI — play something on your keyboard and get instant feedback and demonstrations without any manual triggering.

**Current Focus:** Phase 4 - Chord Recognition (v2.0 AI Playback & Chord Recognition)

## Current Position

**Phase:** 4 of 5 (Chord Recognition)
**Plan:** 1 of 2 in current phase (04-01 complete)
**Status:** In progress
**Progress:** [█████████░] 86%

### Active Requirements
- CHORD-01: App displays recognized chord names from MIDI note groups in terminal
- CHORD-02: App handles single notes, intervals, and common chord qualities
- CHORD-03: Claude receives chord names instead of raw MIDI numbers in conversation context

## Performance Metrics

**Previous Milestone:** v1.0 — Always-Listening Conversation Loop (COMPLETE)
- Total phases: 3
- Total plans: 5
- All 7 LOOP requirements satisfied
- Shipped: 2026-02-12

**Current Milestone:** v2.0 — AI Playback & Chord Recognition
- Total phases: 2 (Phases 4-5)
- Requirements: 7 total (CHORD-01 to CHORD-03, PLAY-01 to PLAY-04)
- Progress: 0/7 requirements complete (chord recognition core done, integration pending)
- Phase coverage: 100% (all requirements mapped)

**Phase 4 Plans Completed:**

| Plan | Name | Duration | Tasks | Files |
|------|------|----------|-------|-------|
| 04-01 | Chord Recognition Core Algorithm | 11 min | 2 (TDD) | 4 |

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

### Watch For

**Phase 4 (Chord Recognition):**
- Inversion detection must be correct (affects Claude's musical understanding)
- Enharmonic spelling (C# vs Db) — may need key detection or show both
- Single note vs interval vs chord classification

**Phase 5 (MIDI Output & Tool Use):**
- MIDI feedback loop prevention is CRITICAL (separate ports or source tracking flag)
- Tool use stream event handling complex (ContentBlockStart/Delta/Stop)
- Blocking MIDI I/O must not stall streaming (spawn_blocking required)
- Complete tool loop: tool_use → execute → tool_result → continue streaming

## Session Continuity

### Last Session Summary

**Date:** 2026-02-26
**Activities:** Executed Phase 4 Plan 01 — TDD implementation of chord recognition core algorithm. Created src/chord.rs with recognize_notes(), 26 tests all passing. Resolved nix build toolchain issue (used nix-native cargo 1.92.0).
**Outcome:** Chord recognition algorithm complete. recognize_notes() recognizes 12 chord qualities with inversion detection. Ready for Plan 02: integration into MIDI event pipeline.
**Stopped at:** Completed 04-01-PLAN.md

### Next Session Goals
1. Execute Phase 4 Plan 02: Integrate chord recognition into MIDI event pipeline
2. Plan Phase 5: MIDI Output & Tool Use Integration
3. Complete v2.0 milestone

---

*State initialized: 2026-02-11 | Last reset: 2026-02-13 for Phase 4 planning*
