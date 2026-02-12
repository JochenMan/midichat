# Phase 2: MIDI Monitoring & Pause Detection - Research

**Researched:** 2026-02-12
**Domain:** Real-time MIDI input monitoring with async Rust actor integration
**Confidence:** HIGH

## Summary

Phase 2 implements continuous MIDI monitoring with automatic pause detection, bridging the existing synchronous MIDI callback system (midir) with the Tokio async actor architecture established in Phase 1. The core technical challenge is safely communicating from midir's blocking callback thread to async actors without violating real-time safety constraints or introducing feedback loops.

The existing codebase already contains proven MIDI I/O logic (`src/midi.rs`) including callback setup, event collection, note tracking, and chord collapsing. This phase creates a dedicated MIDI Monitor actor that wraps this existing code, adds pause detection (1500ms threshold), and emits `SystemEvent::UserFinishedPlaying` when the user stops playing.

**Primary recommendation:** Use `tokio::sync::mpsc::unbounded_channel` for callback-to-actor communication. The unbounded channel is the standard pattern for sync-to-async bridging when producers (MIDI callbacks) cannot tolerate blocking. The existing `Arc<Mutex<MidiCollector>>` pattern is acceptable for prototype but should be noted as suboptimal for production (mutexes can block real-time threads).

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| midir | 0.10.3 | Cross-platform MIDI I/O with callbacks | Industry standard for Rust MIDI, already integrated, proven in codebase |
| tokio | 1.46 | Async runtime for actor system | Already used, provides mpsc channels and spawn for actors |
| tokio::sync::mpsc | (tokio 1.46) | Message passing between actors | Standard Tokio channel for async communication |
| std::time::Instant | (stdlib) | Timestamp tracking for pause detection | Zero-cost monotonic time source, already used in existing MIDI code |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| tokio::time::interval | (tokio 1.46) | Periodic pause checking | Every tick (e.g., 100ms) to detect if 1500ms elapsed since last note-off |
| Arc<Mutex<T>> | (stdlib) | Callback state sharing | Already used in existing code, acceptable for MVP (not lock-free optimal) |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Arc<Mutex<MidiCollector>> | ringbuf or rtrb (lock-free SPSC) | Lock-free improves real-time safety but adds complexity; Mutex acceptable for v1 |
| unbounded_channel | bounded channel with try_send | Bounded safer for memory but can drop events if full; MIDI callbacks cannot block |
| tokio::time::interval | async loop with sleep | Interval is more idiomatic and precise for periodic tasks |

**Installation:**
```bash
# Already in Cargo.toml from Phase 1:
tokio = { version = "1.46", features = ["full"] }
midir = "0.10.3"
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── actors/
│   ├── mod.rs           # Actor module declarations
│   ├── terminal_ui.rs   # Existing UI actor (Phase 1)
│   └── midi_monitor.rs  # NEW: MIDI monitoring actor (this phase)
├── midi.rs              # Existing MIDI I/O logic (preserve, reuse)
├── events.rs            # SystemEvent enum (add UserPlaying variant if needed)
├── types.rs             # MusicalEvent, ActiveNotes (existing)
├── config.rs            # Config loading (existing)
└── main.rs              # Orchestrator (spawn MIDI actor in Phase 2)
```

### Pattern 1: Callback-to-Actor Bridge via Unbounded Channel
**What:** MIDI callback writes to unbounded channel, actor reads from receiver in async loop.

**When to use:** Bridging synchronous callbacks (midir) with async actors (Tokio).

**Example:**
```rust
// Source: Tokio official docs + midir pattern
use tokio::sync::mpsc;
use midir::{MidiInput, MidiInputConnection, Ignore};

pub async fn run_midi_monitor(
    event_tx: mpsc::Sender<SystemEvent>,
    shutdown: CancellationToken,
) -> Result<()> {
    // Create unbounded channel for callback communication
    let (midi_tx, mut midi_rx) = mpsc::unbounded_channel::<(Instant, Vec<u8>)>();

    // Spawn blocking thread for midir connection
    let midi_tx_clone = midi_tx.clone();
    let _midi_conn = tokio::task::spawn_blocking(move || {
        let mut midi_in = MidiInput::new("midichat-monitor")?;
        midi_in.ignore(Ignore::None);

        let port = get_midi_input_port(&midi_in);
        let conn = midi_in.connect(
            &port,
            "midichat-input",
            move |_stamp, msg, _state| {
                // Callback: non-blocking send to unbounded channel
                let _ = midi_tx_clone.send((Instant::now(), msg.to_vec()));
            },
            (),
        )?;

        // Keep connection alive
        Ok::<_, anyhow::Error>(conn)
    }).await??;

    // Actor loop: process MIDI messages and detect pauses
    let mut pause_timer = tokio::time::interval(Duration::from_millis(100));
    let mut last_note_off: Option<Instant> = None;
    let mut active_notes = ActiveNotes { notes: HashMap::new() };
    let mut events_buffer = Vec::new();

    loop {
        tokio::select! {
            Some((timestamp, msg)) = midi_rx.recv() => {
                // Process MIDI message, track active notes
                process_midi_message(&msg, timestamp, &mut active_notes, &mut last_note_off, &mut events_buffer);
            }

            _ = pause_timer.tick() => {
                // Check if 1500ms elapsed since last note-off
                if let Some(t_off) = last_note_off {
                    if t_off.elapsed() >= Duration::from_millis(1500) {
                        // User finished playing
                        if !events_buffer.is_empty() {
                            let collapsed = collapse_between_rests(&events_buffer);
                            event_tx.send(SystemEvent::UserFinishedPlaying {
                                events: collapsed,
                            }).await?;
                            events_buffer.clear();
                        }
                        last_note_off = None;
                    }
                }
            }

            _ = shutdown.cancelled() => break,
        }
    }

    Ok(())
}
```

### Pattern 2: Reusing Existing MIDI Logic
**What:** Existing `src/midi.rs` contains proven callback setup, event collection, note tracking, and collapsing logic. Don't rewrite it.

**When to use:** Always. The MIDI domain logic is working; wrap it in an actor shell.

**Example:**
```rust
// In src/actors/midi_monitor.rs:
use crate::midi::{setup_midi_collector, fetch_musical_events, collapse_between_rests};
use crate::types::{MusicalEvent, ActiveNotes};

// Reuse existing functions:
// - setup_midi_collector() -> (SharedCollector, MidiInputConnection)
// - fetch_musical_events(collector, active_notes, last_note_off_time) -> Vec<MusicalEvent>
// - collapse_between_rests(events) -> Vec<MusicalEvent>
```

### Pattern 3: Pause Detection Timer
**What:** Periodic check (every 100ms) to see if `last_note_off.elapsed() >= 1500ms`.

**When to use:** Detecting silence/pauses without busy-waiting.

**Example:**
```rust
// Source: Verified pattern from tokio::time::interval docs
let mut pause_timer = tokio::time::interval(Duration::from_millis(100));

loop {
    tokio::select! {
        _ = pause_timer.tick() => {
            if let Some(t_off) = last_note_off_time {
                if t_off.elapsed() >= Duration::from_millis(1500) {
                    // Pause detected
                }
            }
        }
    }
}
```

### Pattern 4: Feedback Loop Prevention (Port Filtering)
**What:** Configure MIDI input to ignore messages from the output port to prevent app from hearing its own playback.

**When to use:** Always, when the same device is used for input and output.

**Implementation approaches:**
1. **Simple:** Use separate physical ports for input/output (config.toml already supports this)
2. **Software filtering:** Track sent messages and filter them from input (complex, not needed for v1)
3. **Port-based isolation:** Most MIDI devices support separate in/out virtual ports

**Current status:** `config.toml` already configures separate input_port and output_port. If they're different, no feedback loop. If they're the same physical device, depends on device behavior (many keyboards handle this correctly by default).

### Anti-Patterns to Avoid
- **Don't use bounded channels in MIDI callbacks:** Callbacks cannot block. Use `unbounded_channel` or lock-free structures.
- **Don't rewrite MIDI event processing:** `fetch_musical_events` and `collapse_between_rests` already work. Reuse them.
- **Don't use std::sync::mpsc in async code:** Use `tokio::sync::mpsc` for async/await compatibility.
- **Don't call blocking operations in async tasks:** Wrap midir connection setup in `spawn_blocking`.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| MIDI I/O callbacks | Custom MIDI parser/connection | midir crate | Cross-platform MIDI handling is complex (Win/Mac/Linux APIs differ), midir abstracts it |
| Async/sync bridging channels | Custom lock-free queue | tokio::sync::mpsc::unbounded_channel | Tokio's unbounded channel is optimized, well-tested, integrates with select! |
| Pause detection timing | Manual timestamp comparisons in tight loop | tokio::time::interval + Instant::elapsed() | Efficient, idiomatic, prevents busy-waiting |
| Note tracking state | Custom HashMap wrapper | Existing ActiveNotes struct | Already implemented and proven in `src/midi.rs` |
| Musical event collapsing | Custom note grouping logic | Existing `collapse_between_rests` | Complex logic (handles chords, rests, overlaps) already debugged |

**Key insight:** Real-time MIDI processing has subtle edge cases (note-on with velocity 0 = note-off, simultaneous notes, overlapping durations). The existing code handles these correctly. Reuse it.

## Common Pitfalls

### Pitfall 1: Blocking in MIDI Callbacks
**What goes wrong:** Using a bounded channel with `.send().await` or `.blocking_send()` in the callback can stall the MIDI input thread, causing dropped notes or audio glitches.

**Why it happens:** MIDI callbacks are invoked by a real-time thread managed by the OS audio/MIDI subsystem. Blocking this thread can cause system-wide audio issues.

**How to avoid:**
- Use `tokio::sync::mpsc::unbounded_channel` for callback-to-actor communication
- Or use lock-free structures like `ringbuf::RingBuffer` or `rtrb`
- The existing `Arc<Mutex<MidiCollector>>` is acceptable for v1 but not optimal

**Warning signs:**
- Dropped MIDI notes under load
- Audio crackling when playing fast passages
- System audio glitches

### Pitfall 2: Incorrect Note-Off Detection
**What goes wrong:** Detecting pause only when all notes are off, but missing the case where a user releases notes gradually (e.g., sustains one note while releasing others).

**Why it happens:** `last_note_off_time` should be updated every time the active notes count reaches zero, not on every individual note-off.

**How to avoid:**
```rust
// Existing code does this correctly (see src/midi.rs:97-99):
if active_notes.notes.is_empty() {
    *last_note_off_time = Some(*time);
}
```

**Warning signs:**
- Pause detection triggers mid-phrase when user releases some but not all notes
- False positives during legato playing

### Pitfall 3: Feedback Loops (App Hears Own Output)
**What goes wrong:** If input and output use the same MIDI port, app can receive the notes it just played, creating an infinite loop.

**Why it happens:** Many MIDI interfaces echo output to input by default (MIDI "soft thru" or "local control").

**How to avoid:**
1. Use separate ports for input and output (already supported in `config.toml`)
2. If same device: configure device to disable "local control" or "MIDI echo"
3. Software filtering: track sent notes and filter them from input (complex, not recommended for v1)

**Warning signs:**
- App responds to its own playback as if user played those notes
- Runaway note generation (app plays notes, hears them, plays more notes...)

### Pitfall 4: Race Condition on Shutdown
**What goes wrong:** MIDI connection dropped before actor finishes processing pending messages, causing lost events or panics.

**Why it happens:** `MidiInputConnection` must be kept alive. If the connection is dropped (goes out of scope), callbacks stop immediately.

**How to avoid:**
```rust
// Store connection handle in actor:
let _midi_conn = spawn_blocking(/* setup connection */).await??;

// OR: move connection into select! loop context so it lives until shutdown
loop {
    tokio::select! {
        _ = shutdown.cancelled() => {
            // Connection still alive here
            break;
        }
    }
}
// Connection drops after loop exits
```

**Warning signs:**
- Notes received right before shutdown are not processed
- "connection closed" errors during graceful shutdown

### Pitfall 5: Pause Threshold Too Sensitive
**What goes wrong:** 1500ms threshold triggers during normal musical phrases (e.g., half notes at slow tempos).

**Why it happens:** 1500ms is reasonable for conversational pauses but may be too short for expressive playing.

**How to avoid:**
- Start with 1500ms as specified in requirements
- Make threshold configurable in `config.toml` for future tuning
- Consider user feedback during testing

**Warning signs:**
- Phrase gets cut mid-sentence during slow, expressive playing
- User has to play faster than natural to avoid triggering pause

## Code Examples

Verified patterns from official sources:

### Unbounded Channel from Callback to Async Actor
```rust
// Source: Tokio docs + midir callback pattern
use tokio::sync::mpsc;

// In actor setup:
let (midi_tx, mut midi_rx) = mpsc::unbounded_channel::<(Instant, Vec<u8>)>();

// In callback (runs on midir's thread):
let midi_tx_clone = midi_tx.clone();
let callback = move |_stamp: u64, message: &[u8], _state: &mut ()| {
    // Non-blocking send to unbounded channel
    let _ = midi_tx_clone.send((Instant::now(), message.to_vec()));
};

// In async actor loop:
loop {
    tokio::select! {
        Some((timestamp, msg)) = midi_rx.recv() => {
            // Process message in async context
        }
    }
}
```

### Spawn Blocking for midir Connection Setup
```rust
// Source: Tokio bridging docs + midir setup pattern
use tokio::task::spawn_blocking;

let _midi_conn = spawn_blocking(move || {
    let mut midi_in = MidiInput::new("midichat")?;
    midi_in.ignore(Ignore::None);

    let in_ports = midi_in.ports();
    let in_port = &in_ports[port_index];

    let conn = midi_in.connect(
        in_port,
        "midichat-input",
        callback,
        callback_state,
    )?;

    Ok::<_, anyhow::Error>(conn)
}).await??;
```

### Pause Detection with Interval Timer
```rust
// Source: tokio::time::interval docs
use tokio::time::{interval, Duration};
use std::time::Instant;

let mut pause_timer = interval(Duration::from_millis(100));
let mut last_note_off: Option<Instant> = None;
let pause_threshold = Duration::from_millis(1500);

loop {
    tokio::select! {
        _ = pause_timer.tick() => {
            if let Some(t_off) = last_note_off {
                if t_off.elapsed() >= pause_threshold {
                    // User finished playing, trigger event
                    event_tx.send(SystemEvent::UserFinishedPlaying {
                        events: collected_events.clone(),
                    }).await?;

                    last_note_off = None;
                    collected_events.clear();
                }
            }
        }
    }
}
```

### Reusing Existing MIDI Event Processing
```rust
// Source: Existing src/midi.rs
use crate::midi::{fetch_musical_events, collapse_between_rests};
use crate::types::ActiveNotes;
use std::collections::HashMap;

let mut active_notes = ActiveNotes { notes: HashMap::new() };
let mut last_note_off_time: Option<Instant> = None;

// Periodically drain collected messages and convert to MusicalEvent
let events = fetch_musical_events(
    &collector,
    &mut active_notes,
    &mut last_note_off_time,
);

// Collapse overlapping notes into chords
let collapsed_events = collapse_between_rests(&events);
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Manual threading with std::sync::mpsc | Tokio actors with async/await | ~2020 (Tokio 1.0) | Simpler concurrency, better integration with async ecosystem |
| Custom lock-free queues | tokio::sync::mpsc::unbounded_channel | Tokio 0.2+ | Standard, well-tested, integrates with select! macro |
| Polling MIDI input manually | Callback-based input via midir | Always (midir design) | Event-driven, lower latency, no busy-waiting |
| Arc<Mutex<T>> for callback state | Lock-free ringbuf/rtrb | Ongoing trend | Better real-time safety, but more complex; Mutex acceptable for v1 |

**Deprecated/outdated:**
- **tokio::runtime::Runtime::block_on in callbacks:** Don't mix blocking and async in real-time contexts. Use unbounded channels instead.
- **std::sync::mpsc with async actors:** Use tokio::sync::mpsc for better integration with tokio::select!.

## Open Questions

1. **Should we use lock-free channels (ringbuf/rtrb) instead of Mutex for callback state?**
   - What we know: Mutex can block, violating real-time safety. Lock-free channels are safer.
   - What's unclear: Whether the current `Arc<Mutex<MidiCollector>>` causes practical issues in testing
   - Recommendation: Keep Mutex for v1 (less code change, existing pattern works). Flag for future optimization if latency issues arise. Add comment: "TODO: Replace with ringbuf for true lock-free real-time safety."

2. **How to test pause detection without physical MIDI keyboard?**
   - What we know: MIDI virtual ports exist (midir supports them on Mac/Linux)
   - What's unclear: Testing strategy for CI/automated tests
   - Recommendation: Manual testing with real keyboard for v1. Future: virtual MIDI port + scripted note sequences.

3. **What if user sustains a note for longer than 1500ms (e.g., whole note in slow tempo)?**
   - What we know: Pause detection triggers when `active_notes.is_empty()` and 1500ms elapsed
   - What's unclear: Whether this is desired behavior or a bug
   - Recommendation: This is correct behavior (user is still playing, no pause). Pause only detects when ALL notes released for 1500ms. No action needed.

4. **Should pause threshold be configurable?**
   - What we know: Requirements specify 1500ms
   - What's unclear: Whether users will need adjustment
   - Recommendation: Hardcode 1500ms for v1. Easy to move to `config.toml` later if needed (one-line change).

## Sources

### Primary (HIGH confidence)
- [midir GitHub repository](https://github.com/Boddlnagg/midir) - Library overview and design philosophy
- [midir::MidiInput API docs](https://docs.rs/midir/latest/midir/struct.MidiInput.html) - Callback signatures and thread safety
- [Tokio Channels tutorial](https://tokio.rs/tokio/tutorial/channels) - mpsc channel patterns
- [Tokio Bridging with sync code](https://tokio.rs/tokio/topics/bridging) - Sync-to-async communication patterns
- Existing codebase (`src/midi.rs`, `src/events.rs`, `src/main.rs`) - Proven MIDI logic and actor patterns

### Secondary (MEDIUM confidence)
- [Crossbeam channels and concurrency](https://github.com/crossbeam-rs/crossbeam) - Alternative channel patterns
- [ringbuf lock-free SPSC](https://github.com/agerasev/ringbuf) - Lock-free alternative to Mutex
- [rtrb real-time ring buffer](https://github.com/mgeier/rtrb) - Real-time safe SPSC for audio/MIDI
- [midir Ignore enum docs](https://docs.rs/midir/0.7.0/midir/enum.Ignore.html) - MIDI message filtering options

### Tertiary (LOW confidence)
- [MIDI feedback loop prevention discussions](https://gearspace.com/board/music-computers/1311307-preventing-midi-feedback-loop.html) - General MIDI practices, not Rust-specific
- [Musical phrase boundary research](https://pmc.ncbi.nlm.nih.gov/articles/PMC6871737/) - Academic context for pause thresholds, no specific ms recommendations
- [MIDI specification documentation](http://midi.teragonaudio.com/tech/midispec/noteoff.htm) - Protocol details, not implementation guidance

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - midir, tokio, mpsc are verified in use, existing code proves integration
- Architecture: HIGH - Existing Phase 1 actor pattern established, MIDI reuse confirmed by reading src/midi.rs
- Pitfalls: MEDIUM-HIGH - Blocking callbacks well-documented, feedback loops common knowledge, shutdown races verified in Tokio docs

**Research date:** 2026-02-12
**Valid until:** ~30 days (stable domain: MIDI protocol unchanged, Tokio 1.x stable, midir mature)
