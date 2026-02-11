# Project State: MidiChat

**Last Updated:** 2026-02-11

## Project Reference

**Core Value:** Seamless, always-listening MIDI conversation with an AI — play something on your keyboard and get instant feedback and demonstrations without any manual triggering.

**Current Focus:** Phase 1 (Foundation & Architecture) - Establishing actor-based architecture with message passing infrastructure

## Current Position

**Phase:** 1 of 3 (Foundation & Architecture)
**Plan:** Not yet created
**Status:** Ready to plan
**Progress:** `[░░░░░░░░░░░░░░░░░░░░]` 0% (0/3 phases complete)

### Active Requirements
- Infrastructure phase (enables LOOP-01 through LOOP-07)

### Current Success Criteria
1. SystemEvent message types defined for inter-actor communication
2. Tokio multi-threaded runtime configured and spawning concurrent tasks
3. Main orchestrator can spawn actor tasks and route messages via mpsc channels
4. Basic terminal UI displays messages from system events
5. Project compiles with tokio, ratatui, crossterm, and claudius dependencies integrated

## Performance Metrics

**Milestone:** v1 - Always-Listening Conversation Loop
- Total phases: 3
- Completed: 0
- Remaining: 3
- Progress: 0%

**Requirements:**
- Total v1: 7
- Completed: 0
- In progress: 0
- Remaining: 7

**Velocity:**
- Phases per session: N/A (no phases completed yet)
- Plans per phase: Target 1-3 (quick depth)

## Accumulated Context

### Key Decisions

| Date | Decision | Rationale | Impact |
|------|----------|-----------|--------|
| 2026-02-11 | Three-phase roadmap for v1 | Quick depth + tightly coupled requirements = minimal phases | All LOOP requirements fit in 3 delivery boundaries |
| 2026-02-11 | Defer real-time safety and streaming polish | Not in v1 requirements; research suggests Phase 2+ features | Keep v1 focused on proving conversation loop |
| 2026-02-11 | Actor model with Tokio | Standard pattern for concurrent MIDI + API + UI | Foundation phase creates architecture skeleton |

### Active TODOs

- [ ] Plan Phase 1: Foundation & Architecture
- [ ] Define SystemEvent message types for actor communication
- [ ] Set up Tokio runtime and actor spawning infrastructure
- [ ] Integrate ratatui for terminal UI rendering
- [ ] Add claudius dependency for Claude API integration

### Known Blockers

None currently identified.

### Deferred Items

**Deferred to v2 (not in current roadmap):**
- Real-time safety improvements (lock-free MIDI callbacks, ring buffers)
- Streaming MIDI playback during response
- Jazz theory intelligence (progression detection, contextual demonstrations)
- Quality of life (adjustable playback speed, session memory, custom prompts)
- Musical understanding layer (chord/scale recognition, theory notation)

**Rationale:** v1 requirements focus exclusively on proving the conversation loop. Advanced features depend on v1 working and will be added in future milestones based on user feedback.

## Session Continuity

### Last Session Summary

**Date:** 2026-02-11
**Agent:** `/gsd:new-project` orchestrator
**Activities:**
- Initialized project with PROJECT.md and REQUIREMENTS.md
- Conducted domain research (MIDI + AI + terminal UI integration)
- Created 3-phase roadmap for v1 (Foundation, MIDI Monitoring, Conversation Loop)
- Validated 100% requirement coverage (7/7 v1 requirements mapped)

**Outcome:** Roadmap complete. Ready to plan Phase 1.

### Next Session Goals

1. Run `/gsd:plan-phase 1` to decompose Foundation & Architecture into executable plans
2. Focus on SystemEvent types, Tokio setup, actor spawning, and basic terminal rendering
3. Target 1-3 plans for quick depth (foundation likely needs 2: infrastructure + terminal)

### Context for Future Agents

**Architecture notes:**
- Actor model with Tokio: MIDI Monitor, Conversation Manager, Terminal UI, Main Orchestrator
- Message passing via bounded mpsc channels (backpressure management)
- Research suggests lock-free MIDI callbacks needed (current code has Mutex violations)
- Claude API is stateless; app maintains full conversation history

**Implementation priorities:**
- Phase 1: Prove actors can communicate
- Phase 2: Prove pause detection works (1500ms threshold to start)
- Phase 3: Prove full loop works (play → pause → Claude → display → repeat)

**Watch for:**
- MIDI callback blocking (must be lock-free)
- Context explosion (musical JSON is verbose, hits token limits fast)
- Feedback loops (AI hearing its own MIDI output)

---

*State initialized: 2026-02-11 after roadmap creation*
