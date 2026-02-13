# Stack Additions for AI MIDI Playback and Chord Recognition

**Project:** MidiChat v2 — Tool Use and Chord Recognition
**Domain:** Claude tool use for MIDI playback + chord name detection
**Researched:** 2026-02-13
**Confidence:** HIGH

## New Dependencies Required

### Tool Use Support

| Technology | Version | Purpose | Why Recommended |
|------------|---------|---------|-----------------|
| schemars | 1.2.1 | JSON Schema generation from Rust types | Official tool for generating JSON schemas that match serde serialization; claudius expects `serde_json::Value` schemas for tool definitions. Use `#[derive(JsonSchema)]` to auto-generate schemas from tool input structs. |

**Notes on claudius v0.16.0:**
- **NO upgrade needed** — Your existing `claudius = "0.16"` supports tool use
- Current version in repository is 0.18.0, but 0.16.0 has all tool use APIs
- Built-in support via `ToolUnionParam::CustomTool(ToolParam)` and streaming events
- Tool use content blocks delivered in `MessageStreamEvent::ContentBlockStart/Delta/Stop`

### MIDI Chord Recognition

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| music-note | 0.1.12 | MIDI note to chord name conversion | **RECOMMENDED** — Direct API for chord identification from MIDI note arrays with `Chord::from_midi()`. Returns chord names via `to_string()` (e.g., "C/E" for C major in 1st inversion). |
| kord | 0.7.1 | Music theory with chord guessing | Alternative if you need chord discovery from arbitrary note sets. Has "guess" functionality for identifying multiple possible chord interpretations ranked by simplicity. Lower download count (59/month), last updated Dec 2023. |

**Recommendation:** Use `music-note`. It's purpose-built for your use case (MIDI → chord name), has simpler API, and active recent updates (0.1.12 latest).

### NO Changes Needed

| Component | Current | Status |
|-----------|---------|--------|
| claudius | 0.16.0 | ✅ Tool use fully supported — streaming, custom tools, tool result blocks all available |
| serde_json | 1.0 | ✅ Already present — sufficient for tool schema definitions |
| tokio | 1.46 | ✅ Already present — async runtime for claudius tool callbacks |

## Installation

```toml
# Add to Cargo.toml [dependencies]
schemars = { version = "1.2", features = ["preserve_order"] }
music-note = "0.1.12"
```

**Why preserve_order feature for schemars:**
Ensures JSON schema properties maintain declaration order, making tool definitions more readable in logs and debugging. Optional but recommended for developer experience.

## Tool Use Integration Pattern

### 1. Define Tool Input Schema

```rust
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, JsonSchema)]
struct PlayChordInput {
    /// MIDI note numbers to play (e.g., [60, 64, 67] for C major)
    notes: Vec<u8>,
    /// Duration in milliseconds
    duration_ms: u64,
}
```

### 2. Generate JSON Schema for Claude

```rust
use schemars::schema_for;
use claudius::{ToolParam, ToolUnionParam};

let schema = schema_for!(PlayChordInput);
let schema_value = serde_json::to_value(&schema).unwrap();

let tool = ToolUnionParam::CustomTool(
    ToolParam::new("play_chord".to_string(), schema_value)
        .with_description("Play a chord on the MIDI keyboard".to_string())
);
```

### 3. Handle Tool Use in Streaming

```rust
use claudius::{MessageStreamEvent, ContentBlock, ContentBlockDelta, ToolUseBlock};

match event {
    MessageStreamEvent::ContentBlockStart(start) => {
        if let ContentBlock::ToolUse(tool_use) = start.content_block {
            // Extract tool_use.id, tool_use.name, tool_use.input
            println!("Tool requested: {}", tool_use.name);
        }
    }
    MessageStreamEvent::ContentBlockDelta(delta) => {
        if let ContentBlockDelta::InputJsonDelta(json_delta) = delta.delta {
            // Streaming JSON input arrives in chunks
            // Use AccumulatingStream to collect full message
        }
    }
    // ... handle ContentBlockStop
}
```

### 4. Execute Tool and Return Result

```rust
use claudius::{ToolResultBlock, MessageParam, ContentBlock};

// After receiving complete ToolUseBlock
let result = execute_midi_playback(&tool_use);

let tool_result = ToolResultBlock::new(tool_use.id.clone())
    .with_string_content(result.status);

// Add to conversation
messages.push(MessageParam::new_with_blocks(
    vec![ContentBlock::ToolResult(tool_result)],
    MessageRole::User,
));
```

## Chord Recognition Integration Pattern

```rust
use music_note::{Chord, midi};

// Convert MIDI notes to chord name
fn identify_chord(midi_notes: Vec<u8>) -> Option<String> {
    if midi_notes.is_empty() {
        return None;
    }

    // music-note expects root note + array of notes
    let root = midi_notes[0];
    let chord = Chord::from_midi(
        midi!(root),
        midi_notes.iter().map(|&n| midi!(n)).collect::<Vec<_>>()
    );

    Some(chord.to_string()) // Returns e.g., "C", "Dm", "G7", "C/E"
}

// Usage in conversation context
let detected_notes = vec![60, 64, 67]; // C, E, G
if let Some(chord_name) = identify_chord(detected_notes) {
    let event_description = format!("You played {} chord", chord_name);
    // Send to Claude in musical event
}
```

## Alternatives Considered

| Recommended | Alternative | When to Use Alternative |
|-------------|-------------|-------------------------|
| schemars | Manual JSON schema construction | Never — error-prone, doesn't match serde's serialization |
| music-note | rust-music-theory 0.3 | If you need MIDI file generation or scale theory. Does NOT support chord identification (roadmap item, not implemented). |
| music-note | kord 0.7.1 | If you need multiple chord interpretation candidates. API is more complex: requires parsing note names, not direct MIDI support. |

## What NOT to Use

| Avoid | Why | Use Instead |
|-------|-----|-------------|
| typify or schemafy | These generate Rust types FROM schemas; you need the reverse (schemas from types) | schemars |
| rust-music-theory | Chord identification not implemented (listed as roadmap TODO in repository) | music-note or kord |
| Manual serde_json::json! schemas | Type-unsafe, doesn't track struct changes, verbose | schemars with #[derive(JsonSchema)] |

## Integration Points with Existing Architecture

### Tool Use Actor Flow

```
User message → Claude Streaming API → ToolUse event
    ↓
Terminal UI displays "Claude wants to play [notes]"
    ↓
Orchestrator routes to MIDI Actor
    ↓
MIDI Actor executes, sends confirmation
    ↓
Orchestrator sends ToolResult back to Claude
    ↓
Claude responds with acknowledgment
```

**Key:** Tool execution is synchronous per turn. Wait for tool completion before sending result block.

### Chord Recognition Flow

```
MIDI Input → Pause detector → Accumulated notes
    ↓
music-note identifies chord name
    ↓
Format event: "You played Dm7"
    ↓
Send to Claude (existing message flow)
```

**Key:** Chord recognition is local, no API call. Run before sending event to Claude.

## Version Compatibility

| Package | Compatible With | Notes |
|---------|-----------------|-------|
| schemars 1.2.1 | serde 1.0 | Requires matching serde version; both already in your deps |
| music-note 0.1.12 | Any Rust 2021+ | No tokio dependency, pure sync library |
| claudius 0.16.0 | tokio 1.36+ | Your tokio 1.46 is compatible; no upgrade needed |

## Sources

### Claudius Tool Use
- [claudius GitHub repository](https://github.com/rescrv/claudius) — Example: `streaming-tool-use.rs` demonstrating full tool use loop with custom tools (HIGH confidence)
- [claudius docs.rs 0.18.0](https://docs.rs/claudius/latest/claudius/) — API documentation for Tool, ToolParam, ToolUseBlock, MessageStreamEvent types (HIGH confidence)
- [claudius crates.io](https://crates.io/crates/claudius) — Current version 0.18.0; your 0.16.0 has tool support (MEDIUM confidence on version features)

### MIDI Chord Recognition
- [music-note docs.rs](https://docs.rs/music-note/latest/music_note/) — API documentation showing `Chord::from_midi()` and `to_string()` methods (HIGH confidence)
- [rust-music-theory GitHub](https://github.com/ozankasikci/rust-music-theory) — Roadmap shows chord identification NOT implemented (HIGH confidence on limitation)
- [kord lib.rs](https://lib.rs/crates/kord) — Version 0.7.1, last updated Dec 2023, "guess" command for chord identification (MEDIUM confidence)
- [Music theory libraries on lib.rs](https://lib.rs/audio) — Comparison of available Rust music theory crates (MEDIUM confidence)

### JSON Schema Generation
- [schemars docs.rs](https://docs.rs/schemars/latest/schemars/) — Current version 1.2.1, derive macro documentation (HIGH confidence)
- [schemars GitHub](https://github.com/GREsau/schemars) — Official repository with examples (HIGH confidence)
- [Schemars overview](https://graham.cool/schemars/) — Documentation on serde compatibility and derive attributes (HIGH confidence)

---
*Stack research for: AI MIDI playback and chord recognition additions to MidiChat*
*Researched: 2026-02-13*
*Focused on NEW capabilities only; existing validated stack excluded per milestone context*
