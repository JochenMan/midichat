# Project State: MidiChat

**Last Updated:** 2026-02-12

## Project Reference

**Core Value:** Seamless, always-listening MIDI conversation with an AI — play something on your keyboard and get instant feedback and demonstrations without any manual triggering.

**Current Focus:** Phase 1 (Foundation & Architecture) - Establishing actor-based architecture with message passing infrastructure

## Current Position

**Phase:** 1 of 3 (Foundation & Architecture)
**Plan:** 3 of 3 (estimated)
**Status:** In progress
**Progress:** [██████████████████████████] 100% (2/2 plans complete in phase 1)

### Active Requirements
- Infrastructure phase (enables LOOP-01 through LOOP-07)

### Current Success Criteria
1. ✅ SystemEvent message types defined for inter-actor communication
2. ✅ Tokio multi-threaded runtime configured and spawning concurrent tasks
3. ✅ Main orchestrator can spawn actor tasks and route messages via mpsc channels
4. ✅ Basic terminal UI displays messages from system events
5. ✅ Project compiles with tokio, ratatui, crossterm, and claudius dependencies integrated

## Performance Metrics

**Milestone:** v1 - Always-Listening Conversation Loop
- Total phases: 3
- Completed: 0
- Remaining: 3
- Progress: 0%

**Requirements:**
- Total v1: 7
- Completed: 0
- In progress: 1 (LOOP-01: SystemEvent types)
- Remaining: 6

**Velocity:**
- Phases per session: N/A (no phases completed yet)
- Plans per phase: Target 1-3 (quick depth)
- Phase 1 Plan 01 completed: 165 seconds, 2 tasks, 8 files
- Phase 1 Plan 02 completed: 70 seconds, 3 tasks, 3 files

**Recent Plans:**
| Plan | Duration | Tasks | Files | Status |
|------|----------|-------|-------|--------|
| 01-01 | 165s | 2 | 8 (6 created, 2 modified) | ✅ Complete |
| 01-02 | 70s | 3 | 3 (3 modified) | ✅ Complete |

## Accumulated Context

### Key Decisions

| Date | Decision | Rationale | Impact |
|------|----------|-----------|--------|
| 2026-02-11 | Three-phase roadmap for v1 | Quick depth + tightly coupled requirements = minimal phases | All LOOP requirements fit in 3 delivery boundaries |
| 2026-02-11 | Defer real-time safety and streaming polish | Not in v1 requirements; research suggests Phase 2+ features | Keep v1 focused on proving conversation loop |
| 2026-02-11 | Actor model with Tokio | Standard pattern for concurrent MIDI + API + UI | Foundation phase creates architecture skeleton |
| 2026-02-11 | Remove all MCP server infrastructure | Project transitioning to standalone actor-based application | Clean slate for actor implementation, no MCP coupling |
| 2026-02-11 | Preserve all MIDI functionality in dedicated modules | Proven MIDI logic should not be rewritten | Zero regression risk for MIDI features |
| 2026-02-11 | Create SystemEvent enum with typed variants | Type-safe message passing enables compiler-enforced actor contracts | All actors communicate via this enum, no dynamic dispatch |
| 2026-02-11 | Add ClaudeConfig to config.toml | Keeps all application configuration in one place | Claude API key configurable without environment variables |
| 2026-02-12 | Use CancellationToken instead of custom Arc<AtomicBool> | Standard Tokio pattern, cleaner API, better integration with select! | All actors can await cancellation signal uniformly |
| 2026-02-12 | Single mpsc channel (capacity 32) with terminal UI as sole consumer | Centralized display logic, simpler routing than per-actor channels | All actors send to event_tx, only terminal_ui receives |
| 2026-02-12 | TerminalGuard RAII pattern for panic-safe terminal restoration | Guarantees terminal cleanup even on panic (research pitfall #5) | Terminal always restored, no raw mode artifacts on crashes |

### Active TODOs

- [x] Plan Phase 1: Foundation & Architecture
- [x] Define SystemEvent message types for actor communication
- [x] Integrate ratatui for terminal UI rendering (dependency added)
- [x] Add claudius dependency for Claude API integration
- [x] Set up Tokio runtime and actor spawning infrastructure (Plan 02)
- [x] Implement terminal UI actor (Plan 02)
- [ ] Implement MIDI monitor actor (Plan 03)
- [ ] Integrate Claude API and conversation manager (Phase 2 or 3)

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

**Date:** 2026-02-12
**Agent:** `/gsd:execute-phase` executor (Plan 01-02)
**Activities:**
- Implemented main orchestrator in src/main.rs with Tokio actor spawning
- Created CancellationToken-based shutdown coordination (Ctrl+C and 'q' key)
- Set up mpsc::channel<SystemEvent> with capacity 32 for message routing
- Implemented terminal UI actor with ratatui scrolling display
- Created TerminalGuard RAII pattern for panic-safe terminal restoration
- Implemented tokio::select! event loop handling keyboard, messages, render ticks
- User verified: terminal displays correctly, 'q' exits cleanly, terminal restored
- Created 4 commits (orchestrator + UI + dependency fix + docs)

**Outcome:** Plan 01-02 complete. Working end-to-end application with actor communication demonstrated.

**Stopped At:** Completed 01-02-PLAN.md execution

### Next Session Goals

1. Continue Phase 1: Execute Plan 03 (MIDI monitor actor integration)
2. Wire MIDI input into actor infrastructure
3. Implement pause detection and UserFinishedPlaying event emission
4. Test full MIDI → SystemEvent → Terminal UI flow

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
