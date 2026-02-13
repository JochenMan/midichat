# Project State: MidiChat

**Last Updated:** 2026-02-12

## Project Reference

**Core Value:** Seamless, always-listening MIDI conversation with an AI — play something on your keyboard and get instant feedback and demonstrations without any manual triggering.

**Current Focus:** v2.0 AI Playback & Chord Recognition — defining requirements

## Current Position

**Phase:** Not started (defining requirements)
**Plan:** --
**Status:** Defining requirements
**Progress:** [░░░░░░░░░░] 0%

### Active Requirements
Pending — requirements being defined for v2.0.

## Performance Metrics

**Previous Milestone:** v1.0 — Always-Listening Conversation Loop (COMPLETE)
- Total phases: 3
- Total plans: 5
- All 7 LOOP requirements satisfied

**Current Milestone:** v2.0 — AI Playback & Chord Recognition
- Total phases: TBD
- Requirements: TBD
- Progress: 0%

## Accumulated Context

### Key Decisions

| Date | Decision | Rationale | Impact |
|------|----------|-----------|--------|
| 2026-02-11 | Actor model with Tokio | Standard pattern for concurrent MIDI + API + UI | Foundation for all features |
| 2026-02-12 | Dual-channel topology | Conversation manager forwards events to terminal UI | Event routing architecture |
| 2026-02-12 | Jazz theory teacher prompt | Direct teaching style with MIDI note suggestions | Claude persona established |
| 2026-02-12 | Claude tool use for MIDI playback | Natural pattern — Claude decides when to demonstrate | v2 architectural decision |
| 2026-02-12 | Chords only for v2 | Keep scope focused, sequences in v3 | Milestone boundary |

### Architecture Notes
- Actor model: MIDI Monitor, Conversation Manager, Terminal UI, Main Orchestrator
- Message passing via bounded mpsc channels (capacity 32)
- Dual-channel: MIDI → [primary] → Conversation Manager → [ui] → Terminal UI
- claudius crate v0.16.0 for Claude API (Model::Custom for Sonnet 4.5)
- Existing midi.rs: play_events(), setup_midi_collector(), fetch_musical_events()
- 100ms polling with Arc<Mutex<MidiCollector>> for MIDI monitoring
- TerminalGuard RAII for panic-safe terminal restoration

### Watch For
- Claude tool use within streaming API (claudius crate support unclear)
- MIDI callback blocking (still using Mutex, not lock-free)
- Context explosion (musical JSON is verbose)
- Feedback loops (AI hearing its own MIDI output when it plays back)

## Session Continuity

### Last Session Summary

**Date:** 2026-02-12
**Activities:** Completed v1.0 milestone (all 3 phases). Started v2.0 milestone initialization.
**Outcome:** v1 shipped, v2 scope defined: AI MIDI playback + chord recognition

### Next Session Goals
1. Complete v2 requirements definition
2. Research domain (tool use, chord recognition)
3. Create roadmap
4. Begin phase execution

---

*State initialized: 2026-02-11 | Reset: 2026-02-12 for v2.0 milestone*
