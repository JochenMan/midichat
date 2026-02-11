# External Integrations

**Analysis Date:** 2026-02-11

## APIs & External Services

**LLM Integration:**
- Model Context Protocol (MCP) - Enables LLM interaction via tool server
  - SDK/Client: rmcp (Rust MCP implementation)
  - Protocol: Stdio-based communication
  - Tool exposure: `play_events`, `fetch_collapsed_events`, `hello_world`, `echo`

**Gemini CLI Integration:**
- Integration point: `~/.gemini/settings.json`
- Configuration format:
  ```json
  {
    "mcpServers": {
      "midichat": {
        "command": "<full_path_to_midichat_binary>"
      }
    }
  }
  ```
- No authentication required beyond binary path configuration

## Data Storage

**Databases:**
- Not used - no persistent database integration

**File Storage:**
- Local filesystem only via standard `fs` crate
- Configuration file: `config.toml` (user-provided)
- No cloud storage integration

**In-Memory State:**
- `MidiCollector`: Arc<Mutex<>> structure stores MIDI messages with timestamps
  - Location: `src/main.rs` lines 226-235
  - Manages streaming MIDI input events
- `ActiveNotes`: HashMap tracking currently-playing notes
  - Location: `src/main.rs` lines 46-49
  - Thread-safe via Mutex wrapper

**Caching:**
- None - all state is real-time

## Authentication & Identity

**Auth Provider:**
- None - local application with no authentication

**Implementation:**
- Gemini CLI authentication handled by Gemini CLI itself
- midichat has no credential management or auth logic
- Direct hardware access via MIDI port names

## Hardware & Device Integration

**MIDI Input:**
- Implementation: midir crate (version 0.10.3)
- Connection: `src/main.rs` lines 237-255 (setup_midi_collector)
- Port resolution: `src/main.rs` lines 183-193 (get_midi_input_port)
- Callback-based collection: `src/main.rs` lines 232-235
- Input handler: User plays notes on MIDI keyboard, events collected asynchronously
- Configuration requirement: Port name must match exactly in `config.toml`

**MIDI Output:**
- Implementation: midir crate (version 0.10.3)
- Connection: `src/main.rs` lines 426-436 (main function)
- Port resolution: `src/main.rs` lines 172-181 (get_midi_output_port)
- Message format: Standard MIDI protocol (Note ON: 0x90, Note OFF: 0x80)
- Velocity: Fixed at 100 for all notes (line 150)

**Port Discovery:**
- Automatic enumeration of available MIDI ports at startup
- Errors if configured port name not found - lists available ports (lines 214-217)
- Exact name matching with whitespace trimming (line 208)

## Monitoring & Observability

**Error Tracking:**
- None - no external error tracking service

**Logs:**
- stderr output only via `eprintln!` macro
- Debug messages: Port resolution, note playback confirmation
- No log aggregation or external logging service

**Stdout:**
- Reserved for MCP protocol communication with LLM
- Must not be polluted with debug output (logs go to stderr)

## CI/CD & Deployment

**Hosting:**
- Standalone CLI binary - self-contained deployment
- Distributed as compiled binary executable
- No server hosting required

**CI Pipeline:**
- Not detected - no CI configuration files present

**Build Process:**
- Standard Cargo build: `cargo build --release`
- Creates single binary executable

## Environment Configuration

**Required env vars:**
- None - all configuration via `config.toml` file

**Critical config vars in config.toml:**
- `midi.output_port` - MIDI device name for output (e.g., "IAC Driver Bus 1")
- `midi.input_port` - MIDI device name for input (e.g., "MIDI Keyboard")

**Secrets location:**
- No secrets used
- MIDI port names in `config.toml` are not sensitive credentials

## Tool Interface (MCP Protocol)

**Server Implementation:**
- Location: `src/main.rs` lines 59-132 (MidiChat struct)
- Startup: `src/main.rs` lines 424-445 (main function)
- Transport: stdin/stdout via tokio::io
- Handler trait: `ServerHandler` from rmcp

**Exposed Tools:**

1. **play_events:**
   - Location: `src/main.rs` lines 95-107
   - Parameters: `PlayEventsParams` (events: Vec<MusicalEvent>)
   - Function: Plays sequence of notes/rests on MIDI output device
   - Return: Confirmation string "Played musical events"
   - MIDI implementation: `src/main.rs` lines 134-145

2. **fetch_collapsed_events:**
   - Location: `src/main.rs` lines 109-121
   - Parameters: `FetchEventsParams` (empty)
   - Function: Reads user input from MIDI keyboard, returns collapsed chords
   - Return: JSON string of collapsed MusicalEvent array
   - Processing pipeline:
     - Collect raw MIDI messages: `fetch_musical_events()` lines 257-346
     - Collapse notes between rests: `collapse_between_rests()` lines 348-417
     - Serialize to JSON via serde_json

3. **hello_world:**
   - Location: `src/main.rs` lines 85-88
   - Parameters: `HelloWorldParams` (empty)
   - Function: Greeting tool
   - Return: "Bigauuuuuu!"

4. **echo:**
   - Location: `src/main.rs` lines 90-93
   - Parameters: `EchoParams` (message: String)
   - Function: Echo back message
   - Return: Formatted message

## Webhooks & Callbacks

**Incoming:**
- MIDI input callback: `collect_midi_callback` (line 232)
  - Triggered by midir when MIDI messages arrive
  - Appends timestamp and message to collector buffer

**Outgoing:**
- None - no outbound webhooks

## Data Structures

**Musical Events (JSON Schema via schemars):**
- Location: `src/main.rs` lines 32-36
- Two variants:
  - `Notes { notes: Vec<u8>, duration_ms: u64 }` - MIDI note numbers and duration
  - `Rest { duration_ms: u64 }` - Silence duration

**Message Format:**
- MIDI status codes: 0x90 (Note ON), 0x80 (Note OFF)
- Channel information stripped via bitmask 0xF0
- Velocity encoded in message byte 2

---

*Integration audit: 2026-02-11*
