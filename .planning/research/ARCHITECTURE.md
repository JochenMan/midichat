# Architecture Research

**Domain:** AI MIDI Playback & Chord Recognition Integration
**Researched:** 2026-02-13
**Confidence:** HIGH

## Integration Architecture for New Features

This document focuses on how NEW features (Claude tool use for MIDI playback and chord recognition) integrate with EXISTING v1 architecture.

**Existing Foundation (v1):**
- Actor model: MIDI Monitor → [primary channel] → Conversation Manager → [ui channel] → Terminal UI
- Conversation Manager owns Claude streaming client (claudius 0.16.0)
- MIDI output exists in midi.rs but not wired to actor system
- SystemEvent enum for inter-actor messaging

**New Features (v2):**
1. Claude tool use for MIDI playback
2. Chord recognition in two locations

## System Overview

```
┌─────────────────────────────────────────────────────────────────┐
│                      Terminal UI (Display)                       │
│  ┌─────────────────────────────────────────────────────────┐    │
│  │  User notes → Chord names → Claude response            │    │
│  │  "You played: Dm7"   "Try a G7 next"                    │    │
│  └─────────────────────────────────────────────────────────┘    │
├─────────────────────────────────────────────────────────────────┤
│                  Actor Layer (Async Tasks)                       │
│  ┌──────────┐  ┌─────────────┐  ┌────────────┐  ┌──────────┐   │
│  │   MIDI   │  │Conversation │  │   MIDI     │  │ Terminal │   │
│  │ Monitor  │  │  Manager    │  │  Playback  │  │    UI    │   │
│  │          │  │  (OWNS tool │  │  (NEW)     │  │          │   │
│  │          │  │   use loop) │  │            │  │          │   │
│  └────┬─────┘  └──────┬──────┘  └─────┬──────┘  └────┬─────┘   │
│       │               │               │              │          │
│  [primary_tx]    [ui_tx]        (direct call)   [ui_rx]        │
│       │               │               ↑              │          │
│       │               └───────────────┘              │          │
├───────┴───────────────────────────────────────────────┴──────────┤
│              Message Passing (mpsc) + Chord Recognition          │
│  ┌──────────────────────────────────────────────────────────┐   │
│  │  SystemEvent::UserFinishedPlaying { events }             │   │
│  │  SystemEvent::ClaudeStreamDelta { delta }                │   │
│  │  SystemEvent::PlaybackComplete (NEW)                     │   │
│  │                                                           │   │
│  │  Chord Recognition: Pure function (src/chord.rs)         │   │
│  │    Called from: Conversation Manager + Terminal UI       │   │
│  └──────────────────────────────────────────────────────────┘   │
├─────────────────────────────────────────────────────────────────┤
│                 External Integrations                            │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐          │
│  │ Claude API   │  │  MIDI Input  │  │ MIDI Output  │          │
│  │ (streaming   │  │   (midir)    │  │   (midir)    │          │
│  │  with tools) │  │              │  │   NEW WIRE   │          │
│  └──────────────┘  └──────────────┘  └──────────────┘          │
└─────────────────────────────────────────────────────────────────┘
```

## Component Integration Points

### 1. Tool Use Integration (Conversation Manager)

**Current:** Conversation manager streams Claude responses, processes TextDelta events.

**Change:** Add handling for tool_use content blocks WITHIN existing stream loop.

**MessageStreamEvent Variants for Tool Use:**
```rust
// From claudius 0.16.0 documentation

MessageStreamEvent::ContentBlockStart(start_event)
// Contains: content_block field
// For tools: ContentBlock::ToolUse { id, name, input (initially empty) }

MessageStreamEvent::ContentBlockDelta(delta_event)
// Contains: delta field with variants:
//   - ContentBlockDelta::TextDelta(text_delta) - existing
//   - ContentBlockDelta::InputJsonDelta(json_delta) - NEW for tools
//       json_delta.partial_json: String (incrementally streamed JSON)

MessageStreamEvent::ContentBlockStop(stop_event)
// Signals end of content block
// For tools: This is when tool input JSON is complete

MessageStreamEvent::MessageStop(stop_event)
// End of entire message (may have stop_reason: "tool_use")
```

**Tool Use Loop Pattern:**
```rust
// In handle_user_playing() after client.stream(params)

let mut accumulated_text = String::new();
let mut current_tool_use_id: Option<String> = None;
let mut accumulated_tool_input = String::new();

tokio::pin!(stream);
while let Some(result) = stream.next().await {
    match result? {
        MessageStreamEvent::ContentBlockStart(start_event) => {
            // Identify content block type
            if let ContentBlock::ToolUse(tool_use) = start_event.content_block {
                current_tool_use_id = Some(tool_use.id);
                accumulated_tool_input.clear();

                // Emit to UI that Claude wants to play something
                event_tx.send(SystemEvent::Info {
                    message: format!("Claude is preparing to play: {}", tool_use.name)
                }).await?;
            }
        }

        MessageStreamEvent::ContentBlockDelta(delta_event) => {
            match delta_event.delta {
                ContentBlockDelta::TextDelta(text_delta) => {
                    // Existing text streaming
                    accumulated_text.push_str(&text_delta.text);
                    event_tx.send(SystemEvent::ClaudeStreamDelta {
                        delta: text_delta.text
                    }).await?;
                }
                ContentBlockDelta::InputJsonDelta(json_delta) => {
                    // NEW: Accumulate partial JSON for tool input
                    accumulated_tool_input.push_str(&json_delta.partial_json);
                }
                _ => {} // ThinkingDelta, SignatureDelta, etc.
            }
        }

        MessageStreamEvent::ContentBlockStop(_) => {
            // If we were accumulating tool input, execute tool now
            if let Some(tool_id) = current_tool_use_id.take() {
                // Parse complete JSON
                let tool_input: PlayChordInput =
                    serde_json::from_str(&accumulated_tool_input)?;

                // Execute tool: play MIDI
                let events = vec![MusicalEvent::Notes {
                    notes: tool_input.notes,
                    duration_ms: tool_input.duration_ms,
                }];

                // BLOCKING call is OK in async context for short MIDI playback
                play_musical_events(&mut conn_out, &events);

                // Add tool_result to conversation history
                history.push(MessageParam {
                    role: MessageRole::User,
                    content: MessageParamContent::ToolResult(ToolResultBlock {
                        tool_use_id: tool_id,
                        content: vec![ToolResultContent::Text {
                            text: "Chord played successfully".to_string()
                        }],
                        is_error: false,
                    }),
                });

                // Stream continues automatically - Claude will generate text response
                accumulated_tool_input.clear();
            }
        }

        MessageStreamEvent::MessageStop(_) => {
            event_tx.send(SystemEvent::ClaudeResponseComplete).await?;
            break;
        }

        _ => {} // Ping, other events
    }
}

// Add assistant's complete response to history
history.push(MessageParam {
    role: MessageRole::Assistant,
    content: MessageParamContent::Blocks(accumulated_content_blocks),
});
```

**Critical Insight:** Tool execution happens SYNCHRONOUSLY during stream processing. Don't spawn separate task - just block and wait for MIDI playback to complete (200-2000ms typical).

**Source:** [Streaming Messages - Claude API](https://platform.claude.com/docs/en/build-with-claude/streaming), [Tool Use Implementation](https://platform.claude.com/docs/en/agents-and-tools/tool-use/implement-tool-use) (HIGH confidence - official docs)

### 2. MIDI Playback Integration

**Current:** midi.rs has play_musical_events() but it's not wired to actors.

**Two Options:**

#### Option A: Direct Call in Conversation Manager (RECOMMENDED)

**Why:** Simpler, avoids channel overhead, blocking is acceptable.

```rust
// In conversation.rs

use crate::midi::play_musical_events;
use midir::MidiOutputConnection;

pub async fn run(
    mut event_rx: mpsc::Receiver<SystemEvent>,
    event_tx: mpsc::Sender<SystemEvent>,
    mut conn_out: MidiOutputConnection,  // NEW: passed from main
    shutdown: CancellationToken,
    claude_config: ClaudeConfig,
) -> Result<()> {
    // ... existing setup ...

    // In handle_user_playing_with_tools:
    // After parsing tool_input:
    play_musical_events(&mut conn_out, &events);

    // Continue processing
}
```

**Main.rs changes:**
```rust
// Create MIDI output connection
let midi_out = MidiOutput::new("midichat-output")?;
let out_port_index = get_midi_output_port(&midi_out);
let out_ports = midi_out.ports();
let conn_out = midi_out.connect(&out_ports[out_port_index], "midichat")?;

// Pass to conversation manager
let conv_handle = tokio::spawn(async move {
    actors::conversation::run(
        event_rx,
        ui_tx,
        conn_out,  // NEW
        conv_shutdown,
        claude_cfg
    ).await
});
```

**Trade-offs:**
- Pro: Simple, direct, no extra channels
- Pro: Blocking is fine (MIDI playback is fast)
- Con: Conversation manager depends on midir (but it already depends on claudius, so acceptable)

#### Option B: Separate MIDI Playback Actor

**Why:** Maximum decoupling, follows existing actor pattern.

```rust
// actors/midi_playback.rs (new file)

pub async fn run(
    mut event_rx: mpsc::Receiver<SystemEvent>,
    shutdown: CancellationToken,
    mut conn_out: MidiOutputConnection,
) -> Result<()> {
    loop {
        tokio::select! {
            Some(event) = event_rx.recv() => {
                match event {
                    SystemEvent::PlayChord { notes, duration_ms } => {
                        let events = vec![MusicalEvent::Notes { notes, duration_ms }];
                        play_musical_events(&mut conn_out, &events);
                    }
                    _ => {}
                }
            }
            _ = shutdown.cancelled() => break,
        }
    }
    Ok(())
}
```

**Main.rs changes:**
```rust
let (playback_tx, playback_rx) = mpsc::channel::<SystemEvent>(32);

// Spawn playback actor
let playback_handle = tokio::spawn(async move {
    actors::midi_playback::run(playback_rx, shutdown.clone(), conn_out).await
});

// Pass playback_tx to conversation manager
```

**Trade-offs:**
- Pro: Clean separation, testable independently
- Con: Extra channel, extra actor to manage
- Con: Adds complexity for minimal benefit

**Recommendation:** Option A (direct call) for v2. Refactor to Option B if playback logic becomes complex.

### 3. Chord Recognition Integration

**Two Locations, Different Purposes:**

#### Location 1: Terminal UI (Real-time Display)

**Purpose:** Show user what they played immediately.

```rust
// In terminal_ui.rs

use crate::chord::recognize_chords_in_events;

match event {
    SystemEvent::UserFinishedPlaying { events } => {
        // Recognize chords for display
        let chords = recognize_chords_in_events(&events);

        let display_text = if !chords.is_empty() {
            format!(
                "You played: {}",
                chords.iter()
                    .map(|c| c.to_string())  // e.g., "Dm7", "G7"
                    .collect::<Vec<_>>()
                    .join(" → ")
            )
        } else {
            format!("You played {} notes", events.len())
        };

        self.messages.push(Message {
            role: Role::User,
            content: display_text,
        });
    }
}
```

#### Location 2: Conversation Manager (Enrich Claude Input)

**Purpose:** Give Claude human-readable chord names to reference.

```rust
// In conversation.rs format_musical_events_as_json()

use crate::chord::recognize_chords_in_events;

fn format_musical_events_as_json(events: &[MusicalEvent]) -> String {
    let json = serde_json::to_string_pretty(&events)?;

    // NEW: Add chord recognition
    let chords = recognize_chords_in_events(events);

    let chord_context = if !chords.is_empty() {
        format!(
            "\n\nRecognized chords: {}",
            chords.iter()
                .map(|c| format!("{} ({})", c.name(), c.notes_as_string()))
                .collect::<Vec<_>>()
                .join(", ")
        )
    } else {
        String::new()
    };

    format!(
        "I just played these musical events:\n\n```json\n{}\n```{}",
        json,
        chord_context
    )
}
```

**Benefit:** Claude can say "That Dm7 is the ii chord in C major" instead of just "That chord with notes [62, 65, 69, 72]".

### 4. Chord Recognition Implementation

**Pure Function Pattern:**

```rust
// src/chord.rs (new file)

use crate::types::MusicalEvent;

#[derive(Debug, Clone)]
pub struct ChordInfo {
    pub root: u8,           // MIDI note number
    pub quality: ChordQuality,
    pub voicing: Vec<u8>,   // Actual notes played
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChordQuality {
    Major,
    Minor,
    Dominant7,
    Major7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    Augmented,
    Sus4,
    Sus2,
    Unknown,
}

impl ChordInfo {
    pub fn name(&self) -> String {
        format!("{}{}", note_name(self.root), self.quality)
    }

    pub fn notes_as_string(&self) -> String {
        self.voicing.iter()
            .map(|&n| note_name(n))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl std::fmt::Display for ChordQuality {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Major => write!(f, "maj"),
            Self::Minor => write!(f, "m"),
            Self::Dominant7 => write!(f, "7"),
            Self::Major7 => write!(f, "maj7"),
            Self::Minor7 => write!(f, "m7"),
            Self::HalfDiminished7 => write!(f, "m7♭5"),
            Self::Diminished7 => write!(f, "dim7"),
            Self::Augmented => write!(f, "aug"),
            Self::Sus4 => write!(f, "sus4"),
            Self::Sus2 => write!(f, "sus2"),
            Self::Unknown => write!(f, ""),
        }
    }
}

pub fn recognize_chords_in_events(events: &[MusicalEvent]) -> Vec<ChordInfo> {
    events.iter()
        .filter_map(|event| {
            if let MusicalEvent::Notes { notes, .. } = event {
                if notes.len() >= 3 {
                    recognize_chord(notes)
                } else {
                    None
                }
            } else {
                None
            }
        })
        .collect()
}

pub fn recognize_chord(notes: &[u8]) -> Option<ChordInfo> {
    if notes.len() < 3 {
        return None;
    }

    // Find root (lowest note)
    let root = *notes.iter().min()?;

    // Normalize to intervals from root (mod 12)
    let mut intervals: Vec<u8> = notes.iter()
        .map(|&n| (n - root) % 12)
        .collect();
    intervals.sort();
    intervals.dedup();

    // Pattern matching against known chord intervals
    let quality = match intervals.as_slice() {
        [0, 4, 7] => ChordQuality::Major,
        [0, 3, 7] => ChordQuality::Minor,
        [0, 4, 7, 10] => ChordQuality::Dominant7,
        [0, 4, 7, 11] => ChordQuality::Major7,
        [0, 3, 7, 10] => ChordQuality::Minor7,
        [0, 3, 6, 10] => ChordQuality::HalfDiminished7,
        [0, 3, 6, 9] => ChordQuality::Diminished7,
        [0, 4, 8] => ChordQuality::Augmented,
        [0, 5, 7] => ChordQuality::Sus4,
        [0, 2, 7] => ChordQuality::Sus2,
        _ => ChordQuality::Unknown,
    };

    Some(ChordInfo {
        root,
        quality,
        voicing: notes.to_vec(),
    })
}

fn note_name(midi_note: u8) -> String {
    const NAMES: &[&str] = &["C", "C♯", "D", "D♯", "E", "F",
                             "F♯", "G", "G♯", "A", "A♯", "B"];
    NAMES[(midi_note % 12) as usize].to_string()
}
```

**Confidence:** HIGH - Standard chord recognition algorithm.

**Source:** [Chord Recognition GitHub Topics](https://github.com/topics/chord-recognition), [rust-music-theory library](https://github.com/ozankasikci/rust-music-theory) (MEDIUM confidence - community resources, well-established algorithm)

## New SystemEvent Variants

```rust
// events.rs additions

#[derive(Debug, Clone)]
pub enum SystemEvent {
    // === EXISTING variants ===
    UserFinishedPlaying { events: Vec<MusicalEvent> },
    UserPlaying,
    ClaudeStreamDelta { delta: String },
    ClaudeResponseComplete,
    ClaudeError { error: String },
    Shutdown,
    Info { message: String },
    Error { source: String, message: String },

    // === NEW variants (if using Option B for MIDI playback actor) ===
    PlayChord {
        notes: Vec<u8>,
        duration_ms: u64,
    },

    PlaybackComplete,
}
```

**Note:** PlayChord and PlaybackComplete only needed if using separate MIDI playback actor (Option B). For Option A (direct call), no new events needed.

## Data Flow Patterns

### Pattern 1: Tool Use Loop (Synchronous Execution in Stream)

**Flow:**
```
User plays Dm7 chord
    ↓
MIDI Monitor detects pause (1500ms)
    ↓
UserFinishedPlaying { events: [Notes{notes: [62,65,69,72], duration: 500}] }
    ↓
Conversation Manager receives event
    ↓
Recognize chords: Dm7
    ↓
Format for Claude: "I played: Dm7 (D, F, A, C)"
    ↓
Send to Claude API with tool definition (play_chord)
    ↓
Claude streams response:
    ├─ ContentBlockDelta(TextDelta): "That's a ii chord. Try resolving to G7..."
    ├─ ContentBlockStart(ToolUse): play_chord
    ├─ ContentBlockDelta(InputJsonDelta): '{"notes": [67,71,74,77], "duration_ms": 1000}'
    ├─ ContentBlockStop → Execute tool:
    │   ├─ Parse JSON
    │   ├─ play_musical_events(&mut conn_out, [Notes{notes: [67,71,74,77], duration: 1000}])
    │   │   └─ BLOCKS for 1000ms (acceptable)
    │   └─ Add tool_result to history
    ├─ ContentBlockDelta(TextDelta): "That G7 creates tension that wants to resolve..."
    └─ MessageStop
        ↓
Terminal UI displays full response
```

**Critical:** Tool execution is INLINE with streaming, not separate task.

### Pattern 2: Chord Recognition (Dual-Purpose Pure Function)

**Flow:**
```
UserFinishedPlaying { events }
    ↓
    ├──→ Terminal UI Actor
    │    └─ recognize_chords_in_events(events)
    │       └─ Display: "You played: Dm7"
    │
    └──→ Conversation Manager Actor
         └─ format_musical_events_as_json(events)
            └─ recognize_chords_in_events(events)
               └─ Append to prompt: "Recognized chords: Dm7"
```

**Trade-off:** Runs twice (cheap, <1ms for typical chord).

## Anti-Patterns to Avoid

### Anti-Pattern 1: Breaking Stream for Tool Execution

**What people might do:**
```rust
// When tool_use detected:
break;  // Exit stream loop
execute_tool();
// Restart new stream with tool_result
let new_stream = client.stream(params_with_tool_result).await?;
```

**Why it's wrong:**
- Claude streaming expects continuous connection
- Tool result should be added to history, stream continues naturally
- Extra API call, loses accumulated state

**Do this instead:** Handle tool_use WITHIN stream loop, let stream continue.

### Anti-Pattern 2: Async Tool Execution with Channels

**What people might do:**
```rust
// On tool_use:
playback_tx.send(PlayChord { ... }).await?;
// Wait for response
let result = playback_rx.recv().await?;
// Continue stream
```

**Why it's wrong:**
- Stream processing paused waiting for playback
- Race condition: stream may timeout
- Unnecessary complexity

**Do this instead:** Just call play_musical_events() synchronously. It's fast.

### Anti-Pattern 3: Parsing Partial InputJsonDelta

**What people might do:**
```rust
ContentBlockDelta::InputJsonDelta(json_delta) => {
    // Try to parse immediately
    let input: PlayChordInput = serde_json::from_str(&json_delta.partial_json)?;
    execute_tool(input);  // WRONG - JSON incomplete!
}
```

**Why it's wrong:**
- InputJsonDelta is PARTIAL - may be half a JSON object
- Only complete at ContentBlockStop
- Will fail to parse

**Do this instead:** Accumulate all deltas until ContentBlockStop, then parse.

### Anti-Pattern 4: Complex Chord Recognition Library

**What people might do:**
```rust
// Add dependency on full music theory library
[dependencies]
music_note = "1.0"
rust_music_theory = "0.3"
chord_detector = "0.1"
```

**Why it's wrong (for v2):**
- Over-engineering for simple chord identification
- Extra dependencies, compilation time
- Jazz chords (ii-V-I, tritone subs) don't need complex library

**Do this instead:** Implement simple pattern matcher (shown above). 20 lines covers 90% of jazz chords.

## Build Order (Integration Phases)

### Phase 1: Chord Recognition (Low Risk)
**Duration:** 1 plan

1. Create `src/chord.rs` with pure functions
2. Add ChordInfo to types or chord module
3. Unit tests with known chords
4. Integrate into Terminal UI display
5. Test: User plays Dm7, sees "You played: Dm7"

**Why first:** No dependencies, pure function, immediate user value.

### Phase 2: MIDI Output Wiring (Medium Risk)
**Duration:** Part of tool use plan

1. Add MIDI output connection to main.rs
2. Pass to Conversation Manager (Option A) OR spawn actor (Option B)
3. Test with manual play_musical_events() call
4. Verify MIDI output works independently

**Why second:** Proves hardware layer before adding Claude complexity.

### Phase 3: Tool Use Loop (High Risk)
**Duration:** 1-2 plans

1. Add tool definition to Claude API params
2. Handle MessageStreamEvent::ContentBlockStart
3. Handle ContentBlockDelta::InputJsonDelta accumulation
4. Handle ContentBlockStop → parse JSON → execute tool
5. Add tool_result to history
6. Verify stream continues with text response
7. End-to-end test: Claude decides to demonstrate chord

**Why third:** Most complex, depends on Phase 2.

### Phase 4: Chord Recognition in Claude Input (Low Risk)
**Duration:** Part of Phase 3

1. Add chord recognition to format_musical_events_as_json()
2. Test that Claude references chord names
3. Verify improved teaching quality

**Why fourth:** Enhancement after core loop working.

## Risk Assessment

| Component | Risk | Mitigation |
|-----------|------|------------|
| Chord Recognition | LOW | Well-understood algorithm, pure function |
| MIDI Output Wiring | LOW | Direct midir connection, follows existing pattern |
| Tool Use Loop | HIGH | Complex event handling, follow official docs exactly |
| Streaming + Blocking | MEDIUM | Verify tokio handles sync calls correctly (should be fine) |
| Tool Input Parsing | MEDIUM | Careful JSON accumulation, handle partial deltas |

**Highest Risk:** Tool use loop integration. Requires careful handling of all MessageStreamEvent types.

**Mitigation:** Follow official Claude docs exactly, handle all event types explicitly, extensive testing.

## Integration Checklist

**Before starting Phase 3 (Tool Use):**
- [ ] Chord recognition working in Terminal UI
- [ ] MIDI output connection established
- [ ] play_musical_events() verified with manual test
- [ ] claudius 0.16.0 documentation reviewed
- [ ] Tool definition JSON schema prepared

**During Phase 3:**
- [ ] Tool definition added to Claude params
- [ ] All MessageStreamEvent types handled
- [ ] InputJsonDelta accumulation tested
- [ ] Tool execution happens at ContentBlockStop
- [ ] tool_result added to history correctly
- [ ] Stream continues after tool execution
- [ ] Error handling for invalid tool input
- [ ] End-to-end test: User plays → Claude suggests → Claude plays

## Sources

**Claude Tool Use (HIGH confidence - official):**
- [Streaming Messages - Claude API Docs](https://platform.claude.com/docs/en/build-with-claude/streaming)
- [How to implement tool use - Claude API Docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/implement-tool-use)
- [Fine-grained tool streaming - Claude Docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/fine-grained-tool-streaming)

**Claudius Rust SDK (MEDIUM-HIGH confidence):**
- [Claudius on crates.io](https://crates.io/crates/claudius) - v0.16.0 confirmed
- [Claudius on Lib.rs](https://lib.rs/crates/claudius) - SDK description
- [Claudius docs.rs](https://docs.rs/claudius/0.16.0/claudius/) - API types

**Chord Recognition (MEDIUM confidence - community):**
- [chord-recognition GitHub Topics](https://github.com/topics/chord-recognition) - Algorithm examples
- [rust-music-theory library](https://github.com/ozankasikci/rust-music-theory) - Rust implementation reference
- [music-note crate](https://docs.rs/music-note) - Alternative library
- [Chord Detector and Chromagram](https://github.com/adamstark/Chord-Detector-and-Chromagram) - Academic implementation

**Actor Pattern (HIGH confidence - existing v1):**
- [Actors with Tokio - Alice Ryhl](https://ryhl.io/blog/actors-with-tokio/) - Used in Phase 1
- Current codebase: Phase 1-3 implementation

---
*Architecture research for: AI MIDI Playback & Chord Recognition*
*Focus: Integration with existing v1 actor architecture*
*Researched: 2026-02-13*
