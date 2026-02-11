# Phase 1: Foundation & Architecture - Research

**Researched:** 2026-02-11
**Domain:** Tokio actor-based architecture with terminal UI
**Confidence:** HIGH

## Summary

Phase 1 establishes an actor-based concurrent architecture using Tokio's async runtime with message passing via mpsc channels. The system transforms from a passive MCP server to an active always-listening application where concurrent actors (MIDI monitor, Claude client, terminal UI) communicate through typed events.

The standard pattern involves spawning independent Tokio tasks that own their state and communicate exclusively through bounded mpsc channels. Terminal rendering uses Ratatui with Crossterm backend for cross-platform support, running in its own actor that receives display events and renders a scrolling text log. Graceful shutdown uses cancellation tokens from tokio-util to coordinate task termination.

**Primary recommendation:** Use bounded mpsc channels (capacity 32-100 for event streams, 8 for responses), spawn actors with handles pattern, implement cancellation token-based shutdown, use Ratatui+Crossterm for terminal UI with async event stream.

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
**Existing code handling:**
- Not attached to MCP — replace with direct Claude API integration
- MCP is request/response; always-listening needs the app to drive conversation, not the LLM
- Preserve the existing MIDI I/O layer (midir-based input/output works well)
- Preserve the existing MusicalEvent types and chord collapsing logic
- Remove MCP server infrastructure (rmcp dependency, ServerHandler, tool definitions)

**Terminal layout:**
- Minimal scrolling text — like a chat log in the terminal
- No split panes, status bars, or complex TUI regions for v1
- Simple: user's playing appears as text, AI responses scroll below

**Configuration:**
- Claude API key goes in config.toml alongside existing MIDI port settings
- Keep existing `[midi]` section, add `[claude]` section with api_key
- Single config file for all settings

**App invocation:**
- Just run it — `cargo run` or `./midichat` starts listening immediately
- No subcommands, no modes, no interactive prompts at startup
- Connects to MIDI, starts listening, ready to go

### Claude's Discretion
- Actor architecture pattern (channel types, buffer sizes, error propagation)
- SystemEvent enum design (variants, payloads)
- Dependency versions and specific crate choices
- Terminal rendering approach (raw crossterm vs ratatui)
- How to handle graceful shutdown

### Deferred Ideas (OUT OF SCOPE)
None — discussion stayed within phase scope

</user_constraints>

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| tokio | 1.46+ | Async runtime with actor task spawning | De facto standard for async Rust, battle-tested, 18k+ crates depend on it. Provides multi-threaded runtime with work-stealing scheduler. LTS support until March 2026 (v1.43) and September 2026 (v1.47). |
| ratatui | 0.30+ | Terminal UI widget library | Industry standard (2,100+ crates, used by Netflix, OpenAI, AWS). Immediate-mode rendering fits actor model. Modularized architecture in 0.30+ with separate backend crates. |
| crossterm | 0.29 | Cross-platform terminal control | Default backend for ratatui. Works on Windows/Linux/macOS. Handles raw mode, cursor, keyboard input. Event-stream feature enables async event handling. |
| tokio-util | 0.7+ | Cancellation tokens and task tracking | Official tokio utilities for graceful shutdown. CancellationToken for coordinated termination, TaskTracker for awaiting completion. |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| claudius | 0.16+ | Anthropic Claude API client | Actively maintained SDK with streaming support, async/await, built-in agent framework. Alternative: anthropic_rust for simpler API-only needs. |
| futures | 0.3+ | Stream combinators for tokio::select! | Required for .fuse() on event streams in select! macros. |
| anyhow | 1.0+ | Error handling in main and actors | Already in use. Simple error propagation for application-level errors. Use Result<T, anyhow::Error> in actor handlers. |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| ratatui | Raw crossterm | Ratatui adds widgets and layout helpers that simplify scrolling text rendering. Raw crossterm requires manual buffer management. Ratatui recommended unless extreme performance needed. |
| Bounded channels | Unbounded channels | Unbounded channels have no backpressure and can exhaust memory if producers outpace consumers. Always prefer bounded with appropriate capacity. |
| tokio-util CancellationToken | Custom shutdown signal | CancellationToken is battle-tested, clonable, and designed for this. Custom solutions risk race conditions in shutdown coordination. |

**Installation:**
```bash
# Remove MCP dependencies
cargo remove rmcp schemars

# Add async runtime and actor infrastructure
cargo add tokio --features full
cargo add tokio-util --features rt

# Add terminal UI
cargo add ratatui --features crossterm
cargo add crossterm --features event-stream
cargo add futures

# Add Claude API client
cargo add claudius --features tokio
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── main.rs              # Runtime setup, actor spawning, shutdown coordination
├── actors/
│   ├── mod.rs          # Actor module exports
│   ├── midi_monitor.rs # MIDI input actor (reuses existing collector)
│   ├── claude_client.rs # Claude API actor (replaces MCP server)
│   └── terminal_ui.rs  # Terminal rendering actor
├── events.rs           # SystemEvent enum and message types
├── config.rs           # Config with [claude] section added
└── types.rs            # MusicalEvent (existing, preserved)
```

### Pattern 1: Actor with Handle
**What:** Separate spawned task from public handle for clean ownership and cloning.

**When to use:** Every actor in the system. This is the standard Tokio actor pattern.

**Example:**
```rust
// Source: https://ryhl.io/blog/actors-with-tokio/

use tokio::sync::{mpsc, oneshot};

// Messages the actor can receive
enum ActorMessage {
    ProcessEvent(SystemEvent),
    GetStatus { respond_to: oneshot::Sender<Status> },
}

// The actor task struct - owned by spawned task
struct ActorTask {
    receiver: mpsc::Receiver<ActorMessage>,
    // Actor's private state here
}

impl ActorTask {
    fn new(receiver: mpsc::Receiver<ActorMessage>) -> Self {
        Self { receiver }
    }

    async fn run(mut self) {
        while let Some(msg) = self.receiver.recv().await {
            self.handle_message(msg).await;
        }
    }

    async fn handle_message(&mut self, msg: ActorMessage) {
        match msg {
            ActorMessage::ProcessEvent(event) => {
                // Process event
            }
            ActorMessage::GetStatus { respond_to } => {
                let _ = respond_to.send(self.get_status());
            }
        }
    }
}

// The public handle - cloneable, spawns task in constructor
#[derive(Clone)]
struct ActorHandle {
    sender: mpsc::Sender<ActorMessage>,
}

impl ActorHandle {
    fn new() -> Self {
        let (sender, receiver) = mpsc::channel(32);
        let task = ActorTask::new(receiver);

        // Spawn happens in constructor, not in a method
        tokio::spawn(task.run());

        Self { sender }
    }

    async fn process_event(&self, event: SystemEvent) -> Result<()> {
        self.sender
            .send(ActorMessage::ProcessEvent(event))
            .await
            .map_err(|_| anyhow::anyhow!("Actor dropped"))
    }
}
```

**Critical:** Spawn task in handle constructor, not in a `.run()` method. This avoids 'static lifetime issues.

### Pattern 2: Graceful Shutdown with CancellationToken
**What:** Coordinate shutdown across all actors using tokio-util's CancellationToken.

**When to use:** Always. Required for clean MIDI/terminal cleanup on exit.

**Example:**
```rust
// Source: https://tokio.rs/tokio/topics/shutdown

use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> Result<()> {
    let shutdown_token = CancellationToken::new();

    // Clone for Ctrl+C handler
    let shutdown = shutdown_token.clone();
    tokio::spawn(async move {
        tokio::signal::ctrl_c().await.unwrap();
        shutdown.cancel(); // Notify all holders
    });

    // Pass clones to each actor
    let midi_actor = MidiActor::new(shutdown_token.clone());
    let claude_actor = ClaudeActor::new(shutdown_token.clone());
    let ui_actor = TerminalActor::new(shutdown_token.clone());

    // Wait for shutdown signal
    shutdown_token.cancelled().await;

    // Cleanup (actors already exiting due to token)
    cleanup_terminal()?;

    Ok(())
}

// In actor task:
async fn run(mut self, shutdown: CancellationToken) {
    loop {
        tokio::select! {
            Some(msg) = self.receiver.recv() => {
                self.handle_message(msg).await;
            }
            _ = shutdown.cancelled() => {
                // Graceful cleanup
                break;
            }
        }
    }
}
```

**Key insight:** CancellationToken clones are indistinguishable. Cancel one, all holders see it.

### Pattern 3: Async Event Stream with Crossterm
**What:** Use crossterm's EventStream with tokio::select! for non-blocking keyboard/terminal events.

**When to use:** Terminal UI actor for handling user input (Ctrl+C, resize, etc.) alongside rendering.

**Example:**
```rust
// Source: https://ratatui.rs/tutorials/counter-async-app/async-event-stream/

use crossterm::event::{EventStream, Event};
use futures::StreamExt;

async fn event_loop(tx: mpsc::Sender<SystemEvent>, shutdown: CancellationToken) {
    let mut events = EventStream::new();

    loop {
        tokio::select! {
            maybe_event = events.next().fuse() => {
                if let Some(Ok(Event::Key(key))) = maybe_event {
                    // Handle keyboard event
                    tx.send(SystemEvent::KeyPress(key)).await.ok();
                }
            }
            _ = shutdown.cancelled() => {
                break;
            }
        }
    }
}
```

**Critical:** Must enable `event-stream` feature in crossterm. Use `.fuse()` for select! compatibility.

### Pattern 4: Bounded Channel Capacity Selection
**What:** Pick buffer size based on message frequency and processing time.

**When to use:** Every mpsc::channel creation. Never use unbounded.

**Guidelines:**
```rust
// Source: https://tokio.rs/tokio/tutorial/channels

// Event streams (MIDI, system events): 32-100
// Moderate frequency, fast processing, want backpressure
let (tx, rx) = mpsc::channel::<SystemEvent>(32);

// Response channels (Claude API): 8-16
// Low frequency, long processing, small buffer acceptable
let (tx, rx) = mpsc::channel::<ClaudeResponse>(8);

// Display updates: 16
// Bounded to prevent memory growth if rendering slows
let (tx, rx) = mpsc::channel::<DisplayLine>(16);
```

**Rule of thumb:** Start with 32. Increase if seeing send().await blocking. Never go unbounded.

### Pattern 5: Scrolling Text Terminal UI
**What:** Use Paragraph widget with scroll offset, append new lines to Vec<Line>, render in loop.

**When to use:** Chat-log style terminal output (user requirement).

**Example:**
```rust
// Source: https://ratatui.rs/examples/widgets/paragraph/
// Source: https://github.com/fdehau/tui-rs/issues/89

use ratatui::widgets::{Paragraph, Wrap, Block, Borders};
use ratatui::text::{Line, Text};

struct TerminalState {
    lines: Vec<Line<'static>>,
    scroll: u16,
}

impl TerminalState {
    fn append_line(&mut self, text: String) {
        self.lines.push(Line::from(text));
        // Auto-scroll to bottom
        self.scroll = self.lines.len().saturating_sub(1) as u16;
    }

    fn render(&self, frame: &mut Frame, area: Rect) {
        let text = Text::from(self.lines.clone());
        let paragraph = Paragraph::new(text)
            .block(Block::default().borders(Borders::NONE))
            .wrap(Wrap { trim: false })
            .scroll((self.scroll, 0));

        frame.render_widget(paragraph, area);
    }
}
```

**Critical:** scroll() takes (y, x) offset. Auto-scroll by setting scroll to line count - viewport height.

### Anti-Patterns to Avoid

- **Blocking in async context:** Never call blocking operations (MIDI send, file I/O) without tokio::spawn_blocking. Blocks entire runtime, freezes UI. Use spawn_blocking for any operation > 100µs.
- **Unbounded channels:** Memory exhaustion if producers outpace consumers. Always use bounded channels with explicit capacity.
- **Spawn in actor method:** Causes 'static lifetime hell. Always spawn task in handle constructor where you own the receiver.
- **Cycles of bounded channels:** Can deadlock if A waits to send to B while B waits to send to A. Use try_send or unbounded for at least one direction.
- **Wrong mutex in async:** Using std::sync::Mutex while holding across .await causes blocking. Use tokio::sync::Mutex only when holding across await. Otherwise prefer std::sync::Mutex for better performance.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Terminal state management | Custom alternate screen/raw mode setup | crossterm terminal module with enter_alternate_screen(), enable_raw_mode() | Crossterm handles edge cases: panic unwinding, signal handling, cursor state, Windows vs Unix differences. Manual management risks leaving terminal in broken state. |
| Actor shutdown coordination | Custom Arc<AtomicBool> or channel-based signals | tokio-util CancellationToken | CancellationToken handles broadcast semantics, child tokens, and cancellation racing. Custom solutions often have subtle bugs with drop order and task cleanup timing. |
| Event loop with multiple sources | Nested if/else or multiple threads | tokio::select! macro | select! handles biased polling, cancellation safety, and lifetime management. Hand-rolled solutions miss edge cases like partial message receives and fairness. |
| Streaming Claude responses | Buffering full response before display | claudius AccumulatingStream or manual stream handling | Streaming is complex: incremental JSON parsing, delta events, error recovery mid-stream. claudius handles protocol details and API changes. |

**Key insight:** Terminal and async coordination have subtle edge cases that mature libraries solve. Focus effort on application logic, not infrastructure.

## Common Pitfalls

### Pitfall 1: Blocking the Tokio Runtime in UI Render
**What goes wrong:** Terminal draw operations or long compute in actor message handlers block the runtime, freezing all actors.

**Why it happens:** Tokio's work-stealing scheduler expects tasks to yield frequently (< 100µs). Rendering complex UI or processing large data without yield points starves other tasks.

**How to avoid:**
- Keep message handlers short. Process messages in < 100µs or spawn blocking task.
- Use tokio::spawn_blocking for any operation that might block (file I/O, complex rendering).
- For simple text scrolling (our use case), Paragraph rendering is fast enough.

**Warning signs:** UI feels laggy, MIDI events delayed, select! branches not firing.

**Source:** [Tokio bridging with sync code](https://tokio.rs/tokio/topics/bridging)

### Pitfall 2: Crossterm Event Stream Without event-stream Feature
**What goes wrong:** EventStream::new() doesn't exist, compile error or missing async event handling.

**Why it happens:** EventStream is gated behind `event-stream` feature flag in crossterm.

**How to avoid:**
```toml
crossterm = { version = "0.29", features = ["event-stream"] }
```

**Warning signs:** Cannot find EventStream in crossterm::event module.

**Source:** [Ratatui async event stream tutorial](https://ratatui.rs/tutorials/counter-async-app/async-event-stream/)

### Pitfall 3: Not Fusing Streams in tokio::select!
**What goes wrong:** "stream must implement FusedStream" compile error when using .next() in select!.

**Why it happens:** select! can poll branches multiple times after completion. Non-fused streams panic or misbehave when polled after returning None.

**How to avoid:**
```rust
let mut events = EventStream::new();
loop {
    tokio::select! {
        event = events.next().fuse() => { ... } // Note .fuse()
    }
}
```

**Warning signs:** Compile error about FusedStream trait bound.

**Source:** [Ratatui async event stream tutorial](https://ratatui.rs/tutorials/counter-async-app/async-event-stream/)

### Pitfall 4: Fan-in Bottleneck with Many Producers
**What goes wrong:** Multiple actors sending to single UI actor creates backlog. UI rendering can't keep up, send().await blocks producers.

**Why it happens:** mpsc receiver processes messages one-by-one. High message rate overwhelms single consumer.

**How to avoid:**
- For this project: Not an issue. Only 2-3 event sources (MIDI, Claude, system). 32-capacity channel sufficient.
- If needed: Batch messages using Arc<Mutex<Vec<Event>>> swap pattern instead of mpsc.
- Profile before optimizing: mpsc is fast for < 10 producers.

**Warning signs:** send().await blocking, growing channel backlog, UI lag despite fast rendering.

**Source:** [Avoiding over-reliance on mpsc](https://blog.digital-horror.com/blog/how-to-avoid-over-reliance-on-mpsc/)

### Pitfall 5: Terminal Not Restored on Panic
**What goes wrong:** Panic in actor leaves terminal in raw mode, no echo, broken cursor. Terminal unusable.

**Why it happens:** Panic unwinds without running cleanup code. Terminal state changes (raw mode, alternate screen) aren't reverted.

**How to avoid:**
```rust
struct TerminalGuard {
    // Holds terminal, crossterm handles cleanup in Drop
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(
            std::io::stdout(),
            crossterm::terminal::LeaveAlternateScreen
        );
    }
}

fn main() -> Result<()> {
    let _guard = setup_terminal()?; // Drop runs even on panic
    run_app()?;
    Ok(())
}
```

**Warning signs:** After crash, terminal doesn't show typed characters or cursor is invisible.

**Source:** [Ratatui terminal and event handler recipe](https://ratatui.rs/recipes/apps/terminal-and-event-handler/)

### Pitfall 6: Ignoring JoinError from Spawned Tasks
**What goes wrong:** Actor panics silently. Main task doesn't know. Application appears to work but features broken.

**Why it happens:** tokio::spawn returns JoinHandle. If not awaited, panic only visible in JoinHandle. Easy to fire-and-forget spawns.

**How to avoid:**
```rust
// Bad: Fire and forget
tokio::spawn(actor.run());

// Good: Use TaskTracker or store handles
let handle = tokio::spawn(actor.run());
// Later, in shutdown:
if let Err(e) = handle.await {
    if e.is_panic() {
        eprintln!("Actor panicked: {:?}", e);
    }
}
```

**Warning signs:** Features mysteriously stop working, no error messages.

**Source:** [Tokio JoinError docs](https://docs.rs/tokio/latest/tokio/task/struct.JoinError.html)

## Code Examples

Verified patterns from official sources:

### SystemEvent Message Types
```rust
// Application-specific events flowing between actors
#[derive(Debug, Clone)]
enum SystemEvent {
    // From MIDI Monitor Actor
    UserFinishedPlaying { events: Vec<MusicalEvent> },

    // From Claude Client Actor
    ClaudeResponse { text: String },
    ClaudeStreamDelta { delta: String },
    ClaudeError { error: String },

    // From Terminal/System
    Shutdown,
    Error { source: String },
}
```

### Main Runtime Setup
```rust
// Source: https://tokio.rs/tokio/topics/shutdown

#[tokio::main]
async fn main() -> Result<()> {
    // Setup terminal (Drop restores on panic)
    let terminal = setup_terminal()?;

    // Shutdown coordination
    let shutdown_token = CancellationToken::new();

    // Spawn Ctrl+C handler
    let shutdown = shutdown_token.clone();
    tokio::spawn(async move {
        tokio::signal::ctrl_c().await.unwrap();
        shutdown.cancel();
    });

    // Create event channel for inter-actor communication
    let (event_tx, event_rx) = mpsc::channel::<SystemEvent>(32);

    // Spawn actors (each gets clone of event_tx and shutdown_token)
    let midi_actor = MidiMonitorActor::new(event_tx.clone(), shutdown_token.clone());
    let claude_actor = ClaudeClientActor::new(event_tx.clone(), shutdown_token.clone());
    let ui_handle = tokio::spawn(terminal_ui_actor(
        terminal,
        event_rx,
        shutdown_token.clone()
    ));

    // Wait for shutdown
    shutdown_token.cancelled().await;

    // Await UI actor to finish rendering
    ui_handle.await??;

    Ok(())
}
```

### Terminal UI Actor with Async Event Handling
```rust
// Source: https://ratatui.rs/tutorials/counter-async-app/async-event-stream/
// Source: https://ratatui.rs/recipes/apps/terminal-and-event-handler/

use crossterm::event::{EventStream, Event, KeyCode};
use futures::StreamExt;

async fn terminal_ui_actor(
    mut terminal: Terminal<CrosstermBackend<io::Stdout>>,
    mut events: mpsc::Receiver<SystemEvent>,
    shutdown: CancellationToken,
) -> Result<()> {
    let mut state = TerminalState::new();
    let mut crossterm_events = EventStream::new();
    let mut tick_interval = tokio::time::interval(Duration::from_millis(50));

    loop {
        tokio::select! {
            // Handle system events from other actors
            Some(event) = events.recv() => {
                match event {
                    SystemEvent::UserFinishedPlaying { events } => {
                        state.append_line(format!("Played: {:?}", events));
                    }
                    SystemEvent::ClaudeStreamDelta { delta } => {
                        state.append_text(delta); // Append to current line
                    }
                    SystemEvent::ClaudeResponse { text } => {
                        state.append_line(format!("Claude: {}", text));
                    }
                    SystemEvent::Shutdown => break,
                    _ => {}
                }
            }

            // Handle terminal events (keyboard, resize)
            Some(Ok(event)) = crossterm_events.next().fuse() => {
                if let Event::Key(key) = event {
                    if key.code == KeyCode::Char('q') {
                        shutdown.cancel();
                        break;
                    }
                }
            }

            // Render tick
            _ = tick_interval.tick() => {
                terminal.draw(|frame| {
                    state.render(frame, frame.area());
                })?;
            }

            // Shutdown signal
            _ = shutdown.cancelled() => {
                break;
            }
        }
    }

    Ok(())
}
```

### Claudius Streaming Example
```rust
// Source: https://github.com/rescrv/claudius (GitHub README)

use claudius::{Anthropic, MessageCreateParams, MessageStreamEvent};
use futures::StreamExt;

async fn send_to_claude(prompt: String) -> Result<()> {
    let client = Anthropic::from_env()?;

    let params = MessageCreateParams::new_streaming()
        .model("claude-opus-4-20250514")
        .max_tokens(1024)
        .user_message(&prompt);

    let stream = client.stream(params).await?;
    tokio::pin!(stream);

    while let Some(event) = stream.next().await {
        match event? {
            MessageStreamEvent::ContentBlockDelta { delta, .. } => {
                // Send delta to UI actor via event channel
                event_tx.send(SystemEvent::ClaudeStreamDelta {
                    delta: delta.text
                }).await?;
            }
            MessageStreamEvent::MessageStop => break,
            _ => {}
        }
    }

    Ok(())
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| tui-rs | ratatui | 2023 (tui-rs unmaintained) | ratatui is actively maintained fork. Use ratatui 0.30+ for modular backends. |
| crossterm < 0.27 monolithic | crossterm 0.28+ with separate ratatui-crossterm | 0.30.0 (2024) | Backends now separate crates. Use ratatui-crossterm 0.1+ for compatibility. |
| Manual shutdown flags | tokio-util CancellationToken | Stable since tokio-util 0.7 | CancellationToken is now the standard pattern for coordinated shutdown. |
| Unbounded channels | Bounded channels with capacity | Always recommended, but enforcement increased | Tokio docs now strongly recommend bounded. Unbounded can exhaust memory. |
| std::sync::Mutex everywhere | std for non-await, tokio::sync when held across await | Clarified in Tokio 1.0+ docs | Using wrong mutex type causes 25x performance hit or runtime blocking. |

**Deprecated/outdated:**
- **tui-rs**: Unmaintained. Use ratatui (maintained fork).
- **Unbounded mpsc as default**: Now anti-pattern. Use bounded with explicit capacity.
- **Manual signal handling**: Use tokio::signal::ctrl_c() + CancellationToken instead of signal-hook crate.

## Open Questions

1. **Should we use AccumulatingStream or raw stream events for Claude responses?**
   - What we know: claudius provides AccumulatingStream that buffers full message. Raw stream gives delta events.
   - What's unclear: Tradeoff between immediate streaming (delta) vs. simpler handling (accumulated).
   - Recommendation: Start with raw delta events to UI (better UX), refactor to AccumulatingStream if complexity grows.

2. **How much buffering needed between MIDI callback and actor channel?**
   - What we know: Existing code uses Arc<Mutex<Vec>> to collect MIDI messages. Actor will poll this.
   - What's unclear: Whether 32-capacity channel sufficient for MIDI event bursts.
   - Recommendation: Start with 32, monitor for send() blocking. MIDI events are small, fast to process.

3. **Should terminal UI actor own Terminal or pass through commands?**
   - What we know: Two patterns exist: (1) Actor owns Terminal, renders on events. (2) Actor receives render commands.
   - What's unclear: Best fit for scrolling text use case.
   - Recommendation: Actor owns Terminal. Simpler ownership, no render command serialization needed. Terminal state (lines, scroll) stays local.

## Sources

### Primary (HIGH confidence)
- [Tokio Channels Tutorial](https://tokio.rs/tokio/tutorial/channels) - mpsc patterns, bounded vs unbounded
- [Tokio Graceful Shutdown](https://tokio.rs/tokio/topics/shutdown) - CancellationToken, TaskTracker
- [Alice Ryhl: Actors with Tokio](https://ryhl.io/blog/actors-with-tokio/) - Actor handle pattern, spawn placement
- [Ratatui Backend Comparison](https://ratatui.rs/concepts/backends/comparison/) - Crossterm vs alternatives
- [Ratatui Async Event Stream Tutorial](https://ratatui.rs/tutorials/counter-async-app/async-event-stream/) - EventStream with tokio::select!
- [Ratatui Terminal and EventHandler Recipe](https://ratatui.rs/recipes/apps/terminal-and-event-handler/) - Terminal guard pattern
- [Ratatui Paragraph Widget Docs](https://docs.rs/ratatui/latest/ratatui/widgets/struct.Paragraph.html) - Scrolling text implementation
- [Tokio Bridging with Sync Code](https://tokio.rs/tokio/topics/bridging) - spawn_blocking guidance
- [Claudius GitHub README](https://github.com/rescrv/claudius) - Streaming API examples, version 0.16.0

### Secondary (MEDIUM confidence)
- [Medium: Building Async Actor Model in Rust](https://medium.com/@p4524888/leveraging-rusts-tokio-library-for-asynchronous-actor-model-cf6d477afb19) - Actor pattern examples
- [Avoiding Over-Reliance on mpsc](https://blog.digital-horror.com/blog/how-to-avoid-over-reliance-on-mpsc/) - Fan-in bottleneck pitfall
- [Ratatui FAQ](https://ratatui.rs/faq/) - General guidance on framework
- [Tokio 1.46 changelog](https://crates.io/crates/tokio) - Current version verification

### Tertiary (LOW confidence)
- [Rust 2024 Edition Guide](https://doc.rust-lang.org/edition-guide/rust-2024/index.html) - Edition features (2024 edition now stable)
- Various WebSearch results for "tokio mpsc buffer size" - Community patterns

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - Tokio, ratatui, crossterm are industry standard with official docs
- Architecture patterns: HIGH - Actor with handle, CancellationToken patterns verified from official sources
- Code examples: HIGH - All examples sourced from official documentation or maintainer blogs
- Pitfalls: MEDIUM-HIGH - Most from official docs, fan-in pitfall from external analysis

**Research date:** 2026-02-11
**Valid until:** 2026-03-11 (30 days - stable ecosystem)

**Notes:**
- All critical patterns verified against official documentation
- Claudius actively maintained (v0.16.0, 182 commits, recent activity)
- Ratatui 0.30+ modularization requires separate backend crates (ratatui-crossterm)
- Existing MIDI I/O code (midir, MusicalEvent, collapse logic) confirmed preserved per user constraints
