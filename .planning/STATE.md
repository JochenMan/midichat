# Project State: MidiChat

**Last Updated:** 2026-02-12

## Project Reference

**Core Value:** Seamless, always-listening MIDI conversation with an AI — play something on your keyboard and get instant feedback and demonstrations without any manual triggering.

**Current Focus:** Phase 3 (Claude Integration & Conversation Loop) - Integrating Claude API for conversational AI responses to piano playing

## Current Position

**Phase:** 3 of 3 (Claude Integration & Conversation Loop)
**Plan:** 2 of 2 (in progress)
**Status:** In Progress
**Progress:** [█████████░] 50%

### Active Requirements
- LOOP-04: Claude API integration with streaming responses
- LOOP-05: Conversation history maintained across exchanges
- LOOP-06: Musical events formatted as JSON for Claude input
- LOOP-07: Complete conversation loop (play → pause → Claude → display → repeat)

### Current Success Criteria
1. ✅ Conversation manager actor compiles and integrates Claude streaming API
2. ✅ Actor maintains conversation history as Vec<MessageParam>
3. ✅ Musical events formatted as JSON for Claude understanding
4. ✅ ClaudeStreamDelta events emitted for real-time display
5. ✅ Errors from Claude API handled gracefully without crashing
6. ⏳ Conversation actor wired into main orchestrator (Plan 03-02)
7. ⏳ Full conversation loop works end-to-end (Plan 03-02)

## Performance Metrics

**Milestone:** v1 - Always-Listening Conversation Loop
- Total phases: 3
- Completed: 2
- Remaining: 1
- Progress: 83%

**Requirements:**
- Total v1: 7
- Completed: 5 (LOOP-01 through LOOP-05: SystemEvent types, MIDI monitoring, Pause detection, Claude API, Conversation history)
- In progress: 0
- Remaining: 2 (LOOP-06: Musical event formatting, LOOP-07: Complete conversation loop)

**Velocity:**
- Phases per session: ~1-2 phases per session
- Plans per phase: Target 1-3 (quick depth)
- Average plan duration: 214 seconds (~3.5 minutes)
- Phase 1 Plan 01 completed: 165 seconds, 2 tasks, 8 files
- Phase 1 Plan 02 completed: 70 seconds, 3 tasks, 3 files
- Phase 2 Plan 01 completed: 311 seconds, 3 tasks, 3 files
- Phase 3 Plan 01 completed: 322 seconds, 2 tasks, 3 files

**Recent Plans:**
| Plan | Duration | Tasks | Files | Status |
|------|----------|-------|-------|--------|
| 01-01 | 165s | 2 | 8 (6 created, 2 modified) | ✅ Complete |
| 01-02 | 70s | 3 | 3 (3 modified) | ✅ Complete |
| 02-01 | 311s | 3 | 3 (1 created, 2 modified) | ✅ Complete |
| 03-01 | 322s | 2 | 3 (1 created, 2 modified) | ✅ Complete |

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
| 2026-02-12 | Event forwarding pattern: conversation manager owns event_rx | Simplest solution for multiple event consumers without broadcast channels | Conversation manager receives all events, forwards to terminal UI, processes UserFinishedPlaying |
| 2026-02-12 | Use Claude 3.7 Sonnet Latest as default model | Most recent stable Sonnet model, good balance of capability and cost | Users can override in config.toml for different model tiers |
| 2026-02-12 | Default max_tokens to 1024 for Claude responses | Allows 1-3 paragraph responses without excessive verbosity | Appropriate for conversational music teacher feedback |
| 2026-02-12 | Redact api_key in Debug impl for ClaudeConfig | Security best practice prevents accidental logging of credentials | API key never exposed in logs or error messages |
| 2026-02-12 | Use tokio::pin! for Claude streaming API | claudius returns !Unpin stream, requires pinning for .next() | Avoids heap allocation overhead of Box::pin |

### Active TODOs

- [x] Plan Phase 1: Foundation & Architecture
- [x] Define SystemEvent message types for actor communication
- [x] Integrate ratatui for terminal UI rendering (dependency added)
- [x] Add claudius dependency for Claude API integration
- [x] Set up Tokio runtime and actor spawning infrastructure (Plan 02)
- [x] Implement terminal UI actor (Plan 02)
- [x] Implement MIDI monitor actor with pause detection (Phase 2)
- [x] Verify MIDI monitoring works with real keyboard (Phase 2)
- [x] Plan Phase 3: Claude Integration and Conversation Loop
- [x] Implement Conversation Manager actor (Plan 03-01)
- [x] Integrate Claude API streaming for musical conversation (Plan 03-01)
- [ ] Wire conversation manager into main orchestrator (Plan 03-02)
- [ ] Complete full conversation loop (play → pause → Claude → display → repeat) (Plan 03-02)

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
**Agent:** `/gsd:execute-phase` executor (Plan 03-01)
**Activities:**
- Executed Plan 03-01: Conversation Manager Actor implementation
- Extended ClaudeConfig with optional model and max_tokens fields
- Implemented redacted Debug trait for ClaudeConfig (security: api_key never logged)
- Created conversation.rs actor with Claude streaming API integration
- Implemented event forwarding pattern (conversation manager → terminal UI)
- Built conversation history management with Vec<MessageParam>
- Formatted musical events as JSON for Claude consumption
- Implemented error resilience (ClaudeError events without actor crash)
- Created 2 feature commits + SUMMARY.md with complete self-check

**Outcome:** Phase 3 Plan 01 complete. Conversation manager actor ready for orchestrator wiring in Plan 03-02.

**Stopped At:** Completed 03-01-PLAN.md execution and SUMMARY.md creation

### Next Session Goals

1. Execute Plan 03-02: Wire conversation manager into main orchestrator
2. Create new event channel for conversation → terminal UI forwarding
3. Pass ClaudeConfig from main to conversation actor spawn
4. Add conversation actor to shutdown sequence
5. Test full conversation loop: play → pause → Claude response → display → repeat
6. Verify complete v1 always-listening conversation loop works end-to-end

### Context for Future Agents

**Architecture notes:**
- Actor model with Tokio: MIDI Monitor, Conversation Manager, Terminal UI, Main Orchestrator
- Message passing via bounded mpsc channels (backpressure management)
- Research suggests lock-free MIDI callbacks needed (current code has Mutex violations)
- Claude API is stateless; app maintains full conversation history

**Implementation priorities:**
- ✅ Phase 1: Prove actors can communicate
- ✅ Phase 2: Prove pause detection works (1500ms threshold)
- ⏳ Phase 3: Prove full loop works (play → pause → Claude → display → repeat)
  - ✅ Plan 01: Conversation manager actor implemented
  - ⏳ Plan 02: Orchestrator wiring and end-to-end testing

**Watch for:**
- MIDI callback blocking (must be lock-free)
- Context explosion (musical JSON is verbose, hits token limits fast)
- Feedback loops (AI hearing its own MIDI output)

---

*State initialized: 2026-02-11 after roadmap creation*
