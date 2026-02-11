# Architecture

**Analysis Date:** 2026-02-11

## Pattern Overview

**Overall:** Tool Server with MIDI Bridging

This is a specialized server application that acts as a Model Context Protocol (MCP) server, exposing MIDI operations as callable tools for LLMs. The architecture combines an event-driven MIDI collection system with a tool-based request/response pattern, enabling bidirectional communication between language models and MIDI hardware.

**Key Characteristics:**
- Tool-driven: Uses RMCP macros to expose async tools callable by LLMs
- Event-based MIDI collection: Background collection of MIDI events via callbacks
- Dual-directional I/O: Receives MIDI input (from keyboard) and sends MIDI output (to synth/device)
- Stateful: Maintains active note tracking, timing information, and event buffering
- Configuration-driven: MIDI port selection via external TOML config

## Layers

**Tool Server Layer (MCP/RMCP):**
- Purpose: Expose tool endpoints that LLMs can invoke via Model Context Protocol
- Location: `src/main.rs` lines 68-122 (`MidiChat` struct with `#[tool_router]` impl)
- Contains: Tool definitions, parameter structs, RMCP service handler
- Depends on: RMCP framework, MIDI connections, event state
- Used by: LLM clients via stdin/stdout transport

**MIDI I/O Layer:**
- Purpose: Direct hardware communication (note sending and receiving)
- Location: `src/main.rs` lines 147-170, 232-255 (event playback and collection)
- Contains: MIDI message encoding/decoding, low-level protocol handling
- Depends on: `midir` library for device communication
- Used by: Tool handlers and event collection

**Event Processing Layer:**
- Purpose: Transform raw MIDI messages into musical events and collapse chords
- Location: `src/main.rs` lines 257-417 (fetch_musical_events, collapse_between_rests)
- Contains: MIDI parsing (status/channel bytes), timing calculations, event collapsing
- Depends on: Event state (ActiveNotes, timestamps)
- Used by: `fetch_collapsed_events` tool

**Configuration Layer:**
- Purpose: Load and resolve MIDI port names from config
- Location: `src/main.rs` lines 172-224, 419-422 (port resolution and config loading)
- Contains: TOML parsing, port name matching
- Depends on: File system, config.toml
- Used by: Application initialization

**Startup/Runtime Layer:**
- Purpose: Initialize connections and start the server
- Location: `src/main.rs` lines 424-445 (`main` function)
- Contains: MIDI port connections, service setup, transport initialization
- Depends on: All other layers
- Used by: Program entry point

## Data Flow

**Playback Flow (LLM → MIDI Device):**

1. LLM calls `play_events` tool with MusicalEvent sequence (notes + durations or rests)
2. `play_events` dispatches to `play_musical_events` (line 104)
3. For each event:
   - If Notes: `play_simultaneous_notes_for_duration` sends MIDI Note ON (0x90), sleeps, sends MIDI Note OFF (0x80)
   - If Rest: `rest_for_duration` sleeps for specified milliseconds
4. Function returns completion status to LLM

**Input Capture Flow (MIDI Device → LLM):**

1. Background thread in `setup_midi_collector` (line 238) continuously collects MIDI messages via callback
2. `collect_midi_callback` (line 232) receives each message and stores (timestamp, bytes) in `MidiCollector.messages`
3. When LLM calls `fetch_collapsed_events`:
   - Lock and extract all accumulated messages from collector (line 265)
   - Parse MIDI bytes to identify Note ON (0x90) and Note OFF (0x80/0x90 with velocity 0) (line 288-335)
   - Track active notes and calculate durations (line 305-329)
   - Return collected MusicalEvents to caller
4. `collapse_between_rests` groups all notes played between rest periods into single chord events (line 348-417)
5. JSON-serialize collapsed events and return to LLM

**State Management:**

- `ActiveNotes` (line 47-49): HashMap of currently pressed notes (note number → press timestamp)
- `last_note_off_time` (line 65): Tracks when all notes were released (to detect rests)
- `MidiCollector.messages` (line 227): Buffer of incoming MIDI messages
- Mutex-protected access ensures thread-safe state across callback thread and main service thread

## Key Abstractions

**MusicalEvent:**
- Purpose: Represents a discrete musical action (chord or rest)
- Location: `src/main.rs` lines 32-36
- Pattern: Enum with two variants (Notes with duration, Rest with duration)
- Allows LLM to reason about musical structure rather than raw MIDI bytes

**MidiChat:**
- Purpose: Central service handler aggregating tool definitions and shared state
- Location: `src/main.rs` lines 59-82
- Pattern: Struct holding tool router, MIDI connections, and event tracking state
- Lifetime: Single instance created at startup, lives for entire server session

**MidiCollector:**
- Purpose: Thread-safe buffer for background MIDI event capture
- Location: `src/main.rs` lines 226-228
- Pattern: Simple Vec wrapper for (timestamp, message) tuples, wrapped in Arc<Mutex>
- Allows callback thread to append events while main thread reads them

**Tool Parameters:**
- Purpose: Typed, JSON-serializable parameter containers for each tool
- Location: `src/main.rs` lines 38-57
- Pattern: Separate struct for each tool implementing JsonSchema and Deserialize
- Enables RMCP framework to validate and serialize/deserialize JSON inputs

## Entry Points

**main() - Server Startup:**
- Location: `src/main.rs` lines 424-445
- Triggers: Program execution with `cargo run` or direct binary invocation
- Responsibilities:
  1. Create MIDI output connection to configured device
  2. Verify output port exists (panic if none available)
  3. Create MIDI input connection and event collector
  4. Instantiate MidiChat service with connections and collector
  5. Start async MCP server listening on stdin/stdout
  6. Wait for service to complete (blocks indefinitely)

**Tool Handlers (async fn):**
- Location: Lines 86-121 (hello_world, echo, play_events, fetch_collapsed_events)
- Triggers: LLM invokes tool via MCP protocol
- Responsibilities:
  - `hello_world`: Return greeting (diagnostic)
  - `echo`: Echo message back (diagnostic)
  - `play_events`: Send MIDI data and sleep
  - `fetch_collapsed_events`: Extract and process buffered MIDI input

## Error Handling

**Strategy:** Panic on Configuration Failure, Graceful Return on Runtime Errors

**Patterns:**
- Configuration errors (missing MIDI ports, bad config) → `panic!` (lines 202, 219-223)
- MIDI connection failures → `.unwrap()` with implicit panic (lines 426, 434)
- Message parsing errors → Skip with `continue` (line 278)
- Missing note off → `Option::None` handling (lines 315-320)
- MIDI send failures → `.unwrap()` (lines 154, 161)
- Tool parameter deserialization → Handled by RMCP framework

**Recovery Approach:** Only at tool level - invalid events logged/skipped, server remains running

## Cross-Cutting Concerns

**Logging:**
- Mechanism: `eprintln!` macros to stderr
- Used for: Port resolution output, device connection status, diagnostic messages
- Examples: Lines 165 (playback debug), 210 (port selection), 214-217 (port listing)

**Validation:**
- Parameter validation: RMCP framework validates JSON schema before tool execution
- MIDI port validation: `resolve_midi_port` confirms port name exists in available ports (lines 195-224)
- Message validation: Check message length >= 3 before parsing (line 276)

**State Synchronization:**
- Mechanism: Rust Mutex for all shared state across threads
- Protected state: `midi_out`, `active_notes`, `last_note_off_time`, `collector`
- Timing: Message timestamps recorded at moment of MIDI reception (line 234)
- Lifetime: State persists across multiple tool invocations (stateful service)

---

*Architecture analysis: 2026-02-11*
