# Roadmap: MidiChat

**Created:** 2026-02-11
**Depth:** Quick (3-5 phases)
**Coverage:** 7/7 v1 requirements mapped

## Overview

MidiChat transforms from a passive MCP tool server into an active, always-listening AI music teacher. The roadmap delivers three core capabilities sequentially: foundational architecture for actor-based concurrency, MIDI monitoring with automatic pause detection, and Claude-driven conversational loop with streaming responses. Each phase builds on the previous, enabling end-to-end verification at each milestone.

## Phases

### Phase 1: Foundation & Architecture

**Goal:** Project has actor-based architecture with message passing infrastructure

**Dependencies:** None (foundation phase)

**Requirements:**
- (Infrastructure phase - enables all LOOP requirements)

**Success Criteria:**
1. SystemEvent message types defined for inter-actor communication (UserFinishedPlaying, ClaudeResponse, etc.)
2. Tokio multi-threaded runtime configured and spawning concurrent tasks
3. Main orchestrator can spawn actor tasks and route messages via mpsc channels
4. Basic terminal UI displays messages from system events (text rendering only, no interactivity yet)
5. Project compiles with tokio, ratatui, crossterm, and claudius dependencies integrated

**Plans:** 2 plans

Plans:
- [ ] 01-01-PLAN.md -- Dependency overhaul, module structure, and SystemEvent message types
- [ ] 01-02-PLAN.md -- Actor infrastructure with terminal UI and graceful shutdown

**Status:** Complete (2026-02-12)

---

### Phase 2: MIDI Monitoring & Pause Detection

**Goal:** User can play MIDI keyboard and app automatically detects when playing stops

**Dependencies:** Phase 1 (requires actor infrastructure and message types)

**Requirements:**
- LOOP-01: App continuously monitors MIDI input without manual triggering
- LOOP-02: App detects when user stops playing (pause detection)

**Success Criteria:**
1. MIDI Monitor actor continuously receives MIDI events from connected keyboard
2. App detects 1500ms pause after last note-off and emits UserFinishedPlaying event
3. Terminal displays notification when pause detected (confirms detection working)
4. User can play notes, pause, and see "finished playing" indication without manual triggering
5. MIDI event filtering prevents app from hearing its own output (feedback loop prevention)

**Plans:** 1 plan

Plans:
- [x] 02-01-PLAN.md -- MIDI monitor actor with pause detection and orchestrator wiring

**Status:** Complete (2026-02-12)

---

### Phase 3: Claude Integration & Conversation Loop

**Goal:** User experiences full conversation cycle: play notes, AI responds with text and context

**Dependencies:** Phase 2 (requires MIDI monitoring and pause detection)

**Requirements:**
- LOOP-03: When pause detected, app automatically sends musical events to Claude
- LOOP-04: Claude's text response streams into terminal in real-time
- LOOP-05: Full cycle repeats automatically: play -> AI responds -> play again (no manual steps)
- LOOP-06: App drives conversation with Claude API (not passive MCP server)
- LOOP-07: Terminal displays flowing conversation (user's playing + AI responses)

**Success Criteria:**
1. When pause detected, app formats musical events and sends to Claude API with conversation history
2. Claude's text response streams into terminal incrementally as tokens arrive (not buffered)
3. Terminal displays conversation flow: recognized notes/chords user played, followed by AI's response
4. After AI responds, user can immediately play again and cycle repeats without any manual action
5. Conversation maintains context across multiple play-pause-respond cycles within a session

**Plans:** 2 plans

Plans:
- [ ] 03-01-PLAN.md -- Conversation manager actor with Claude streaming and event forwarding
- [ ] 03-02-PLAN.md -- Orchestrator wiring with dual-channel topology and end-to-end verification

**Status:** In Progress

---

## Progress

| Phase | Status | Requirements | Success Criteria |
|-------|--------|--------------|------------------|
| 1 - Foundation & Architecture | Complete | Infrastructure | 5 criteria |
| 2 - MIDI Monitoring & Pause Detection | Complete | LOOP-01, LOOP-02 | 5 criteria |
| 3 - Claude Integration & Conversation Loop | In Progress | LOOP-03, LOOP-04, LOOP-05, LOOP-06, LOOP-07 | 5 criteria |

**Overall Progress:** 2/3 phases complete (67%)

**Requirements Coverage:** 7/7 v1 requirements mapped (100%)

---

## Notes

### Phase Rationale

**Phase 1 (Foundation):** Must establish message-passing architecture before any features. Actor model with Tokio is the proven pattern for concurrent MIDI, API, and UI systems. This phase creates the skeleton that Phases 2-3 flesh out.

**Phase 2 (MIDI Monitoring):** The always-listening capability is the core differentiator. Must prove pause detection works reliably before integrating Claude. This phase delivers the first half of the conversation loop: recognizing when user finishes playing.

**Phase 3 (Conversation Loop):** Completes the v1 value proposition. With MIDI monitoring proven, this phase adds Claude integration and closes the loop: pause triggers API call, response streams back, user can play again. This is the full "seamless conversation" experience.

### Depth Calibration

Quick depth (3-5 phases) applied by combining tightly coupled requirements into minimal delivery boundaries. All 7 LOOP requirements contribute to one capability (conversation loop), so they're split only where verification boundaries exist: (1) infrastructure works, (2) MIDI detection works, (3) full cycle works.

### Research Integration

Research identified 5-phase structure with separate phases for real-time safety, streaming improvements, and jazz theory. However, v1 requirements don't include those features (they're v2: MUSC-01 to MUSC-05, JAZZ-01 to JAZZ-03, QOL-01 to QOL-04). This roadmap delivers only v1 requirements; advanced features deferred to future milestones.

Research flags noted:
- Phase 2 may need research on lock-free MIDI callbacks (ringbuf, basedrop)
- Phase 3 may need research on streaming structured data from Claude

These will be addressed during `/gsd:plan-phase` if complexity emerges.

---

*Last updated: 2026-02-12 after phase 3 planning complete*
