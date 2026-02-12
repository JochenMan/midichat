# Project State: MidiChat

**Last Updated:** 2026-02-12

## Project Reference

**Core Value:** Seamless, always-listening MIDI conversation with an AI — play something on your keyboard and get instant feedback and demonstrations without any manual triggering.

**Current Focus:** Phase 2 (MIDI Monitoring & Pause Detection) - Implementing continuous MIDI monitoring with automatic pause detection

## Current Position

**Phase:** 2 of 3 (MIDI Monitoring & Pause Detection)
**Plan:** 1 of 1 (completed)
**Status:** Complete
**Progress:** [██████████] 100%

### Active Requirements
- LOOP-02: MIDI monitoring continuously receives keyboard input
- LOOP-03: Pause detection triggers after 1500ms silence

### Current Success Criteria
1. ✅ MIDI Monitor actor continuously receives MIDI events from connected keyboard
2. ✅ App detects 1500ms pause after last note-off and emits UserFinishedPlaying event
3. ✅ Terminal displays notification when pause detected (shows what user played)
4. ✅ User can play notes, pause, and see "finished playing" indication without manual triggering
5. ✅ Separate MIDI input/output ports prevent feedback loops
6. ✅ Both actors (terminal UI + MIDI monitor) coexist and shut down cleanly

## Performance Metrics

**Milestone:** v1 - Always-Listening Conversation Loop
- Total phases: 3
- Completed: 2
- Remaining: 1
- Progress: 67%

**Requirements:**
- Total v1: 7
- Completed: 3 (LOOP-01: SystemEvent types, LOOP-02: MIDI monitoring, LOOP-03: Pause detection)
- In progress: 0
- Remaining: 4 (LOOP-04 through LOOP-07: Claude integration and conversation loop)

**Velocity:**
- Phases per session: ~1-2 phases per session
- Plans per phase: Target 1-3 (quick depth)
- Average plan duration: 182 seconds (~3 minutes)
- Phase 1 Plan 01 completed: 165 seconds, 2 tasks, 8 files
- Phase 1 Plan 02 completed: 70 seconds, 3 tasks, 3 files
- Phase 2 Plan 01 completed: 311 seconds, 3 tasks, 3 files

**Recent Plans:**
| Plan | Duration | Tasks | Files | Status |
|------|----------|-------|-------|--------|
| 01-01 | 165s | 2 | 8 (6 created, 2 modified) | ✅ Complete |
| 01-02 | 70s | 3 | 3 (3 modified) | ✅ Complete |
| 02-01 | 311s | 3 | 3 (1 created, 2 modified) | ✅ Complete |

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
| 2026-02-12 | Reuse existing midi.rs callback infrastructure for MIDI monitoring | setup_midi_collector already provides Arc<Mutex<MidiCollector>> bridge | Zero changes to midi.rs, preserved proven logic, simpler implementation |
| 2026-02-12 | 100ms polling interval for pause detection | 1500ms pause threshold doesn't require sub-millisecond precision | Acceptable latency (~100-200ms), minimal CPU overhead |
| 2026-02-12 | Keep MidiInputConnection alive until actor shutdown | Research pitfall #4: dropping connection stops callbacks immediately | Variable _conn_in lives until shutdown.cancelled() breaks loop |
| 2026-02-12 | Send UserPlaying event once per playing session | Avoid spamming terminal UI with continuous status updates | Cleaner terminal output, is_playing flag prevents repeated emissions |

### Active TODOs

- [x] Plan Phase 1: Foundation & Architecture
- [x] Define SystemEvent message types for actor communication
- [x] Integrate ratatui for terminal UI rendering (dependency added)
- [x] Add claudius dependency for Claude API integration
- [x] Set up Tokio runtime and actor spawning infrastructure (Plan 02)
- [x] Implement terminal UI actor (Plan 02)
- [x] Implement MIDI monitor actor with pause detection (Phase 2)
- [x] Verify MIDI monitoring works with real keyboard (Phase 2)
- [ ] Plan Phase 3: Claude Integration and Conversation Loop
- [ ] Implement Conversation Manager actor
- [ ] Integrate Claude API for musical conversation
- [ ] Complete full conversation loop (play → pause → Claude → MIDI playback → repeat)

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
**Agent:** `/gsd:execute-phase` executor (Plan 02-01 continuation after human verification)
**Activities:**
- Continued execution of 02-01 after checkpoint:human-verify passed
- User confirmed MIDI monitoring and pause detection working correctly
- Created comprehensive SUMMARY.md with frontmatter, dependency graph, and self-check
- Updated STATE.md to reflect Phase 2 completion
- Recorded decisions about MIDI infrastructure reuse and pause detection parameters
- Created 2 feature commits + 1 docs commit

**Outcome:** Phase 2 Plan 01 complete. MIDI Monitor actor successfully integrated, pause detection working, ready for Claude integration.

**Stopped At:** Completed 02-01-PLAN.md execution and SUMMARY.md creation

### Next Session Goals

1. Plan Phase 3: Claude Integration and Conversation Loop
2. Research Claude API integration patterns with claudius library
3. Design Conversation Manager actor
4. Implement full conversation loop: MIDI input → pause detection → Claude API → response display → MIDI playback
5. Verify complete v1 always-listening conversation loop works end-to-end

### Context for Future Agents

**Architecture notes:**
- Actor model with Tokio: MIDI Monitor, Conversation Manager, Terminal UI, Main Orchestrator
- Message passing via bounded mpsc channels (backpressure management)
- Research suggests lock-free MIDI callbacks needed (current code has Mutex violations)
- Claude API is stateless; app maintains full conversation history

**Implementation priorities:**
- ✅ Phase 1: Prove actors can communicate
- ✅ Phase 2: Prove pause detection works (1500ms threshold)
- [ ] Phase 3: Prove full loop works (play → pause → Claude → MIDI playback → repeat)

**Watch for:**
- MIDI callback blocking (must be lock-free)
- Context explosion (musical JSON is verbose, hits token limits fast)
- Feedback loops (AI hearing its own MIDI output)

---

*State initialized: 2026-02-11 after roadmap creation*
