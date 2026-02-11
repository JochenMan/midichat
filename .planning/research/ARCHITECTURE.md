# Architecture Research

**Domain:** Real-time MIDI-AI Music Teaching System
**Researched:** 2026-02-11
**Confidence:** MEDIUM-HIGH

## Standard Architecture

### System Overview

```
┌─────────────────────────────────────────────────────────────┐
│                     Application Layer                        │
│  ┌──────────────────────────────────────────────────────┐   │
│  │              Main Orchestrator (Tokio)                │   │
│  │       (spawns and coordinates all actors)             │   │
│  └──┬────────────────┬──────────────────┬────────────────┘   │
│     │                │                  │                    │
├─────┴────────────────┴──────────────────┴────────────────────┤
│                      Actor Layer (Tasks)                     │
├─────────────────────────────────────────────────────────────┤
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐      │
│  │ MIDI Monitor │  │   Terminal   │  │ Conversation │      │
│  │    Actor     │  │   UI Actor   │  │    Manager   │      │
│  │              │  │              │  │    Actor     │      │
│  │ (midir       │  │ (ratatui     │  │ (Claude API  │      │
│  │  callback)   │  │  event loop) │  │  client)     │      │
│  └──────┬───────┘  └──────┬───────┘  └──────┬───────┘      │
│         │                  │                  │              │
├─────────┴──────────────────┴──────────────────┴──────────────┤
│                  Message Passing Layer                       │
│                 (tokio::sync::mpsc channels)                 │
├─────────────────────────────────────────────────────────────┤
│                      State Layer                             │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────┐      │
│  │ Active Notes │  │   Message    │  │  Pause Timer │      │
│  │   Tracker    │  │   History    │  │    State     │      │
│  │ (Arc<Mutex>) │  │ (Vec<Msg>)   │  │  (Instant)   │      │
│  └──────────────┘  └──────────────┘  └──────────────┘      │
└─────────────────────────────────────────────────────────────┘
```

### Component Responsibilities

| Component | Responsibility | Typical Implementation |
|-----------|----------------|------------------------|
| Main Orchestrator | Spawns all actors, owns top-level state, coordinates shutdown | `tokio::main` function with spawned tasks |
| MIDI Monitor Actor | Continuously listens to MIDI input via callback, tracks active notes, detects pause events | `midir` callback + tokio task with mpsc sender |
| Terminal UI Actor | Renders terminal interface, handles user input (keyboard), displays messages | `ratatui` in async event loop with `tokio::select!` |
| Conversation Manager Actor | Sends MIDI events to Claude API, receives responses, manages conversation history | Async task with HTTP client (reqwest/anthropic SDK) |
| Pause Detector | Monitors time since last note-off, triggers "user finished" event | Timer task or integrated into MIDI Monitor |
| Message Router | Routes events between actors based on type | Part of orchestrator or dedicated actor |

## Recommended Project Structure

```
src/
├── main.rs              # Entry point, orchestrator, spawns all actors
├── actors/
│   ├── mod.rs           # Actor module definitions
│   ├── midi_monitor.rs  # MIDI listening actor + handle
│   ├── conversation.rs  # Claude API conversation actor + handle
│   ├── terminal_ui.rs   # TUI rendering actor + handle
│   └── pause_detector.rs # Optional: dedicated pause detection
├── messages/
│   ├── mod.rs           # Message type definitions
│   └── events.rs        # Event enum for inter-actor communication
├── state/
│   ├── mod.rs           # Shared state structures
│   ├── active_notes.rs  # Note tracking state
│   └── conversation.rs  # Conversation history state
├── midi/
│   ├── mod.rs           # MIDI-specific code
│   ├── events.rs        # MusicalEvent types (existing)
│   └── collector.rs     # MIDI collection logic (existing)
└── config.rs            # Configuration (MIDI ports, thresholds)
```

### Structure Rationale

- **actors/**: Separates concurrent components following actor pattern, each with own lifecycle
- **messages/**: Centralizes message types shared between actors, preventing circular dependencies
- **state/**: Shared state structures with explicit synchronization (Arc<Mutex>)
- **midi/**: Domain-specific MIDI logic isolated from architecture concerns

## Architectural Patterns

### Pattern 1: Actor Model with Tokio

**What:** Each major component runs as an independent Tokio task with a handle for communication. Tasks own their internal state and communicate exclusively through message passing.

**When to use:** When you need concurrent, independent components that must coordinate (MIDI monitoring + API calls + UI rendering all happen simultaneously).

**Trade-offs:**
- **Pro:** Clear boundaries, no shared mutable state issues, easy to reason about concurrency
- **Pro:** Natural fit for real-time monitoring + async API calls + interactive UI
- **Con:** Slightly more boilerplate than monolithic approach
- **Con:** Message passing adds minimal overhead (negligible for this use case)

**Example:**
```rust
// In actors/midi_monitor.rs
pub struct MidiMonitorHandle {
    sender: mpsc::Sender<MidiMonitorMessage>,
}

pub enum MidiMonitorMessage {
    GetStatus { respond_to: oneshot::Sender<MidiStatus> },
    Shutdown,
}

impl MidiMonitorHandle {
    pub fn new(config: MidiConfig) -> Self {
        let (sender, receiver) = mpsc::channel(32);

        tokio::spawn(async move {
            run_midi_monitor(receiver, config).await;
        });

        Self { sender }
    }

    pub async fn get_status(&self) -> Result<MidiStatus> {
        let (tx, rx) = oneshot::channel();
        self.sender.send(MidiMonitorMessage::GetStatus { respond_to: tx }).await?;
        rx.await.map_err(|_| anyhow!("Actor dropped"))
    }
}

async fn run_midi_monitor(
    mut receiver: mpsc::Receiver<MidiMonitorMessage>,
    config: MidiConfig,
) {
    let collector = Arc::new(Mutex::new(MidiCollector::new()));
    let _conn = setup_midi_input(config, Arc::clone(&collector));

    while let Some(msg) = receiver.recv().await {
        match msg {
            MidiMonitorMessage::GetStatus { respond_to } => {
                let status = get_current_status(&collector);
                let _ = respond_to.send(status);
            }
            MidiMonitorMessage::Shutdown => break,
        }
    }
}
```

### Pattern 2: Event-Driven Pause Detection

**What:** Use a timeout-based pattern to detect when user has finished playing. Monitor time since last note-off event and trigger "user finished" event after threshold (e.g., 1000-2000ms).

**When to use:** Detecting end of user input in real-time interactive systems.

**Trade-offs:**
- **Pro:** Simple, predictable behavior
- **Pro:** Threshold is tunable for different use cases (strict timing exercises vs casual play)
- **Con:** Fixed threshold may not suit all musical contexts (fast vs slow pieces)
- **Con:** False triggers if user pauses mid-phrase

**Recommended threshold:** 1500ms (based on music pause detection research showing 50-2000ms range, with 1500ms being a reasonable default for interactive teaching)

**Example:**
```rust
// In actors/midi_monitor.rs - integrated pause detection
async fn run_midi_monitor(
    mut receiver: mpsc::Receiver<MidiMonitorMessage>,
    event_sender: mpsc::Sender<SystemEvent>,
    config: MidiConfig,
) {
    let collector = Arc::new(Mutex::new(MidiCollector::new()));
    let mut last_note_off: Option<Instant> = None;
    let pause_threshold = Duration::from_millis(config.pause_threshold_ms);

    let mut check_interval = tokio::time::interval(Duration::from_millis(100));

    loop {
        tokio::select! {
            Some(msg) = receiver.recv() => {
                // Handle actor messages
            }
            _ = check_interval.tick() => {
                // Check for pause
                if let Some(last_off) = last_note_off {
                    if last_off.elapsed() > pause_threshold {
                        // User finished playing
                        let events = extract_musical_events(&collector);
                        event_sender.send(SystemEvent::UserFinishedPlaying(events)).await.ok();
                        last_note_off = None;
                    }
                }

                // Update last_note_off from collector
                let status = get_current_status(&collector);
                if status.has_active_notes {
                    last_note_off = None;
                } else if status.last_note_off_time.is_some() {
                    last_note_off = status.last_note_off_time;
                }
            }
        }
    }
}
```

### Pattern 3: Stateless API with Full History

**What:** Claude Messages API is stateless. Send complete conversation history on every request. Build history locally as a Vec<Message>.

**When to use:** All LLM conversation systems (standard pattern for Claude, OpenAI, etc.).

**Trade-offs:**
- **Pro:** Simple, no server-side state to manage
- **Pro:** Can synthesize or edit history for teaching prompts
- **Con:** Token usage grows with conversation length (use sliding window for very long conversations)
- **Con:** Must manage history client-side

**Example:**
```rust
// In actors/conversation.rs
pub struct ConversationState {
    messages: Vec<Message>,
}

impl ConversationState {
    pub fn add_user_message(&mut self, content: String) {
        self.messages.push(Message {
            role: "user".to_string(),
            content,
        });
    }

    pub fn add_assistant_message(&mut self, content: String) {
        self.messages.push(Message {
            role: "assistant".to_string(),
            content,
        });
    }

    pub async fn send_to_claude(&self, client: &Client) -> Result<String> {
        let response = client.messages.create(MessagesRequest {
            model: "claude-opus-4-6",
            max_tokens: 2048,
            messages: self.messages.clone(), // Full history
        }).await?;

        Ok(response.content[0].text.clone())
    }

    pub fn apply_sliding_window(&mut self, max_turns: usize) {
        // Keep only last N turns (2 messages per turn)
        if self.messages.len() > max_turns * 2 {
            let keep_from = self.messages.len() - (max_turns * 2);
            self.messages.drain(..keep_from);
        }
    }
}
```

### Pattern 4: Async TUI with Event Channels

**What:** Separate UI rendering from business logic using channels. Use `tokio::select!` to handle multiple event sources (keyboard, ticks, system events) without blocking.

**When to use:** Any terminal UI that needs to respond to both user input and external events (API responses, MIDI input).

**Trade-offs:**
- **Pro:** UI remains responsive during long operations (API calls)
- **Pro:** Clean separation of concerns
- **Con:** Slightly more complex than synchronous rendering

**Example:**
```rust
// In actors/terminal_ui.rs
pub enum TerminalEvent {
    KeyPress(KeyEvent),
    SystemMessage(String),
    ConversationUpdate(String),
    Render,
}

async fn run_terminal_ui(
    mut receiver: mpsc::Receiver<TerminalEvent>,
) -> Result<()> {
    let mut terminal = setup_terminal()?;
    let mut app_state = AppState::new();

    let mut render_interval = tokio::time::interval(Duration::from_millis(100));

    loop {
        tokio::select! {
            Some(event) = receiver.recv() => {
                match event {
                    TerminalEvent::KeyPress(key) => {
                        if key.code == KeyCode::Char('q') {
                            break;
                        }
                    }
                    TerminalEvent::SystemMessage(msg) => {
                        app_state.add_system_message(msg);
                    }
                    TerminalEvent::ConversationUpdate(msg) => {
                        app_state.add_conversation_message(msg);
                    }
                    TerminalEvent::Render => {
                        terminal.draw(|f| render_ui(f, &app_state))?;
                    }
                }
            }
            _ = render_interval.tick() => {
                terminal.draw(|f| render_ui(f, &app_state))?;
            }
        }
    }

    Ok(())
}
```

### Pattern 5: Message Bus for Inter-Actor Communication

**What:** Define a central SystemEvent enum that all actors can produce/consume. Route events through a message bus pattern.

**When to use:** When multiple actors need to know about the same events.

**Trade-offs:**
- **Pro:** Decouples actors (MIDI monitor doesn't know about conversation manager)
- **Pro:** Easy to add new event listeners
- **Con:** Can become complex if event types proliferate

**Example:**
```rust
// In messages/events.rs
pub enum SystemEvent {
    UserFinishedPlaying(Vec<MusicalEvent>),
    ClaudeResponse { text: String, midi: Option<Vec<MusicalEvent>> },
    Error(String),
    Shutdown,
}

// In main.rs orchestrator
#[tokio::main]
async fn main() -> Result<()> {
    let (event_tx, mut event_rx) = mpsc::channel(100);

    // Spawn actors
    let midi_handle = MidiMonitorHandle::new(config.midi, event_tx.clone());
    let conversation_handle = ConversationHandle::new(event_tx.clone());
    let terminal_handle = TerminalHandle::new();

    // Event routing loop
    while let Some(event) = event_rx.recv().await {
        match event {
            SystemEvent::UserFinishedPlaying(events) => {
                // Route to conversation manager
                conversation_handle.send_events(events).await?;
            }
            SystemEvent::ClaudeResponse { text, midi } => {
                // Route to terminal for display
                terminal_handle.display_message(text).await?;

                // Route to MIDI output if present
                if let Some(midi_events) = midi {
                    midi_handle.play_events(midi_events).await?;
                }
            }
            SystemEvent::Error(e) => {
                terminal_handle.display_error(e).await?;
            }
            SystemEvent::Shutdown => break,
        }
    }

    Ok(())
}
```

## Data Flow

### Complete Lesson Loop Flow

```
User plays MIDI keyboard
    ↓
[MIDI Monitor Actor]
    - Receives MIDI events via midir callback
    - Tracks active notes (note-on/note-off)
    - Updates last_note_off_time
    ↓
[Pause Detector] (timer in MIDI Monitor)
    - Monitors elapsed time since last note-off
    - Threshold exceeded (e.g., 1500ms)
    ↓
SystemEvent::UserFinishedPlaying(events)
    ↓
[Event Router in Main]
    ↓
[Conversation Manager Actor]
    - Formats events as JSON
    - Adds to message history as user message
    - Calls Claude API with full history
    ↓
[Claude API] (external)
    ↓
Response with text + optional MIDI events
    ↓
SystemEvent::ClaudeResponse { text, midi }
    ↓
[Event Router in Main]
    ↓ (text)        ↓ (midi if present)
[Terminal UI]   [MIDI Output]
    - Display       - Play back
    ↓
User sees feedback, plays response → loop repeats
```

### State Management Flow

```
┌──────────────────────────────────────────────────┐
│            Shared State (Arc<Mutex>)             │
├──────────────────────────────────────────────────┤
│  ActiveNotes: HashMap<u8, Instant>               │
│  - Written by: MIDI callback                     │
│  - Read by: Pause detector, event extraction     │
├──────────────────────────────────────────────────┤
│  ConversationHistory: Vec<Message>               │
│  - Written by: Conversation manager              │
│  - Read by: Claude API calls                     │
├──────────────────────────────────────────────────┤
│  LastNoteOffTime: Option<Instant>                │
│  - Written by: MIDI monitor                      │
│  - Read by: Pause detector                       │
└──────────────────────────────────────────────────┘
```

### Key Data Flows

1. **MIDI Input → Pause Detection:** MIDI callback writes to shared collector → pause detector reads periodically → emits UserFinishedPlaying event
2. **User Input → Claude Response:** Event contains musical events → conversation manager formats as message → API call → response event
3. **Claude Response → Output:** Response parsed into text + optional MIDI → text to terminal, MIDI to output
4. **User Commands → System:** Terminal captures keyboard → routes through event system → triggers shutdown, config changes, etc.

## MCP Compatibility Decision

**Recommendation:** Remove MCP server, use direct Claude API

**Rationale:**
- MCP is designed for tools that LLM *calls* (passive, pull model)
- This system needs the app to *drive* the conversation (active, push model)
- The app detects when user finishes, then sends to Claude
- Keeping MCP adds complexity without benefit

**Migration path:**
- Remove `rmcp` dependency and MCP server infrastructure
- Add `reqwest` or `anthropic` SDK for direct API calls
- Keep `MusicalEvent` types (already well-designed)
- Convert `play_events` tool into a direct function called when Claude response contains MIDI

## Anti-Patterns to Avoid

### Anti-Pattern 1: Blocking MIDI Callback

**What people do:** Process events directly in the midir callback (parse, analyze, make decisions)

**Why it's wrong:** MIDI callbacks must return quickly to avoid dropping events. Real-time audio/MIDI systems have strict latency requirements.

**Do this instead:** Callback only appends to a lock-free queue or sends through a channel. Processing happens in a separate task.

```rust
// BAD
fn midi_callback(timestamp: u64, message: &[u8], state: &mut State) {
    let event = parse_midi(message); // Takes time
    let analysis = analyze_event(&event); // Even more time
    state.process(analysis); // Could block on mutex
}

// GOOD
fn midi_callback(timestamp: u64, message: &[u8], collector: &mut Arc<Mutex<Collector>>) {
    collector.lock().unwrap().messages.push((Instant::now(), message.to_vec()));
    // Return immediately
}
```

### Anti-Pattern 2: Shared Mutable State Without Coordination

**What people do:** Access shared state from multiple actors without proper synchronization or message passing

**Why it's wrong:** Data races, inconsistent state, hard-to-debug concurrency issues

**Do this instead:** Either use message passing exclusively OR use Arc<Mutex> with minimal critical sections

```rust
// BAD
static mut CONVERSATION_HISTORY: Vec<Message> = Vec::new();

// GOOD - Option 1: Message passing
actor.send(AddMessage(msg)).await;

// GOOD - Option 2: Synchronized access
let history = Arc::new(Mutex::new(Vec::new()));
// In actor
{
    let mut h = history.lock().unwrap();
    h.push(msg);
} // Lock released
```

### Anti-Pattern 3: Unbounded Message Channels

**What people do:** Use `mpsc::unbounded_channel()` everywhere

**Why it's wrong:** If producer is faster than consumer, memory grows without limit. In real-time MIDI, this can cause OOM.

**Do this instead:** Use bounded channels with appropriate buffer sizes. Handle send failures gracefully.

```rust
// BAD
let (tx, rx) = mpsc::unbounded_channel();

// GOOD
let (tx, rx) = mpsc::channel(100); // Buffer up to 100 messages

// Handle send failure
match tx.try_send(msg) {
    Ok(_) => {},
    Err(TrySendError::Full(_)) => {
        // Log warning, drop oldest, or apply backpressure
    }
    Err(TrySendError::Closed(_)) => {
        // Actor shut down
    }
}
```

### Anti-Pattern 4: Ignoring Claude API Token Limits

**What people do:** Append to conversation history indefinitely

**Why it's wrong:** Eventually hits token limit (200K for Claude Opus 4.6, but still finite). Request fails or costs spike.

**Do this instead:** Implement sliding window or conversation summarization

```rust
// BAD
fn add_message(&mut self, msg: Message) {
    self.history.push(msg); // Forever
}

// GOOD
fn add_message(&mut self, msg: Message) {
    self.history.push(msg);

    // Keep only last 20 turns (40 messages)
    if self.history.len() > 40 {
        self.history.drain(..20);
    }
}
```

### Anti-Pattern 5: Tight Coupling Between UI and Business Logic

**What people do:** Make Claude API calls directly from terminal rendering code

**Why it's wrong:** UI blocks during API calls, can't show loading indicators, hard to test

**Do this instead:** Use actor pattern to separate UI rendering from API calls. Send events to trigger actions.

```rust
// BAD
fn render_ui(terminal: &mut Terminal, state: &mut AppState) {
    terminal.draw(|f| {
        // Render widgets
        if state.needs_claude_response {
            let response = call_claude_api().await; // BLOCKS UI
            state.add_response(response);
        }
    });
}

// GOOD
// In UI actor
if key.code == KeyCode::Enter {
    event_sender.send(SystemEvent::RequestClaudeResponse).await;
}

// API call happens in conversation actor, UI stays responsive
```

## Scaling Considerations

This is a single-user desktop application. Traditional scaling concerns (horizontal scaling, load balancing) don't apply.

| Scale | Architecture Adjustments |
|-------|--------------------------|
| Single user (current) | Actor pattern with tokio is appropriate. No special considerations. |
| Multiple concurrent lessons | Not applicable - one lesson at a time per app instance |
| Long conversations (100+ turns) | Implement sliding window in conversation manager (keep last 40 messages) |

### Scaling Priorities

1. **First bottleneck:** Conversation token usage (around 50+ turns)
   - **Fix:** Implement sliding window, keeping last 20 turns
   - **Alternative:** Add conversation summarization for context preservation

2. **Second bottleneck:** MIDI event buffer overflow during very fast playing
   - **Fix:** Use bounded channels with larger buffer (500-1000 events)
   - **Monitoring:** Log when buffer approaches full

## Integration Points

### External Services

| Service | Integration Pattern | Notes |
|---------|---------------------|-------|
| Claude API | HTTP REST via reqwest or anthropic SDK | Requires API key in env/config. Rate limits: 4000 RPM for Opus 4.6. Handle rate limit errors (429) with exponential backoff. |
| MIDI Input Device | midir callback registration | Configured via config.toml. Must handle device disconnection gracefully. |
| MIDI Output Device | midir connection | Configured via config.toml. Must handle device disconnection gracefully. |

### Internal Boundaries

| Boundary | Communication | Notes |
|----------|---------------|-------|
| MIDI Monitor ↔ Main Orchestrator | mpsc channel (SystemEvent) | Unidirectional: Monitor emits events only |
| Conversation Manager ↔ Main Orchestrator | mpsc channel (bidirectional) | Commands in, responses out |
| Terminal UI ↔ Main Orchestrator | mpsc channel (bidirectional) | Display commands in, user actions out |
| MIDI Monitor ↔ Pause Detector | Shared state (Arc<Mutex<LastNoteOff>>) | Pause detector may be embedded in Monitor |
| Conversation Manager ↔ Claude API | Direct HTTP calls | Async, handles errors and retries |

## Build Order Implications

Based on component dependencies, recommended build order:

### Phase 1: Foundation
1. Define SystemEvent enum and message types (no dependencies)
2. Extract and refine MusicalEvent types (already exist, just organize)
3. Create actor handle pattern boilerplate (generic, reusable)

### Phase 2: Core Actors (can be parallel)
1. MIDI Monitor Actor
   - Depends on: MusicalEvent types, SystemEvent
   - Delivers: Event stream on user pause
2. Conversation Manager Actor
   - Depends on: SystemEvent, MusicalEvent types
   - Delivers: Claude API integration
3. Terminal UI Actor
   - Depends on: SystemEvent
   - Delivers: Display capability

### Phase 3: Integration
1. Main orchestrator that spawns all actors
   - Depends on: All actors
   - Delivers: Event routing logic
2. Pause detection integration
   - Depends on: MIDI Monitor
   - Delivers: UserFinishedPlaying events

### Phase 4: Polish
1. Error handling and graceful shutdown
2. Configuration management (thresholds, API keys)
3. MIDI playback for Claude responses

**Critical path:** SystemEvent → MIDI Monitor → Pause Detection → Conversation Manager → Terminal UI → Orchestrator

**Parallelizable:** MIDI Monitor, Conversation Manager, Terminal UI can be built simultaneously after SystemEvent is defined.

## Sources

### High Confidence (Official Documentation)
- [Actors with Tokio - Alice Ryhl](https://ryhl.io/blog/actors-with-tokio/)
- [Async Template Structure - Ratatui](https://ratatui.github.io/async-template/02-structure.html)
- [Claude Messages API Examples](https://platform.claude.com/docs/en/api/messages-examples)
- [Tokio MPSC Documentation](https://docs.rs/tokio/latest/tokio/sync/mpsc/index.html)

### Medium Confidence (Technical Articles & Research)
- [Building Actor Model in Rust using Tokio](https://medium.com/@p4524888/leveraging-rusts-tokio-library-for-asynchronous-actor-model-cf6d477afb19)
- [Mastering Tokio: Building mpsc Channels](https://medium.com/@CodeWithPurpose/mastering-tokio-building-mpsc-channels-for-maximum-throughput-afb15ca64260)
- [Async Ratatui GitHub](https://github.com/d-holguin/async-ratatui)
- [TUI Chat with Ratatui and Tokio](https://github.com/nonscalar/tuichat)
- [LLM Context Management Guide](https://eval.16x.engineer/blog/llm-context-management-guide)
- [Conversation State Management Approaches](https://medium.com/@dlaytonj2/conversation-state-management-three-approaches-63591aaebf95)

### Domain Research (Pause Detection)
- [Max Cookbook - Audio Event Detection](https://music.arts.uci.edu/dobrian/maxcookbook/detect-when-audio-event-occurs)
- [Rhasspy Silence Detection](https://github.com/rhasspy/rhasspy-silence)

### Technology Ecosystem
- [midir - Cross-platform MIDI](https://github.com/Boddlnagg/midir)
- [Tokio Official Site](https://tokio.rs/)
- [Ratatui Official Site](https://ratatui.rs/)

---
*Architecture research for: MidiChat - Real-time MIDI-AI Music Teaching System*
*Researched: 2026-02-11*
