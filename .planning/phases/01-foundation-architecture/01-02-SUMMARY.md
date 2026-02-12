---
phase: 01-foundation-architecture
plan: 02
subsystem: actor-infrastructure
tags: [tokio, actors, terminal-ui, ratatui, orchestration, shutdown]

dependency_graph:
  requires:
    - 01-01: SystemEvent types and module structure
  provides:
    - Main orchestrator with actor spawning and channel wiring
    - Terminal UI actor with ratatui rendering
    - Graceful shutdown coordination via CancellationToken
    - Working end-to-end application demonstrating actor communication
  affects:
    - src/main.rs: Now the orchestrator entry point
    - src/actors/terminal_ui.rs: Full actor implementation
    - Cargo.toml: tokio-util dependency added

tech_stack:
  added:
    - tokio_util::sync::CancellationToken for coordinated shutdown
    - ratatui for terminal UI rendering
    - crossterm EventStream for async keyboard input
    - tokio::select! for concurrent event handling
  patterns:
    - Actor model with message passing via mpsc channels
    - TerminalGuard RAII pattern for panic-safe terminal restoration
    - Tokio spawning with JoinHandle error propagation
    - Channel capacity management (32 buffer for SystemEvent)

key_files:
  created:
    - None (all files existed from 01-01)
  modified:
    - src/main.rs: Main orchestrator implementation
    - src/actors/terminal_ui.rs: Terminal UI actor implementation
    - Cargo.toml: Added tokio-util dependency

decisions:
  - decision: "Use CancellationToken instead of custom Arc<AtomicBool>"
    rationale: "Standard Tokio pattern, cleaner API, better integration with select!"
    impact: "All actors can await cancellation signal uniformly"

  - decision: "Single mpsc channel (capacity 32) with UI as sole consumer"
    rationale: "Centralized display logic, simpler routing than per-actor channels"
    impact: "All actors send to event_tx, only terminal_ui receives"

  - decision: "TerminalGuard RAII pattern for terminal restoration"
    rationale: "Guarantees terminal cleanup even on panic (research pitfall #5)"
    impact: "Terminal always restored, no raw mode artifacts on crashes"

  - decision: "100ms tick interval for rendering (10 fps)"
    rationale: "Sufficient for text-based scrolling UI, avoids excessive CPU usage"
    impact: "Responsive but efficient terminal updates"

  - decision: "No borders/panes/status bars in terminal UI"
    rationale: "User decision: minimal chat-log style display"
    impact: "Clean, simple Paragraph widget with auto-scroll"

metrics:
  duration: "Plan started 2026-02-11, completed 2026-02-12"
  tasks_completed: 3
  commits: 4
  files_modified: 3
  loc_added: ~250 (main.rs + terminal_ui.rs combined)
---

# Phase 01 Plan 02: Main Orchestrator and Terminal UI Actor

**One-liner:** Tokio-based actor orchestrator with ratatui terminal UI, mpsc channel routing, and CancellationToken shutdown coordination

## What Was Built

This plan implemented the core actor infrastructure: a main orchestrator that spawns concurrent Tokio tasks, routes messages via typed mpsc channels, and coordinates graceful shutdown. The terminal UI actor demonstrates the architecture works end-to-end by rendering SystemEvent messages in a scrolling chat-log display.

### Task Execution Summary

| Task | Name | Commit | Status |
|------|------|--------|--------|
| 1 | Implement main orchestrator with channel wiring and shutdown coordination | b662b3e | Complete |
| 2 | Implement terminal UI actor with ratatui scrolling text display | ce7ef5d | Complete |
| 3 | Verify terminal UI and shutdown behavior | — | Complete (human verified) |

Additional commits:
- 1ad98e8: Fix invalid tokio feature from claudius dependency

### Architecture Implemented

**Main Orchestrator (src/main.rs):**
- Creates CancellationToken for shutdown coordination
- Spawns Ctrl+C handler as separate task
- Creates mpsc::channel<SystemEvent> with capacity 32
- Sends initial Info messages ("MidiChat starting...", "Press 'q' to quit.")
- Spawns terminal UI actor as Tokio task
- Awaits shutdown signal, drops event_tx, waits for UI cleanup

**Terminal UI Actor (src/actors/terminal_ui.rs):**
- TerminalGuard struct: RAII pattern ensures terminal restoration on Drop (even on panic)
- TerminalState: Tracks lines buffer, scroll offset, handles SystemEvent variants
- Main loop with tokio::select!:
  - events.recv() for SystemEvent messages from other actors
  - crossterm EventStream for keyboard input ('q' triggers shutdown)
  - tick_interval (100ms) for rendering at ~10fps
  - shutdown.cancelled() for orchestrator-triggered shutdown
- Renders scrolling chat-log with ratatui Paragraph widget
- Auto-scrolls to bottom as new content arrives
- Color-coded messages: white (Info), cyan (UserFinishedPlaying), green (Claude), red (Error)

### Verification Results

**User confirmed:**
- cargo run shows "MidiChat starting..." and "Press 'q' to quit." in scrolling terminal UI
- Pressing 'q' exits cleanly with terminal restored (cursor visible, echo works)
- No raw mode artifacts or corrupted terminal state

**Automated checks:**
- cargo build: Zero errors
- grep "CancellationToken" src/main.rs: Confirmed shutdown coordination present
- grep "mpsc::channel" src/main.rs: Confirmed channel infrastructure present
- grep "EventStream" src/actors/terminal_ui.rs: Confirmed async terminal event handling

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing Critical Functionality] Added tokio-util dependency**
- **Found during:** Task 1 (implementing main orchestrator)
- **Issue:** CancellationToken not available in main tokio crate
- **Fix:** Added tokio-util = "0.7.14" to Cargo.toml
- **Files modified:** Cargo.toml
- **Commit:** b662b3e (part of main orchestrator implementation)

**2. [Rule 1 - Bug] Removed invalid tokio feature from claudius dependency**
- **Found during:** Task 2 (cargo build after terminal UI implementation)
- **Issue:** claudius doesn't support tokio feature, causing build error
- **Fix:** Removed features = ["tokio"] from claudius dependency line
- **Files modified:** Cargo.toml
- **Commit:** 1ad98e8

## Success Criteria Met

- [x] Main orchestrator spawns terminal UI actor as concurrent Tokio task
- [x] Actors communicate via mpsc::channel<SystemEvent> with capacity 32
- [x] Terminal UI renders scrolling text (chat-log style, no borders/panes per user decision)
- [x] 'q' and Ctrl+C both trigger graceful shutdown via CancellationToken
- [x] Terminal always restored to normal state, even on panic (TerminalGuard)
- [x] Application starts immediately with cargo run (no prompts per user decision)
- [x] Architecture ready for Phase 2 (MIDI actor) and Phase 3 (Claude actor) to plug in

## Technical Notes

**Actor Communication Pattern:**
- Single producer (will be multiple in Phase 2+), single consumer (terminal UI)
- Channel capacity 32 provides backpressure protection
- event_tx is cloneable; future actors (MIDI, Claude) will get clones
- Dropping all event_tx instances signals UI actor to exit (recv() returns None)

**Shutdown Flow:**
1. User presses 'q' OR Ctrl+C detected
2. CancellationToken.cancel() called
3. Main orchestrator awakens from shutdown_token.cancelled().await
4. event_tx dropped, signaling no more events will be sent
5. UI actor's recv() returns None, breaks loop, TerminalGuard drops
6. Terminal restored, JoinHandle awaited, main exits

**Panic Safety:**
- TerminalGuard implements Drop, always restores terminal state
- JoinHandle.await captures actor panics (per research pitfall #6)
- eprintln! logs actor errors after terminal cleanup

**Ready for Phase 2:**
- MIDI actor will receive event_tx.clone() to send UserPlaying/UserFinishedPlaying events
- Conversation Manager actor will receive event_tx.clone() to send Claude events
- All actors receive shutdown_token.clone() for coordinated shutdown
- No changes needed to orchestrator structure -- just spawn more actors

## Self-Check: PASSED

**Files verified to exist:**
```
FOUND: src/main.rs
FOUND: src/actors/terminal_ui.rs
FOUND: Cargo.toml
```

**Commits verified to exist:**
```
FOUND: b662b3e
FOUND: ce7ef5d
FOUND: 1ad98e8
```

**Functionality verified:**
- User confirmed terminal UI displays correctly
- User confirmed 'q' exits cleanly with terminal restored
- Architecture skeleton ready for Phase 2 MIDI integration
