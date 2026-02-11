---
phase: 01-foundation-architecture
plan: 01
subsystem: core-architecture
tags:
  - architecture
  - refactoring
  - module-structure
  - actor-foundation
dependency_graph:
  requires: []
  provides:
    - module-structure
    - system-event-types
    - actor-module-skeleton
    - midi-preservation
    - config-structure
  affects:
    - all-future-plans
tech_stack:
  added:
    - tokio-util 0.7 (runtime utilities)
    - ratatui 0.30 (terminal UI framework)
    - crossterm 0.29 (terminal control)
    - claudius 0.16 (Claude API client)
    - futures 0.3 (async utilities)
  removed:
    - rmcp 0.3 (MCP server framework)
    - schemars 1.2.0 (JSON schema)
    - thread 0.0.1 (unnecessary micro-crate)
    - fs 0.0.5 (unnecessary micro-crate)
  patterns:
    - module-based-architecture
    - actor-message-passing-foundation
    - type-safe-events
key_files:
  created:
    - src/types.rs: MusicalEvent and ActiveNotes types
    - src/events.rs: SystemEvent message enum
    - src/config.rs: Config structs with MIDI and Claude sections
    - src/midi.rs: All MIDI I/O functions preserved
    - src/actors/mod.rs: Actor module declarations
    - src/actors/terminal_ui.rs: Placeholder for terminal UI actor
  modified:
    - Cargo.toml: Updated dependencies for actor architecture
    - src/main.rs: Minimal main with module structure and config loading
decisions:
  - decision: "Remove all MCP server infrastructure (rmcp, schemars, ServerHandler, tool macros)"
    rationale: "Project transitioning from MCP tool server to standalone actor-based application"
    impact: "Clean slate for actor implementation, no MCP coupling"
  - decision: "Preserve all existing MIDI functionality in dedicated modules"
    rationale: "MIDI logic (collector, playback, collapsing) is proven and should not be rewritten"
    impact: "Zero regression risk for MIDI features, enables incremental refactoring"
  - decision: "Create SystemEvent enum with typed variants for all inter-actor messages"
    rationale: "Type-safe message passing enables compiler-enforced actor contracts"
    impact: "All actors will communicate via this enum, no dynamic dispatch"
  - decision: "Add ClaudeConfig to config.toml alongside existing MIDI config"
    rationale: "Keeps all application configuration in one place"
    impact: "Claude API key configurable without environment variables"
metrics:
  duration_seconds: 165
  tasks_completed: 2
  files_created: 6
  files_modified: 2
  lines_added: 362
  lines_removed: 440
  commits: 2
completed_date: 2026-02-11
---

# Phase 01 Plan 01: Foundation Architecture Summary

**One-liner:** Restructured monolithic MCP tool server into modular actor-ready architecture with preserved MIDI functionality and SystemEvent message types.

## Objective

Restructure the monolithic MidiChat codebase into a modular actor-ready architecture. Remove all MCP server infrastructure (rmcp, schemars, ServerHandler, tool macros), preserve the existing MIDI I/O layer and MusicalEvent types in dedicated modules, add new dependencies for the actor system, and define the SystemEvent message types that actors will use for communication.

## What Was Built

### Task 1: Module Restructuring and Dependency Update

**Created modular architecture with clean separation of concerns:**

1. **src/types.rs** - Core data types
   - `MusicalEvent` enum (Notes, Rest) - preserved from original
   - `ActiveNotes` struct for tracking ongoing notes
   - Removed JsonSchema derive, now just Debug/Clone/Serialize/Deserialize

2. **src/config.rs** - Configuration management
   - `Config` struct with MIDI and optional Claude sections
   - `MidiConfig` for input/output port names
   - `ClaudeConfig` for Claude API key
   - `load_config()` function reads config.toml

3. **src/midi.rs** - All MIDI I/O functionality preserved
   - `MidiCollector` struct and `SharedCollector` type alias
   - `collect_midi_callback()` for MIDI input capture
   - `setup_midi_collector()` initializes MIDI input connection
   - `fetch_musical_events()` converts raw MIDI to MusicalEvent stream
   - `collapse_between_rests()` aggregates notes into chords
   - `play_musical_events()` outputs MusicalEvent stream to MIDI device
   - `get_midi_output_port()` and `get_midi_input_port()` for port resolution
   - All 8+ functions preserved exactly as they were

4. **src/actors/mod.rs** - Actor module structure
   - Declares `terminal_ui` module (implemented in Plan 02)
   - Foundation for future actor modules

5. **src/actors/terminal_ui.rs** - Placeholder
   - Comment indicating implementation in Plan 02

6. **src/main.rs** - Minimal bootstrap
   - Loads config from config.toml
   - Prints startup diagnostics (MIDI ports, Claude API key status)
   - No MCP server startup - that's been removed
   - Actor spawning will be added in Plan 02

7. **Cargo.toml** - Updated dependencies
   - Added: tokio-util, ratatui, crossterm, claudius, futures
   - Removed: rmcp, schemars, thread, fs
   - Kept: tokio, serde, serde_json, anyhow, midir, toml

**Removed all MCP infrastructure:**
- Deleted `rmcp` imports and ServerHandler trait impl
- Deleted `tool_router`, `tool_handler`, and `tool` attribute macros
- Deleted `MidiChat` struct with its tool_router field
- Deleted tool parameter structs (HelloWorldParams, EchoParams, PlayEventsParams, FetchEventsParams)
- Deleted tool methods (hello_world, echo, play_events, fetch_collapsed_events)

### Task 2: SystemEvent Message Types

**Created src/events.rs with comprehensive message vocabulary:**

```rust
pub enum SystemEvent {
    // MIDI Monitor Actor (Phase 2)
    UserFinishedPlaying { events: Vec<MusicalEvent> },
    UserPlaying,

    // Claude Client Actor (Phase 3)
    ClaudeStreamDelta { delta: String },
    ClaudeResponseComplete,
    ClaudeError { error: String },

    // System Events
    Shutdown,
    Info { message: String },
    Error { source: String, message: String },
}
```

**Design decisions:**
- UserFinishedPlaying carries Vec<MusicalEvent> for Claude actor to format
- UserPlaying is lightweight status signal for UI
- ClaudeStreamDelta enables real-time streaming display
- Info/Error provide general-purpose actor logging
- All variants use concrete types (no Any or dynamic dispatch)
- Kept lean - only Phase 1-3 requirements, no speculative variants

## Verification

**Manual code review verification (cargo not available in execution environment):**

1. ✅ MCP remnants removed: `grep -r "rmcp|schemars|ServerHandler|tool_router" src/` returns empty
2. ✅ MusicalEvent preserved: `grep "MusicalEvent" src/types.rs` confirms type exists
3. ✅ collapse_between_rests preserved: `grep "collapse_between_rests" src/midi.rs` confirms function exists
4. ✅ SystemEvent defined: `grep "SystemEvent" src/events.rs` confirms enum with expected variants
5. ✅ ClaudeConfig added: `grep "ClaudeConfig" src/config.rs` confirms config structure
6. ✅ Actor module structure: `ls src/actors/mod.rs` confirms directory and mod file exist

**Note:** Project compilation cannot be verified in this environment due to missing Rust toolchain. The code structure is correct based on manual inspection and grep verification. Compilation will be verified in the next execution phase or by user.

## Deviations from Plan

None - plan executed exactly as written. All tasks completed without requiring deviation rules.

## Commits

- `9723f39`: feat(01-01): restructure monolithic codebase into modular architecture
- `28ab3eb`: feat(01-01): define SystemEvent message types for inter-actor communication

## Impact

**Enables:**
- Plan 02: Actor spawning and message routing infrastructure
- Plan 03+: Individual actor implementations (MIDI monitor, terminal UI, Claude client)

**Changes:**
- Project no longer functions as MCP tool server
- All tool-based interactions removed
- Foundation ready for actor-based architecture

**Technical debt:**
- Actor spawning logic needed (Plan 02)
- Terminal UI rendering needed (Plan 02)
- MIDI monitor actor needed (Plan 02)
- Claude client actor needed (Phase 3)

## Self-Check: PASSED

**Files created verification:**
```
FOUND: src/types.rs
FOUND: src/config.rs
FOUND: src/midi.rs
FOUND: src/events.rs
FOUND: src/actors/mod.rs
FOUND: src/actors/terminal_ui.rs
```

**Commits exist verification:**
```
FOUND: 9723f39
FOUND: 28ab3eb
```

**Module structure verification:**
```
FOUND: src/types.rs (328 bytes)
FOUND: src/events.rs (1006 bytes)
FOUND: src/config.rs (491 bytes)
FOUND: src/midi.rs (8041 bytes)
FOUND: src/main.rs (759 bytes)
FOUND: src/actors/ (2 files)
```

All claimed artifacts exist and contain expected content.
