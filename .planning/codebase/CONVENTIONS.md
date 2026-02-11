# Coding Conventions

**Analysis Date:** 2026-02-11

## Naming Patterns

**Files:**
- Single file codebase: `main.rs`
- Use snake_case for module and file names (Rust convention)

**Functions:**
- Use snake_case for function names: `play_musical_events`, `fetch_musical_events`, `resolve_midi_port`, `setup_midi_collector`
- Descriptive names that indicate action: verb-first pattern like `play_`, `fetch_`, `get_`, `load_`, `collapse_`

**Variables:**
- Use snake_case for all variable names: `midi_out`, `conn_out`, `buffer_start_time`, `current_notes`
- Descriptive names: `active_notes`, `musical_events`, `collapsed_events`
- Loop variables are minimal: `p`, `t`, `v` for temporary iterators, but context-clear names for main state

**Types:**
- Use PascalCase for struct names: `Config`, `MidiConfig`, `MidiChat`, `MusicalEvent`, `ActiveNotes`, `MidiCollector`
- Use PascalCase for enum names: `MusicalEvent`
- Derive macro conventions: `#[derive(Debug, Deserialize)]`, `#[derive(Serialize, Deserialize, JsonSchema)]`

**Constants/Fields:**
- Numeric literals with type hints: `velocity = 100u8`, `duration_ms: u64`
- MIDI status codes documented inline with binary/hex notation: `0xF0`, `0x90`, `0x80`

## Code Style

**Formatting:**
- Standard Rust formatting (default rustfmt style)
- 4-space indentation (Rust default)
- No custom formatter configuration detected - uses defaults
- Line length appears unrestricted (some lines exceed 100 characters)

**Linting:**
- No explicit clippy configuration detected
- Follows standard Rust idioms and warnings

## Import Organization

**Order:**
1. External crate imports: `anyhow`, `rmcp`, `serde` families
2. Standard library imports: `std::time::`, `std::thread`, `std::fs`, `std::sync::`
3. No internal modules (single-file codebase)

**Path Pattern:**
- Imports listed at top of file (lines 1-18)
- External crates imported first, then std:: imports
- Used for error handling: `use anyhow::Result;` provides standard error type
- JSON schema support: `use rmcp::schemars::JsonSchema;`

## Error Handling

**Patterns:**
- Uses `anyhow::Result<T>` for main function return type: `async fn main() -> Result<()>`
- `.unwrap()` used liberally for non-critical operations: `load_config().ok()`, `MidiOutput::new().unwrap()`
- `.ok()?` pattern for optional config: `fs::read_to_string("config.toml").ok()?` in `load_config()`
- `panic!()` for critical initialization failures: `panic!("No MIDI {} port configured")`, `panic!("Configured MIDI {} port not found")`
- String return types for tool functions instead of Result types: `async fn hello_world(...) -> String`

**Error Context:**
- Error messages passed to `panic!()` are descriptive: identifies port type and configuration
- No custom error types defined; relies on panic for fatal errors and string returns for tool results

## Logging

**Framework:** `eprintln!` macros

**Patterns:**
- Startup logging: Port selection messages at initialization time
- Operation logging: Musical event playback tracked with `eprintln!("Played {:?} for {} millisecond(s).", notes, duration_ms);`
- Debug output for port configuration: Lists all available MIDI ports with indices
- All logging sent to stderr, preserving stdout for protocol communication

## Comments

**When to Comment:**
- Used for complex algorithm explanation: Lines 284-287 explain MIDI status code bit masking
- Algorithm steps documented: "Breaking the Silence" (line 294), "For checking full and preceding Rests" (line 307)
- State transitions documented: Comments clarify note ON/OFF semantics and active note tracking
- Logic bugs/TODOs noted inline: "TODO: handle empty buffers" (line 267), "TODO: Decide on behavior here" (line 319)

**JSDoc/Rust Doc:**
- No rustdoc comments detected (`///`)
- Used `#[tool(description = "...")]` macro attributes instead for tool documentation
- Tool attributes provide user-facing descriptions: `"Returns a friendly greeting."`, `"Plays musical notes via a real MIDI output device."`

## Function Design

**Size:**
- Small functions for single responsibilities: `play_simultaneous_notes_for_duration` (18 lines), `rest_for_duration` (2 lines)
- Larger functions for complex algorithm: `fetch_musical_events` (89 lines), `collapse_between_rests` (70 lines)
- Tool handler methods kept focused: `hello_world`, `echo`, `play_events` each 1-7 lines of actual code

**Parameters:**
- Use references for non-owning access: `&mut MidiOutputConnection`, `&[MusicalEvent]`, `&mut ActiveNotes`
- Generic functions with closure parameters: `resolve_midi_port` uses `impl Fn(&T) -> String` for port naming
- Struct references for complex state: Pass `&SharedCollector` instead of cloning

**Return Values:**
- Simple types preferred: `String` for tool outputs, `Vec<MusicalEvent>` for collections
- Options for fallible config loading: `load_config() -> Option<Config>`
- Unwrap patterns accepted for initialization-time failures

## Module Design

**Exports:**
- All functions defined at module level (no nested modules)
- Tool handler functions marked with `#[tool]` macro for registration
- Private by default (no `pub` keyword) except where needed for macro annotations

**Barrel Files:**
- Not applicable (single-file codebase)

**Struct Visibility:**
- Most structs private: `Config`, `MidiConfig`, `MidiCollector`, `ActiveNotes`
- Public tool parameter structs: `HelloWorldParams`, `EchoParams`, `PlayEventsParams`, `FetchEventsParams` (required by macro system)
- Main handler struct public: `pub struct MidiChat`

---

*Convention analysis: 2026-02-11*
