# Testing Patterns

**Analysis Date:** 2026-02-11

## Test Framework

**Runner:**
- Not detected - no test framework configured
- Cargo test would use default test harness if tests were present

**Assertion Library:**
- Not applicable (no tests present)

**Run Commands:**
```bash
cargo test                 # Would run tests if present (none found)
cargo build --release      # Release build
cargo run                  # Execute the application
```

## Test File Organization

**Location:**
- Not applicable - no test files present
- Codebase contains zero test files

**Naming:**
- No test files detected with `_test.rs` or `.rs` suffix patterns

**Structure:**
- No test modules or `#[cfg(test)]` blocks found in `/data/git/midichat/src/main.rs`

## Test Structure

**Suite Organization:**
- Not present in codebase

**Patterns:**
- No unit test setup/teardown observed
- No test fixtures defined
- No test assertion patterns implemented

## Mocking

**Framework:**
- Not applicable - no mocking framework dependencies in `Cargo.toml`

**Patterns:**
- Not implemented

**What to Mock:**
- MIDI I/O devices would require mocking for unit testing (`midir` crate operations)
- Configuration file loading (`fs::read_to_string()`) would benefit from mocking
- Arc<Mutex<MidiCollector>> shared state would require test doubles
- tokio async runtime would need test integration

**What NOT to Mock:**
- Core algorithm logic (event collapsing, note grouping) should run directly
- MIDI message format parsing should be tested with actual protocol bytes
- Time duration calculations should use actual Duration values

## Fixtures and Factories

**Test Data:**
- Not present in codebase

**Location:**
- No fixture files or factory functions detected

**Recommended patterns for future tests:**
- MusicalEvent builders for different chord/rest combinations
- Sample MIDI message byte sequences (Note ON: `0x90`, Note OFF: `0x80`)
- Mock configuration files for testing port resolution

## Coverage

**Requirements:**
- No coverage requirements enforced
- No `tarpaulin`, `llvm-cov`, or other coverage tools configured

**View Coverage:**
```bash
# Would require installing coverage tool
cargo tarpaulin              # Once installed
```

## Test Types

**Unit Tests:**
- Not currently implemented
- Candidates for unit testing:
  - `resolve_midi_port()` - MIDI port selection logic at `/data/git/midichat/src/main.rs:195-224`
  - `collapse_between_rests()` - Event collapsing algorithm at `/data/git/midichat/src/main.rs:348-417`
  - `fetch_musical_events()` - MIDI message parsing and state management at `/data/git/midichat/src/main.rs:257-346`

**Integration Tests:**
- Not currently implemented
- Would require:
  - Real or mocked MIDI device connections
  - tokio async runtime for tool handler execution
  - Test configuration with MIDI port names
  - Candidates:
    - `MidiChat` tool router initialization
    - `play_events()` tool function end-to-end
    - `fetch_collapsed_events()` with simulated MIDI input

**E2E Tests:**
- Not used or detected
- Would require physical MIDI hardware or sophisticated mocking

## Common Patterns

**Async Testing:**
- Framework uses `tokio` with `#[tokio::main]` at line 424
- Tool handlers are async: `async fn play_events(&self, ...)` (line 97)
- Tool handler tests would require async test runtime: `#[tokio::test]`

**Example pattern for future async tests:**
```rust
#[tokio::test]
async fn test_play_events() {
    let midichat = MidiChat::new(/* mocked connection */, /* mock collector */);
    let params = Parameters(PlayEventsParams {
        events: vec![MusicalEvent::Notes {
            notes: vec![60],
            duration_ms: 1000,
        }],
    });
    let result = midichat.play_events(params).await;
    assert_eq!(result, "Played musical events");
}
```

**Error Testing:**
- No error test patterns present
- Error path testing needed for:
  - Missing MIDI ports (currently `panic!()` - should be testable)
  - Empty message buffers (TODO at line 267 indicates incomplete handling)
  - Invalid MIDI message formats (current code skips with `continue` at line 278)

**Example error testing pattern:**
```rust
#[test]
fn test_resolve_midi_port_missing_port() {
    let ports = vec![];
    let name_fn = |_p: &i32| "Unknown".to_string();
    // Currently panics - should return Result<usize, String>
    // to allow testing without crashing
}
```

## Critical Testing Gaps

**Algorithm Testing:**
- `collapse_between_rests()` is complex state machine requiring comprehensive test coverage
  - Currently no tests for correct note deduplication
  - No tests for duration averaging logic
  - No tests for edge cases (single note, single rest, empty input)

**MIDI Protocol:**
- MIDI status byte interpretation at lines 288-334 needs validation
  - Note ON (0x90, velocity > 0) handling
  - Note OFF (0x80 or 0x90 with velocity 0) handling
  - Channel information masking (0xF0)

**Configuration:**
- Port resolution logic (`get_midi_input_port`, `get_midi_output_port`, `resolve_midi_port`) has no test coverage
- Fallback behavior when config.toml is missing relies on `panic!()`

**State Management:**
- `ActiveNotes` tracking in `fetch_musical_events` has no isolation tests
- `MidiCollector` buffer management has no test isolation

---

*Testing analysis: 2026-02-11*
