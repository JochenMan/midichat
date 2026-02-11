# Codebase Structure

**Analysis Date:** 2026-02-11

## Directory Layout

```
midichat/
├── src/                    # All Rust source code
│   └── main.rs            # Single-file application (446 lines)
├── Cargo.toml             # Package manifest and dependencies
├── Cargo.lock             # Dependency lock file
├── README.md              # Project documentation
├── LICENSE                # MIT license
├── config.toml            # Runtime configuration (user-created)
├── .gitignore             # Git exclusions
└── .planning/             # GSD planning documents
    └── codebase/          # Architecture analysis directory
```

## Directory Purposes

**src/:**
- Purpose: Contains all Rust source code for the application
- Contains: Single main.rs file with entire implementation
- Key files: `src/main.rs`

**.planning/codebase/:**
- Purpose: Stores GSD codebase analysis documents (ARCHITECTURE.md, STRUCTURE.md, etc.)
- Contains: Markdown documents describing codebase patterns
- Generated: Yes (by GSD mapping tools)
- Committed: Yes (serves as reference for future development)

## Key File Locations

**Entry Points:**
- `src/main.rs` line 424: `main()` async function - server startup
- `src/main.rs` line 425: `tokio::main` attribute - async runtime initialization

**Configuration:**
- `config.toml` (root): MIDI port configuration (user must create)
- `Cargo.toml`: Package metadata and dependency versions

**Core Logic:**
- `src/main.rs` lines 68-122: `MidiChat` struct - tool router and state holder
- `src/main.rs` lines 86-121: Tool handler methods (hello_world, echo, play_events, fetch_collapsed_events)
- `src/main.rs` lines 257-346: `fetch_musical_events()` - MIDI message parsing
- `src/main.rs` lines 348-417: `collapse_between_rests()` - chord collapsing algorithm
- `src/main.rs` lines 134-170: `play_musical_events()` - MIDI playback
- `src/main.rs` lines 172-224: MIDI port resolution
- `src/main.rs` lines 232-255: MIDI collection and callback setup

**State and Types:**
- `src/main.rs` lines 21-30: `Config` and `MidiConfig` structs
- `src/main.rs` lines 32-36: `MusicalEvent` enum (Notes, Rest)
- `src/main.rs` lines 38-57: Tool parameter structs (HelloWorldParams, EchoParams, PlayEventsParams, FetchEventsParams)
- `src/main.rs` lines 47-49: `ActiveNotes` struct (note tracking)
- `src/main.rs` lines 226-228: `MidiCollector` struct (event buffer)

**Utilities:**
- `src/main.rs` lines 419-422: `load_config()` - TOML file reader
- `src/main.rs` lines 168-170: `rest_for_duration()` - sleep wrapper
- `src/main.rs` lines 195-224: `resolve_midi_port()` - generic port resolver

## Naming Conventions

**Files:**
- Single source file pattern: `main.rs` (entire application)
- Configuration file: `config.toml` (TOML format)

**Functions:**
- snake_case: `play_musical_events`, `fetch_musical_events`, `collapse_between_rests`
- Tool handlers: `hello_world`, `echo`, `play_events`, `fetch_collapsed_events`
- Internal helpers: `get_midi_output_port`, `get_midi_input_port`, `resolve_midi_port`, `collect_midi_callback`, `setup_midi_collector`, `load_config`, `rest_for_duration`, `play_simultaneous_notes_for_duration`

**Variables:**
- snake_case: `midi_out`, `active_notes`, `conn_out`, `musical_events`, `buffer_start_time`
- MIDI byte names: `status`, `note`, `velocity` (direct from MIDI spec)
- State tracking: `last_note_off_time`, `first_note_on_time`
- Collections: `messages`, `current_notes`, `collapsed_events`, `ports`

**Types:**
- PascalCase: `MidiChat`, `MidiConfig`, `Config`, `MusicalEvent`, `ActiveNotes`, `MidiCollector`
- Enum variants: PascalCase (`Notes`, `Rest`)
- Parameter structs: `HelloWorldParams`, `EchoParams`, `PlayEventsParams`, `FetchEventsParams`
- Type aliases: `SharedCollector` (Arc<Mutex<MidiCollector>>)

**Constants/Enums:**
- MIDI protocol constants as inline hex: `0x90` (Note ON), `0x80` (Note OFF), `0xF0` (channel mask)
- Fixed values: `100u8` (velocity), `3` (minimum message length)

## Where to Add New Code

**New Tool:**
1. Define parameter struct in `src/main.rs` (before line 68) with `#[derive(Deserialize, JsonSchema)]`
2. Add async method to `MidiChat` impl block (lines 85-121) with `#[tool(...)]` attribute
3. Method signature: `async fn tool_name(&self, params: Parameters<ParamType>) -> String`
4. Return JSON string or status message

**New Helper Function:**
1. Add at module level in `src/main.rs` (near similar utilities)
2. Use snake_case naming
3. If MIDI-related, place near line 134-170 (playback), 172-224 (ports), or 232-346 (input parsing)
4. If utility, place near line 419-422 (config)

**New State Field:**
1. Add to `MidiChat` struct (lines 59-66)
2. Initialize in `MidiChat::new()` method (lines 70-83)
3. Protect with `Mutex` if accessed from callbacks or multiple async contexts
4. Access via `.lock().unwrap()` pattern

**Configuration Option:**
1. Add field to `MidiConfig` struct (lines 26-30)
2. Use snake_case field name
3. Update `config.toml` template in README.md
4. Load via `config.as_ref()` pattern as shown on line 179

## Special Directories

**target/:**
- Purpose: Cargo build artifacts (generated binaries, intermediate objects)
- Generated: Yes (during `cargo build`)
- Committed: No (in .gitignore)

**.git/:**
- Purpose: Git version control metadata
- Generated: Yes (repository only)
- Committed: N/A

**.planning/:**
- Purpose: GSD development planning and codebase analysis
- Generated: Yes (by GSD tools)
- Committed: Yes

## File Dependencies Flow

```
main() [line 424]
├── MidiOutput::new()
├── MidiInput::new()
├── get_midi_output_port() [line 172]
│   ├── load_config() [line 419]
│   └── resolve_midi_port() [line 195]
├── get_midi_input_port() [line 183]
│   ├── load_config() [line 419]
│   └── resolve_midi_port() [line 195]
├── setup_midi_collector() [line 237]
│   ├── get_midi_input_port() [line 183]
│   └── collect_midi_callback() [line 232]
├── MidiChat::new() [line 70]
│   └── tool_router initialization
└── service.await

Tool Invocations:
├── hello_world() [line 86]
├── echo() [line 91]
├── play_events() [line 97]
│   └── play_musical_events() [line 134]
│       ├── play_simultaneous_notes_for_duration() [line 147]
│       └── rest_for_duration() [line 168]
└── fetch_collapsed_events() [line 111]
    ├── fetch_musical_events() [line 257]
    └── collapse_between_rests() [line 348]
```

## Code Organization Principles

**Monolithic Pattern:** Entire application in `src/main.rs` (446 lines)
- Justification: Single-purpose tool server with limited scope
- All types, functions, and state in one file for simplicity and direct coupling

**Async/Await:**
- Tool handlers use `async fn` for MCP compatibility
- Main async runtime via `#[tokio::main]`
- Background MIDI collection via callback (not async)

**Thread Safety:**
- All shared state wrapped in `Arc<Mutex<T>>`
- MIDI connections held in `Mutex` for serialized access
- Callback thread and main task communicate via `MidiCollector`

**Module-Less Design:**
- No submodules (single file)
- Clear logical sections separated by blank lines and comments
- Related functions grouped: port resolution (172-224), MIDI collection (226-255), playback (134-170), processing (257-417)

---

*Structure analysis: 2026-02-11*
