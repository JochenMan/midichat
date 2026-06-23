# Roadmap: MidiChat

**Created:** 2026-02-11
**Depth:** Quick (3-5 phases per milestone)

## Milestones

- ✅ **v1.0 Always-Listening Conversation Loop** - Phases 1-3 (shipped 2026-02-12)
- 🚧 **v2.0 AI Playback & Chord Recognition** - Phases 4-5 (in progress)

## Overview

**v1.0:** Established always-listening MIDI conversation foundation with actor-based architecture, pause detection, and Claude streaming integration.

**v2.0:** Adds two transformative capabilities: Claude-driven MIDI playback via tool use, and intelligent chord recognition with display. The app now recognizes what you play ("You played: Dm7") and Claude can demonstrate chords on your keyboard during conversation.

## Phases

<details>
<summary>✅ v1.0 Always-Listening Conversation Loop (Phases 1-3) - SHIPPED 2026-02-12</summary>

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
- [x] 01-01-PLAN.md -- Dependency overhaul, module structure, and SystemEvent message types
- [x] 01-02-PLAN.md -- Actor infrastructure with terminal UI and graceful shutdown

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
- [x] 03-01-PLAN.md -- Conversation manager actor with Claude streaming and event forwarding
- [x] 03-02-PLAN.md -- Orchestrator wiring with dual-channel topology and end-to-end verification

**Status:** Complete (2026-02-12)

</details>

---

### 🚧 v2.0 AI Playback & Chord Recognition (In Progress)

**Milestone Goal:** Claude can demonstrate musical ideas by playing chords on the user's keyboard, and the app displays recognized chord names instead of raw MIDI numbers.

#### Phase 4: Chord Recognition

**Goal:** App recognizes and displays chord names from MIDI note groups

**Dependencies:** Phase 3 (requires working conversation loop)

**Requirements:**
- CHORD-01: App displays recognized chord names from MIDI note groups in terminal
- CHORD-02: App handles single notes, intervals, and common chord qualities
- CHORD-03: Claude receives chord names instead of raw MIDI numbers in conversation context

**Success Criteria:**
1. User sees recognized chord name (e.g., "Dm7", "G7", "Cmaj7") displayed in terminal after playing
2. App correctly identifies single notes, intervals, and common chord qualities (major, minor, dominant 7, diminished, augmented, sus)
3. App displays chord inversions correctly (e.g., "C major (1st inversion)" for C/E)
4. Claude receives chord names instead of raw MIDI numbers in conversation context
5. Edge cases handled gracefully (single notes shown as note names, clusters shown as "notes", ambiguous chords labeled)

**Plans:** 2 plans

Plans:
- [x] 04-01-PLAN.md -- Chord recognition module with TDD (pure function, music-note crate)
- [x] 04-02-PLAN.md -- Integrate chord names into terminal UI and Claude conversation context

**Status:** Complete (2026-02-26)

---

#### Phase 5: MIDI Output & Tool Use Integration

**Goal:** Claude can play chords on the user's keyboard via tool use

**Dependencies:** Phase 4 (requires chord recognition for enriched Claude context)

**Requirements:**
- PLAY-01: Claude can play chords on the user's keyboard via tool use (play_chord tool)
- PLAY-02: MIDI feedback loop prevention
- PLAY-03: MIDI playback is non-blocking
- PLAY-04: Terminal UI shows visual indicator when Claude plays a chord

**Success Criteria:**
1. Claude can call play_chord tool during conversation streaming
2. User hears chord played on their MIDI keyboard when Claude demonstrates
3. Terminal shows visual indicator when Claude plays (e.g., "Claude played: Dm7")
4. MIDI feedback loop is prevented — Claude's playback does not trigger a new conversation turn
5. Text streaming continues without stalling during chord playback (non-blocking)

**Plans:** 3/3 plans complete

Plans:
- [x] 05-01-PLAN.md — MIDI output setup, feedback gate, and collector wiring (midi.rs, midi_monitor.rs)
- [x] 05-02-PLAN.md — ClaudePlayedChord event and terminal UI indicator (events.rs, terminal_ui.rs)
- [x] 05-03-PLAN.md — play_chord tool definition, streaming tool loop, gated non-blocking playback, and main.rs wiring (conversation.rs, main.rs)

**Status:** Complete

---

## Progress

**Execution Order:**
Phases execute in numeric order: 1 → 2 → 3 → 4 → 5

| Phase | Milestone | Requirements | Plans | Status | Completed |
|-------|-----------|--------------|-------|--------|-----------|
| 1. Foundation & Architecture | v1.0 | Infrastructure | 2/2 | Complete | 2026-02-12 |
| 2. MIDI Monitoring & Pause Detection | v1.0 | LOOP-01, LOOP-02 | 1/1 | Complete | 2026-02-12 |
| 3. Claude Integration & Conversation Loop | v1.0 | LOOP-03 to LOOP-07 | 2/2 | Complete | 2026-02-12 |
| 4. Chord Recognition | v2.0 | CHORD-01 to CHORD-03 | 2/2 | Complete | 2026-02-26 |
| 5. MIDI Output & Tool Use Integration | v2.0 | PLAY-01 to PLAY-04 | 3/3 | Complete | 2026-06-23 |

**Overall Progress:** 5/5 phases complete (100%)

**Requirements Coverage:**
- v1.0: 7/7 requirements mapped (100%)
- v2.0: 7/7 requirements mapped (100%)

---

## Notes

### v1.0 Phase Rationale

**Phase 1 (Foundation):** Must establish message-passing architecture before any features. Actor model with Tokio is the proven pattern for concurrent MIDI, API, and UI systems. This phase creates the skeleton that Phases 2-3 flesh out.

**Phase 2 (MIDI Monitoring):** The always-listening capability is the core differentiator. Must prove pause detection works reliably before integrating Claude. This phase delivers the first half of the conversation loop: recognizing when user finishes playing.

**Phase 3 (Conversation Loop):** Completes the v1 value proposition. With MIDI monitoring proven, this phase adds Claude integration and closes the loop: pause triggers API call, response streams back, user can play again. This is the full "seamless conversation" experience.

### v2.0 Phase Rationale

**Phase 4 (Chord Recognition first):** Pure function with zero dependencies on tool use or MIDI output. Immediate user value ("You played: Dm7"). De-risks music theory algorithms before they become part of Claude's input context. Proves inversion detection works correctly.

**Phase 5 (Tool Use second):** Core new capability requiring careful stream event handling. All playback requirements are tightly coupled (tool definition, execution, feedback prevention, non-blocking I/O, UI indicator). Most complex phase due to multi-turn tool use loop within streaming API. Highest risk, tackled after chord recognition is proven.

**Dependency chain:** Phase 4 (standalone) → Phase 5 (uses Phase 4 chord names for Claude context enrichment).

### Depth Calibration

Quick depth (3-5 phases per milestone) applied:
- v1.0: 3 phases (minimal delivery boundaries for foundational capability)
- v2.0: 2 phases (natural clustering: chord recognition standalone, all playback requirements coupled)

### Coverage Validation

**v2.0 Requirements Mapped:**
- CHORD-01 → Phase 4
- CHORD-02 → Phase 4
- CHORD-03 → Phase 4
- PLAY-01 → Phase 5
- PLAY-02 → Phase 5
- PLAY-03 → Phase 5
- PLAY-04 → Phase 5

Coverage: 7/7 v2.0 requirements (100%)

### Research Integration

Research identified critical pitfalls and prevention strategies:
- **Phase 4:** Inversion detection, single note handling, enharmonic spelling
- **Phase 5:** MIDI feedback loop prevention, tool use stream events, blocking I/O, tool result response

All pitfalls have concrete mitigation plans documented in research/SUMMARY.md.

---

*Last updated: 2026-06-23 after Phase 5 planning*
