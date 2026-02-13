# Pitfalls Research

**Domain:** AI MIDI Playback and Chord Recognition Integration
**Researched:** 2026-02-13
**Confidence:** HIGH

## Critical Pitfalls

### Pitfall 1: MIDI Feedback Loop (Claude Hears Its Own Output)

**What goes wrong:**
Claude plays a chord via MIDI output → MIDI monitor picks it up as input → sends it to Claude as "user played this" → Claude responds → plays another chord → infinite loop. System spirals out of control, conversation becomes nonsensical, MIDI port floods with messages.

**Why it happens:**
- MIDI output and input use the same device/port
- No distinction between "user input" and "AI output" in MIDI stream
- MIDI monitor indiscriminately captures ALL MIDI events regardless of source
- Natural to assume "if it's in the MIDI stream, the user played it"

**How to avoid:**

**Option 1: Separate virtual ports** (Recommended)
```rust
// Use different ports for input vs. output
let input_port = midi_in.connect("User Keyboard", ...)?;
let output_port = midi_out.connect("Claude Output", ...)?;
```

**Option 2: Source tracking flag**
```rust
struct MidiMonitor {
    is_outputting: Arc<AtomicBool>,  // Set true when Claude is playing
}

// In MIDI callback
if !is_outputting.load(Ordering::SeqCst) {
    // Only process if we're not currently outputting
    collector.add_event(event);
}
```

**Option 3: Timestamp-based filtering**
```rust
// Track when we last sent MIDI output
let last_output_time = Arc::new(Mutex::new(Instant::now()));

// In MIDI input callback
let time_since_output = last_output_time.lock().unwrap().elapsed();
if time_since_output > Duration::from_millis(500) {
    // Safe to process - enough time has passed since our output
    collector.add_event(event);
}
```

**Warning signs:**
- Conversation becomes repetitive ("You played C major again!")
- MIDI output triggers immediately after user stops playing
- Logs show UserFinishedPlaying events when user hasn't touched keyboard
- System becomes unresponsive due to rapid event loop

**Phase to address:**
Phase implementing MIDI output (CRITICAL - must be in same phase as MIDI output feature)

---

### Pitfall 2: Missing Tool Use Stream Events

**What goes wrong:**
Current code only handles `ContentBlockDelta::TextDelta` and `MessageStop`. When Claude wants to use a tool (play MIDI), you never receive the tool call. Claude thinks it played the chord, but nothing happens. User sees: "Now play G7 [67, 71, 74, 77]" as text instead of hearing the chord.

**Why it happens:**
- Tool use introduces new event types: `ContentBlockStart`, `ContentBlockDelta::InputJsonDelta`
- Streaming code that only matches on `TextDelta` silently ignores tool events
- No compilation error - events are just dropped in the `_ => {}` catch-all
- Easy to forget: tool use block comes AFTER text block ("I'll play this for you" → tool_use block)

**How to avoid:**

```rust
// BEFORE (current code - BREAKS with tools)
match result? {
    MessageStreamEvent::ContentBlockDelta(delta_event) => {
        if let ContentBlockDelta::TextDelta(text_delta) = delta_event.delta {
            // Process text...
        }
    }
    MessageStreamEvent::MessageStop(_) => { break; }
    _ => {} // DANGER: Silently drops tool events!
}

// AFTER (handles tools)
match result? {
    MessageStreamEvent::ContentBlockStart(start_event) => {
        // Track content block type (text vs tool_use)
        current_block_type = start_event.content_block.type;
    }
    MessageStreamEvent::ContentBlockDelta(delta_event) => {
        match delta_event.delta {
            ContentBlockDelta::TextDelta(text_delta) => {
                // Accumulate text...
            }
            ContentBlockDelta::InputJsonDelta(json_delta) => {
                // Accumulate tool input JSON...
                tool_input_json.push_str(&json_delta.partial_json);
            }
            _ => {}
        }
    }
    MessageStreamEvent::ContentBlockStop(stop_event) => {
        // If this was a tool_use block, parse accumulated JSON and execute
        if current_block_type == "tool_use" {
            let tool_input = serde_json::from_str(&tool_input_json)?;
            execute_midi_tool(tool_input).await?;
        }
    }
    MessageStreamEvent::MessageStop(_) => { break; }
    _ => {}
}
```

**Critical detail:** `InputJsonDelta` contains **partial JSON strings**, not objects. Must accumulate string, then parse on `ContentBlockStop`.

**Warning signs:**
- Tool definitions added but Claude never "uses" them (no MIDI output)
- Logs show `ContentBlockStart` events but no corresponding handling
- User prompt says "play this chord" but only text response appears
- `stop_reason` is `tool_use` but nothing was executed

**Phase to address:**
Phase implementing tool use (CRITICAL - must be part of tool use feature, not later)

---

### Pitfall 3: No Tool Result Response (Conversation Breaks)

**What goes wrong:**
Claude calls tool → you execute it → you forget to send `tool_result` message back → Claude never responds → conversation hangs. User sees the text "I'll play G7 for you" but no follow-up message. Dead air.

**Why it happens:**
- Tool use creates multi-turn flow: user → assistant (with tool_use) → user (with tool_result) → assistant (final response)
- Easy to think "tool executed, we're done" and not continue conversation
- Current code only handles single-turn: user message → assistant response → done
- No error if you don't send tool_result - Claude just waits forever

**How to avoid:**

```rust
// Multi-turn conversation flow required for tools
let mut conversation_history: Vec<MessageParam> = vec![/* user message */];

loop {
    // Call Claude
    let response = call_claude_streaming(&client, &conversation_history).await?;

    // Add assistant response to history
    conversation_history.push(MessageParam {
        role: MessageRole::Assistant,
        content: response.content.clone(), // Contains tool_use blocks
    });

    // Check stop reason
    match response.stop_reason {
        "tool_use" => {
            // Extract tool calls and execute them
            let tool_results = execute_tools(&response.content).await?;

            // CRITICAL: Send tool results back as user message
            conversation_history.push(MessageParam {
                role: MessageRole::User,
                content: MessageParamContent::Blocks(tool_results),
            });

            // Loop continues → calls Claude again with tool results
        }
        "end_turn" => {
            break; // Conversation complete
        }
        "max_tokens" => {
            // Handle truncation...
        }
        _ => {}
    }
}
```

**Important formatting:**
- Tool result blocks MUST come FIRST in content array
- Tool results must be in SINGLE user message (not separate messages per tool)
- Each `tool_result` must have matching `tool_use_id`

```rust
// WRONG - text before tool_result
content: vec![
    ContentBlock::Text("Here's the result:"),  // ❌ 400 error
    ContentBlock::ToolResult { tool_use_id: "...", ... }
]

// CORRECT - tool_result first
content: vec![
    ContentBlock::ToolResult { tool_use_id: "...", ... },
    ContentBlock::Text("What should I play next?")  // ✅ Optional
]
```

**Warning signs:**
- Conversation stops after "I'll play..." message
- Logs show `stop_reason: "tool_use"` but no subsequent API call
- API returns 400 error about missing tool_result blocks
- User has to re-prompt to get Claude's response

**Phase to address:**
Phase implementing tool use (CRITICAL - part of core tool use loop)

---

### Pitfall 4: Blocking MIDI I/O Stalls Streaming Display

**What goes wrong:**
MIDI output is blocking I/O. You call `midi_out.send()` in the streaming loop → blocks for 50-200ms → text stops flowing to terminal → user sees stuttering, frozen display during chord playback. Ruins real-time feel.

**Why it happens:**
- midir uses blocking I/O (no async support)
- MIDI output happens in same async task as streaming text processing
- Tokio relies on cooperative scheduling - blocking call monopolizes thread
- Even "fast" MIDI operations take tens of milliseconds (unacceptable in streaming)

**How to avoid:**

```rust
// WRONG - blocks streaming
match delta_event.delta {
    ContentBlockDelta::TextDelta(text) => {
        display_text(&text);
    }
    ContentBlockDelta::InputJsonDelta(json) => {
        // ...accumulate tool JSON...
    }
}
// Later in ContentBlockStop:
midi_out.send(&midi_message)?;  // ❌ BLOCKS - freezes text display

// CORRECT - spawn blocking task
match delta_event.delta {
    ContentBlockDelta::TextDelta(text) => {
        display_text(&text);
    }
}
// Later in ContentBlockStop:
let midi_out = midi_out.clone();
let midi_message = midi_message.clone();
tokio::task::spawn_blocking(move || {
    midi_out.send(&midi_message)?;  // ✅ Doesn't block streaming
});
```

**Alternative: Send via channel to dedicated MIDI output actor**
```rust
// In streaming loop
tool_result_tx.send(PlayChordCommand { notes: vec![60, 64, 67] }).await?;

// Separate MIDI output actor
async fn midi_output_actor(
    mut command_rx: mpsc::Receiver<PlayChordCommand>,
    midi_out: MidiOutput,
) {
    while let Some(cmd) = command_rx.recv().await {
        // spawn_blocking per command or keep MIDI in blocking context
        tokio::task::spawn_blocking(move || {
            midi_out.send(&cmd.to_midi_bytes())?;
        }).await?;
    }
}
```

**Warning signs:**
- Text display freezes briefly when chords play
- Logs show delayed message processing during MIDI output
- `tokio-console` shows tasks blocking runtime threads
- User complains of "laggy" or "stuttering" responses

**Phase to address:**
Phase implementing MIDI output (CRITICAL - must be part of MIDI output design)

---

### Pitfall 5: Partial JSON During max_tokens Truncation

**What goes wrong:**
Claude streaming hits `max_tokens` limit mid-tool-call → `InputJsonDelta` stream ends with incomplete JSON like `{"notes": [60, 64` → parsing fails → crash or silent failure → user sees error instead of music.

**Why it happens:**
- `InputJsonDelta` sends partial JSON strings, not validated objects
- Stream can end at ANY character if `max_tokens` reached
- No guarantee of valid JSON on truncation (unlike end_turn)
- Easy to assume "if I got a tool_use block, the JSON is complete"

**How to avoid:**

```rust
// Accumulate JSON and handle truncation
let mut tool_input_json = String::new();
let mut stop_reason = "";

// ... in streaming loop ...
ContentBlockDelta::InputJsonDelta(json_delta) => {
    tool_input_json.push_str(&json_delta.partial_json);
}
MessageStop(stop_event) => {
    stop_reason = &stop_event.stop_reason;
}

// After stream ends:
if stop_reason == "tool_use" {
    // Safe - stream completed normally
    let tool_input = serde_json::from_str(&tool_input_json)?;
    execute_tool(tool_input).await?;
} else if stop_reason == "max_tokens" {
    // Check if truncated during tool use
    if !tool_input_json.is_empty() {
        // Incomplete tool call - retry with higher max_tokens
        event_tx.send(SystemEvent::ClaudeError {
            error: "Response truncated during tool use. Retrying...".to_string(),
        }).await?;

        // Retry with higher limit
        let params = MessageCreateParams::new_streaming(
            max_tokens * 2,  // Double the limit
            history.clone(),
            model.clone(),
        );
        // ... retry stream ...
    }
}
```

**Alternative: Defensive parsing**
```rust
match serde_json::from_str(&tool_input_json) {
    Ok(tool_input) => {
        execute_tool(tool_input).await?;
    }
    Err(e) if stop_reason == "max_tokens" => {
        // Truncation - expected failure
        warn!("Tool JSON incomplete due to max_tokens: {}", e);
        // Return error to Claude or retry
    }
    Err(e) => {
        // Unexpected parse error
        error!("Invalid tool JSON: {}", e);
    }
}
```

**Warning signs:**
- JSON parse errors in logs
- Errors mentioning "unexpected end of JSON input"
- `stop_reason` is `max_tokens` and tool calls were in progress
- Works with short responses, fails with long responses

**Phase to address:**
Phase implementing tool use (should be handled in initial tool implementation)

---

### Pitfall 6: Enharmonic Confusion in Chord Recognition

**What goes wrong:**
User plays C# major (MIDI: 61, 65, 68). Chord recognition identifies it as Db major. Claude responds "You played Db major" but user thinks in sharps. Confusion ensues. Or worse: in context of A major, C# is the III chord, but system reports Db (no harmonic meaning in A major).

**Why it happens:**
- MIDI has no concept of sharps vs flats (just numbers)
- Chord recognition must CHOOSE a spelling without key context
- Default algorithms often pick flats (alphabetically earlier)
- Correct spelling requires key context, which may not be established yet

**How to avoid:**

**Option 1: Show both spellings initially**
```rust
fn identify_chord(notes: &[u8]) -> String {
    let root_midi = notes[0];
    let quality = analyze_intervals(notes);

    // Provide both spellings for black keys
    let enharmonic_name = match root_midi % 12 {
        1 => "C#/Db",
        3 => "D#/Eb",
        6 => "F#/Gb",
        8 => "G#/Ab",
        10 => "A#/Bb",
        _ => pitch_class_to_name(root_midi % 12),
    };

    format!("{} {}", enharmonic_name, quality)
}
```

**Option 2: Maintain key context**
```rust
struct ConversationContext {
    current_key: Option<KeySignature>,  // Track established key
}

fn spell_chord_in_key(root: u8, key: &KeySignature) -> &str {
    // Use key signature to determine sharp vs flat spelling
    if key.is_sharp_key() {
        sharp_spelling(root)
    } else {
        flat_spelling(root)
    }
}
```

**Option 3: Let Claude handle it in system prompt**
```
When identifying chords, consider the harmonic context:
- In sharp keys (G, D, A, E, B, F#, C#), spell accidentals as sharps
- In flat keys (F, Bb, Eb, Ab, Db, Gb, Cb), spell accidentals as flats
- When key is ambiguous, provide both spellings: "C#/Db major"
```

**Warning signs:**
- User corrects Claude's chord names ("I played C#, not Db!")
- Inconsistent spelling across conversation
- Theory explanations don't match user's mental model
- System identifies chords correctly but with "wrong" spelling for context

**Phase to address:**
Phase implementing chord recognition (include in initial feature)

---

### Pitfall 7: Inversion Detection Missing (Voicing Confusion)

**What goes wrong:**
User plays C major in first inversion (MIDI: 64, 67, 72 - E, G, C). System identifies "E minor" (E is lowest note). Claude responds with wrong analysis. User loses trust in system's theory knowledge.

**Why it happens:**
- Naive chord recognition uses lowest note as root
- Inversions put different chord tones in bass
- First inversion: 3rd in bass. Second inversion: 5th in bass.
- Requires analyzing intervals, not just lowest note

**How to avoid:**

```rust
fn identify_chord(notes: &[u8]) -> ChordAnalysis {
    let sorted_notes: Vec<u8> = notes.iter().copied().sorted().collect();

    // Calculate intervals from lowest note
    let intervals: Vec<u8> = sorted_notes.iter()
        .map(|&n| (n - sorted_notes[0]) % 12)
        .collect();

    // Try all rotations to find root position
    let mut best_match = None;
    for rotation in 0..sorted_notes.len() {
        let rotated_intervals = rotate_intervals(&intervals, rotation);
        if let Some(chord) = match_chord_pattern(&rotated_intervals) {
            best_match = Some((chord, rotation));
            break;
        }
    }

    match best_match {
        Some((chord, 0)) => {
            ChordAnalysis {
                root: sorted_notes[0],
                quality: chord.quality,
                inversion: Inversion::Root,
            }
        }
        Some((chord, inv)) => {
            let root = sorted_notes[inv];
            ChordAnalysis {
                root,
                quality: chord.quality,
                inversion: match inv {
                    1 => Inversion::First,
                    2 => Inversion::Second,
                    _ => Inversion::Other(inv),
                },
            }
        }
        None => {
            // Fallback or "unknown chord"
            ChordAnalysis::unknown()
        }
    }
}

fn match_chord_pattern(intervals: &[u8]) -> Option<ChordPattern> {
    match intervals {
        [0, 4, 7] => Some(ChordPattern { quality: "major" }),
        [0, 3, 7] => Some(ChordPattern { quality: "minor" }),
        [0, 4, 7, 11] => Some(ChordPattern { quality: "maj7" }),
        [0, 4, 7, 10] => Some(ChordPattern { quality: "7" }),
        [0, 3, 7, 10] => Some(ChordPattern { quality: "m7" }),
        _ => None,
    }
}
```

**System prompt guidance:**
```
When user plays inversions, identify both the chord and its inversion:
- Root position: "C major (root position)"
- First inversion: "C major (1st inversion - E in bass)"
- Second inversion: "C major (2nd inversion - G in bass)"

Explain voice leading: "Moving from root position to first inversion keeps the top two notes (G and C) while E moves up."
```

**Warning signs:**
- Chord identified as wrong type when bass note changes
- "E minor" reported when user played C major/E
- User plays same chord in different voicings, gets different identifications
- Voice leading explanations don't make sense

**Phase to address:**
Phase implementing chord recognition (CRITICAL - affects core feature quality)

---

### Pitfall 8: Single Note Misidentified as Chord

**What goes wrong:**
User plays one note (C). System reports "C major" or crashes trying to analyze intervals. Claude says "nice C major chord" when user only played one note. Breaks illusion of musical understanding.

**Why it happens:**
- Chord recognition assumes multiple notes
- Single note has no intervals to analyze
- Easy to default to "major" or "root-only chord"
- Edge case often missed in initial implementation

**How to avoid:**

```rust
fn identify_musical_event(notes: &[u8]) -> MusicalAnalysis {
    match notes.len() {
        0 => MusicalAnalysis::Rest,
        1 => {
            let pitch = midi_to_pitch_name(notes[0]);
            MusicalAnalysis::SingleNote { pitch }
        }
        2 => {
            let interval = (notes[1] - notes[0]) % 12;
            MusicalAnalysis::Interval {
                lower: midi_to_pitch_name(notes[0]),
                upper: midi_to_pitch_name(notes[1]),
                interval_name: interval_to_name(interval),
            }
        }
        3..=6 => {
            // Chord analysis
            MusicalAnalysis::Chord(identify_chord(notes))
        }
        _ => {
            // Cluster / complex voicing
            MusicalAnalysis::Cluster { note_count: notes.len() }
        }
    }
}
```

**System prompt guidance:**
```
Identify what the user played accurately:
- Single note: "You played [pitch name]"
- Two notes: "You played a [interval name] ([lower note] to [upper note])"
- Three or more notes: Analyze as chord with quality and inversion

Don't assume single notes are chords. Ask: "Would you like to build this into a chord?"
```

**Warning signs:**
- Single notes identified as chords
- Crashes on one-note input
- System always expects chords, doesn't handle melodic playing
- User plays melody, gets nonsensical chord analysis

**Phase to address:**
Phase implementing chord recognition (edge case handling)

---

### Pitfall 9: Sustained Notes Misinterpreted as Repeated Chords

**What goes wrong:**
User plays C major chord and holds it for 5 seconds. MIDI monitoring detects 1500ms pause → emits UserFinishedPlaying → user still holding → detects another pause → emits again → Claude responds multiple times to same chord. "You played C major again. And again. And again."

**Why it happens:**
- Pause detection based on note-off events
- Sustained notes don't generate note-off until released
- If user plays chord → holds → releases all at once → only ONE pause event
- BUT if monitoring polls active notes, might misinterpret sustained state

**How to avoid:**

Current code already handles this correctly:
```rust
// In midi_monitor.rs - CORRECT approach
if !active_notes.notes.is_empty() {
    // Notes are still active - NO pause detection
    is_playing = true;
} else {
    // All notes released - start pause timer
    if let Some(note_off_time) = last_note_off_time {
        if note_off_time.elapsed() >= Duration::from_millis(1500) {
            // Pause confirmed
        }
    }
}
```

**Potential pitfall if refactoring:**
```rust
// WRONG - would trigger multiple events
if events_buffer.is_empty() && time_since_last_event > 1500ms {
    emit_finished_playing();  // ❌ Triggers while notes sustained
}

// CORRECT - check active notes
if active_notes.is_empty() && time_since_last_note_off > 1500ms {
    emit_finished_playing();  // ✅ Only when notes released
}
```

**Warning signs:**
- Duplicate UserFinishedPlaying events in logs
- Claude responds multiple times without user playing
- Events triggered during sustained chords
- Conversation loops with identical chord identifications

**Phase to address:**
Already handled in current implementation, but verify during MIDI output integration (feedback loop could mask this bug)

---

## Technical Debt Patterns

| Shortcut | Immediate Benefit | Long-term Cost | When Acceptable |
|----------|-------------------|----------------|-----------------|
| Skip tool_result validation | Faster initial implementation | Cryptic 400 errors from API, conversation breaks | Never - validation is 5 lines of code |
| Use lowest note as chord root | Simple algorithm | Wrong identification for inversions, poor theory teaching | Only for MVP proof-of-concept, must fix before users |
| Block on MIDI output in streaming loop | Simpler code flow | Stuttering display, poor UX | Never in streaming context |
| Ignore stop_reason in tool flow | Less conditional logic | Silent failures on truncation | Never - stop_reason is critical |
| Hardcode C major key for spelling | Avoids key detection complexity | Db major in G major context (nonsense) | Early prototype only |
| Single user message per tool result | Simpler message construction | Breaks parallel tool use later | Only if parallel tools never needed (unlikely) |

## Integration Gotchas

| Integration | Common Mistake | Correct Approach |
|-------------|----------------|------------------|
| claudius streaming | Only handle `TextDelta`, ignore other event types | Match on ALL ContentBlockDelta variants, handle InputJsonDelta for tools |
| midir + tokio | Call blocking MIDI I/O in async context | Wrap in `tokio::task::spawn_blocking` or use dedicated actor |
| Tool use API | Send tool_use without tool_result | Always implement full loop: tool_use → tool_result → final response |
| MIDI feedback | Use same port for input and output | Separate ports OR track output state with AtomicBool |
| Chord recognition | Identify chord from bass note only | Analyze all interval patterns, detect inversions |
| Stream truncation | Assume InputJsonDelta always completes | Check stop_reason, handle max_tokens mid-tool |

## Performance Traps

| Trap | Symptoms | Prevention | When It Breaks |
|------|----------|------------|----------------|
| Blocking MIDI in streaming | Text display freezes during playback | spawn_blocking for MIDI I/O | First MIDI output test |
| No tool_result sent back | Conversation hangs, no response | Implement complete tool loop | First tool use attempt |
| Parse JSON on every delta | CPU spikes during tool streaming | Accumulate string, parse once on ContentBlockStop | Large tool inputs |
| Feedback loop unbounded | System unresponsive, event flood | Separate ports OR source tracking | First MIDI output + input overlap |

## UX Pitfalls

| Pitfall | User Impact | Better Approach |
|---------|-------------|-----------------|
| Wrong enharmonic spelling | Confusion, feels like app doesn't understand theory | Show both spellings OR track key context |
| Inversions identified as different chords | Loses trust in analysis | Detect inversions, explain voicing |
| Single notes called "chords" | Seems unsophisticated | Distinguish single note, interval, chord, cluster |
| Text stutters during MIDI playback | Feels laggy, broken | Non-blocking MIDI output |
| No response after "I'll play..." | Dead air, confusion | Complete tool_use → tool_result → response cycle |
| Repeated responses to sustained chords | Annoying, seems broken | Check active_notes, not just event buffer |

## "Looks Done But Isn't" Checklist

- [ ] **Tool use implementation:** Tool definitions added AND all stream event types handled (ContentBlockStart, InputJsonDelta, ContentBlockStop) AND tool_result sent back to API AND stop_reason checked
- [ ] **MIDI output:** Output works in isolation AND doesn't block streaming AND no feedback loop with input AND error handling for port unavailable
- [ ] **Chord recognition:** Identifies triads AND inversions detected AND single notes handled separately AND enharmonic spelling addressed
- [ ] **Multi-turn conversation:** Tool results sent back as user message AND conversation continues after tool use AND history accumulated correctly AND max_tokens truncation handled
- [ ] **Stream event handling:** TextDelta processed AND InputJsonDelta accumulated AND ContentBlockStop triggers tool execution AND all event types logged for debugging

## Recovery Strategies

| Pitfall | Recovery Cost | Recovery Steps |
|---------|---------------|----------------|
| MIDI feedback loop | MEDIUM | Add source tracking boolean, gate input processing on "not currently outputting" |
| Missing tool events | HIGH | Refactor streaming to handle all event types, add state machine for content blocks |
| No tool_result sent | MEDIUM | Add multi-turn loop, check stop_reason, construct tool_result message |
| Blocking MIDI I/O | LOW | Wrap MIDI calls in spawn_blocking, test streaming smoothness |
| Wrong chord inversions | HIGH | Implement interval-based recognition, test with all inversions |
| Partial JSON truncation | LOW | Add stop_reason check, defensive JSON parsing with fallback |

## Pitfall-to-Phase Mapping

| Pitfall | Prevention Phase | Verification |
|---------|------------------|--------------|
| MIDI feedback loop | MIDI output implementation | Play chord via tool, verify monitor doesn't re-emit event |
| Missing tool events | Tool use streaming | Add tool definition, verify ContentBlockStart/InputJsonDelta logged |
| No tool_result sent | Tool use implementation | Trigger tool use, verify Claude responds AFTER tool execution |
| Blocking MIDI I/O | MIDI output implementation | Stream long response with MIDI playback, verify no stuttering |
| Enharmonic confusion | Chord recognition | Play C# major in A major context, verify spelling makes sense |
| Inversion misidentification | Chord recognition | Play C/E, C/G inversions, verify correct identification |
| Single note as chord | Chord recognition | Play single C, verify identified as note not chord |
| max_tokens truncation | Tool use implementation | Test with max_tokens=100 during tool call, verify graceful handling |

## Sources

**Claude API & Tool Use:**
- [How to implement tool use - Claude API Docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/implement-tool-use)
- [Streaming Messages - Claude API Docs](https://platform.claude.com/docs/en/build-with-claude/streaming)
- [Fine-grained tool streaming - Claude API Docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/fine-grained-tool-streaming)

**MIDI Feedback Prevention:**
- [LoopBe1 - A Free Virtual MIDI Driver](https://www.nerds.de/en/loopbe1.html) (feedback detection mechanisms)
- [Troubleshooting MIDI Feedback Loops – Sequential Technical Support](https://support.sequential.com/hc/en-gb/articles/12826311546642-Troubleshooting-MIDI-Feedback-Loops)

**Async Rust & Blocking I/O:**
- [Bridging with sync code | Tokio](https://tokio.rs/tokio/topics/bridging)
- [The Hidden Bottleneck: Blocking in Async Rust](https://cong-or.xyz/blocking-async-rust)
- [How to Use async Rust Without Blocking the Runtime](https://oneuptime.com/blog/post/2026-01-07-rust-async-without-blocking/view)

**Chord Recognition:**
- [What are Enharmonic Notes & Keys](https://blog.landr.com/enharmonic-notes-keys/)
- [Inversion (music) - Wikipedia](https://en.wikipedia.org/wiki/Inversion_(music))

**claudius Rust SDK:**
- [Claudius — Rust filesystem library // Lib.rs](https://lib.rs/crates/claudius)
- [docs.rs/claudius](https://docs.rs/claudius) (MessageStreamEvent, ContentBlockDelta types)

---
*Pitfalls research for: AI MIDI Playback and Chord Recognition Integration*
*Researched: 2026-02-13*
