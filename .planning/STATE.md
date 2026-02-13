# Project State: MidiChat

**Last Updated:** 2026-02-13

## Project Reference

**Core Value:** Seamless, always-listening MIDI conversation with an AI — play something on your keyboard and get instant feedback and demonstrations without any manual triggering.

**Current Focus:** Phase 4 - Chord Recognition (v2.0 AI Playback & Chord Recognition)

## Current Position

**Phase:** 4 of 5 (Chord Recognition)
**Plan:** 0 of ? in current phase
**Status:** Ready to plan
**Progress:** [███░░░░░░░] 60% (3/5 phases complete)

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
- Progress: 0/7 requirements complete
- Phase coverage: 100% (all requirements mapped)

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

### Architecture Notes
- Actor model: MIDI Monitor, Conversation Manager, Terminal UI, Main Orchestrator
- Message passing via bounded mpsc channels (capacity 32)
- Dual-channel: MIDI → [primary] → Conversation Manager → [ui] → Terminal UI
- claudius crate v0.16.0 for Claude API (Model::Custom for Sonnet 4.5)
- Existing midi.rs: play_events(), setup_midi_collector(), fetch_musical_events()
- 100ms polling with Arc<Mutex<MidiCollector>> for MIDI monitoring
- TerminalGuard RAII for panic-safe terminal restoration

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

**Date:** 2026-02-13
**Activities:** Created v2.0 roadmap with 2 phases (4-5), validated 100% requirement coverage, researched chord recognition and tool use integration
**Outcome:** Roadmap approved, ready to plan Phase 4

### Next Session Goals
1. Plan Phase 4: Chord Recognition
2. Execute Phase 4 plans
3. Plan Phase 5: MIDI Output & Tool Use Integration
4. Complete v2.0 milestone

---

*State initialized: 2026-02-11 | Last reset: 2026-02-13 for Phase 4 planning*
