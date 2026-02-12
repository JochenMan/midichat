# Phase 3: Claude Integration & Conversation Loop - Research

**Researched:** 2026-02-12
**Domain:** Claude API integration with async Rust, streaming responses, conversation state management
**Confidence:** HIGH

## Summary

Phase 3 integrates the Claude API to create a conversational loop where user piano playing triggers AI responses. The core challenge is managing streaming responses from Claude's API while maintaining conversation history in a Tokio actor architecture.

The `claudius` crate (v0.16.0) provides complete Claude API support including streaming, message creation, and conversation history management. The architecture requires a new Conversation Manager actor that listens for `UserFinishedPlaying` events, maintains conversation history, calls Claude's streaming API, and emits `ClaudeStreamDelta` events for real-time display.

Key technical considerations: Claude's API is stateless (app must maintain full conversation history), streaming uses Server-Sent Events with incremental deltas, musical JSON is verbose (context window management critical), and the actor pattern fits naturally with async streaming via `futures::StreamExt`.

**Primary recommendation:** Create a Conversation Manager actor using claudius's streaming API (`client.stream()`), maintain conversation history as `Vec<MessageParam>`, format musical events as JSON in user messages, use system prompt for music teacher persona, and stream deltas to terminal UI via existing SystemEvent enum.

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| claudius | 0.16 | Claude API client | Official-quality SDK with streaming, async-first, strongly typed, production-ready |
| tokio | 1.46 | Async runtime | Already in use, industry standard for async Rust |
| futures | 0.3 | Stream processing | Standard for async stream manipulation, StreamExt trait essential |
| serde_json | 1.0 | JSON serialization | Already in use, standard for Rust JSON handling |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| anyhow | 1.0 | Error handling | Already in use, appropriate for application-level errors |
| tokio::sync::mpsc | (part of tokio) | Actor message passing | Already in use, standard pattern for actor communication |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| claudius | anthropic-sdk-python + FFI | Adds complexity, loses Rust type safety, not worth it |
| claudius | api_claude | Less mature (claudius has 100% docs, production-ready) |
| Streaming | Non-streaming | Loses real-time feel, buffers entire response (poor UX) |

**Installation:**
```bash
# Already in Cargo.toml
claudius = { version = "0.16", default-features = false }
futures = "0.3"
```

## Architecture Patterns

### Recommended Project Structure
```
src/
├── actors/
│   ├── mod.rs
│   ├── midi_monitor.rs      # Existing (Phase 2)
│   ├── terminal_ui.rs       # Existing (Phase 1)
│   └── conversation.rs      # NEW: Claude conversation manager
├── events.rs                # Already has Claude events
├── types.rs
├── config.rs                # Already has ClaudeConfig
└── main.rs                  # Add conversation actor spawn
```

### Pattern 1: Conversation Manager Actor
**What:** Actor that maintains conversation state and orchestrates Claude API calls
**When to use:** This phase (required for stateful conversation management)
**Example:**
```rust
// Source: Tokio actor pattern https://ryhl.io/blog/actors-with-tokio/
pub async fn run(
    mut event_rx: mpsc::Receiver<SystemEvent>,
    event_tx: mpsc::Sender<SystemEvent>,
    shutdown: CancellationToken,
    api_key: String,
) -> Result<()> {
    // Actor state
    let client = Anthropic::new(Some(api_key))?;
    let mut conversation_history: Vec<MessageParam> = Vec::new();
    let system_prompt = create_music_teacher_prompt();

    loop {
        tokio::select! {
            Some(event) = event_rx.recv() => {
                match event {
                    SystemEvent::UserFinishedPlaying { events } => {
                        handle_user_playing(
                            &client,
                            &mut conversation_history,
                            &system_prompt,
                            events,
                            &event_tx
                        ).await?;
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

### Pattern 2: Streaming Response Handling
**What:** Process Claude's streaming API using futures::StreamExt
**When to use:** Every Claude API call (provides real-time UX)
**Example:**
```rust
// Source: claudius docs + futures::StreamExt
use futures::StreamExt;

async fn handle_user_playing(
    client: &Anthropic,
    history: &mut Vec<MessageParam>,
    system_prompt: &str,
    musical_events: Vec<MusicalEvent>,
    event_tx: &mpsc::Sender<SystemEvent>,
) -> Result<()> {
    // Format musical events as user message
    let user_content = format_musical_events_as_json(&musical_events);
    history.push(MessageParam {
        role: MessageRole::User,
        content: MessageParamContent::String(user_content),
    });

    // Create streaming request
    let params = MessageCreateParams::new_streaming(
        1024,  // max_tokens
        history.clone(),
        Model::ClaudeSonnet4_5,
    ).with_system_string(system_prompt.to_string());

    // Stream response
    let mut stream = client.stream(params).await?;
    let mut accumulated_text = String::new();

    while let Some(event) = stream.next().await {
        match event? {
            MessageStreamEvent::ContentBlockDelta { delta, .. } => {
                if let ContentBlockDelta::TextDelta { text } = delta {
                    accumulated_text.push_str(&text);
                    event_tx.send(SystemEvent::ClaudeStreamDelta {
                        delta: text
                    }).await?;
                }
            }
            MessageStreamEvent::MessageStop => {
                event_tx.send(SystemEvent::ClaudeResponseComplete).await?;
                break;
            }
            _ => {}
        }
    }

    // Add assistant response to history
    history.push(MessageParam {
        role: MessageRole::Assistant,
        content: MessageParamContent::String(accumulated_text),
    });

    Ok(())
}
```

### Pattern 3: Musical Event Formatting for Claude
**What:** Convert MusicalEvent Vec into Claude-understandable JSON
**When to use:** Every user input to Claude
**Example:**
```rust
// Source: Anthropic prompt engineering best practices
fn format_musical_events_as_json(events: &[MusicalEvent]) -> String {
    // Structured JSON is better than prose for musical data
    let json = serde_json::to_string_pretty(&events).unwrap();
    format!(
        "I just played these musical events:\n\n```json\n{}\n```\n\nPlease respond as my piano teacher.",
        json
    )
}
```

### Pattern 4: System Prompt Design
**What:** Music teacher persona with clear response format expectations
**When to use:** Every conversation initialization
**Example:**
```rust
// Source: Anthropic prompt engineering best practices
fn create_music_teacher_prompt() -> String {
    r#"You are a supportive and knowledgeable piano teacher. The user is learning piano and will play notes/chords, which you'll receive as JSON arrays of MIDI note numbers with durations.

Your role:
- Recognize what they played (e.g., "That's a C major chord!")
- Provide encouraging, specific feedback
- Suggest next steps or improvements when appropriate
- Keep responses concise (1-3 sentences typically)
- Be conversational and warm

Musical context:
- MIDI note 60 = Middle C
- Notes are integers 0-127
- Durations are in milliseconds
- A "chord" is multiple notes played simultaneously

Response style:
- Write in flowing prose, not bullet points
- Be encouraging and specific
- Keep it conversational"#.to_string()
}
```

### Pattern 5: Main Orchestrator Integration
**What:** Spawn conversation actor alongside existing actors
**When to use:** main.rs initialization
**Example:**
```rust
// Source: Existing main.rs pattern
// In main.rs after spawning MIDI monitor actor:

// Spawn conversation manager actor (if Claude config exists)
if let Some(claude_config) = config.claude {
    let conv_event_rx = /* need second receiver - see Don't Hand-Roll */;
    let conv_event_tx = event_tx.clone();
    let conv_shutdown = shutdown_token.clone();

    let conv_handle = tokio::spawn(async move {
        actors::conversation::run(
            conv_event_rx,
            conv_event_tx,
            conv_shutdown,
            claude_config.api_key,
        ).await
    });

    // Wait for conversation actor in shutdown sequence
}
```

### Anti-Patterns to Avoid
- **Blocking in async context:** claudius is async-first, never use blocking HTTP clients
- **Manual JSON accumulation:** Use StreamExt, not manual string building
- **Ignoring stream errors:** Always propagate stream errors, don't silently drop them
- **Unbounded history growth:** Claude has token limits, must eventually trim history (future phase)
- **Sync channel for streaming:** mpsc is async, matches streaming pattern perfectly

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Claude API client | Custom HTTP + SSE parsing | claudius crate | Handles auth, retries, streaming SSE parsing, type safety, edge cases |
| Stream processing | Manual while loops | futures::StreamExt | Provides `.next()`, `.for_each()`, error handling, composition |
| Multiple event consumers | Channel cloning hacks | mpsc broadcast or multiple channels | MIDI monitor and conversation both need UserFinishedPlaying |
| Message history management | Custom Vec operations | Vec<MessageParam> (standard) | Type-safe, matches claudius API exactly |
| JSON formatting | String concatenation | serde_json::to_string_pretty | Handles escaping, validation, formatting |

**Key insight:** Claude API streaming is complex (SSE protocol, incremental deltas, multiple event types, error recovery). claudius handles all edge cases that would take weeks to implement correctly. Similarly, futures::StreamExt provides battle-tested stream combinators that prevent common async bugs.

## Common Pitfalls

### Pitfall 1: Conversation History in Multiple Actors (Architecture)
**What goes wrong:** Both MIDI monitor and conversation manager need to know about UserFinishedPlaying, but single mpsc channel has single receiver
**Why it happens:** Existing architecture uses single channel with terminal UI as sole consumer
**How to avoid:** Either (a) use broadcast channel instead of mpsc, or (b) have conversation manager listen to same channel as terminal UI
**Warning signs:** "Cannot clone mpsc::Receiver" compile error
**Recommended solution:** Make conversation manager the ONLY consumer of event_rx, have it forward events to terminal UI after processing

### Pitfall 2: Context Window Exhaustion
**What goes wrong:** Musical JSON is verbose (each event ~50-100 tokens), history grows unbounded, eventually hits Claude's 200K token limit
**Why it happens:** Every user phrase adds to history, no trimming strategy
**How to avoid:** Not in scope for Phase 3 (noted for future), but be aware of the issue
**Warning signs:** Claude API returns max_tokens error, responses become slower
**Future mitigation:** Summarization, sliding window, or conversation reset

### Pitfall 3: Streaming Event Type Confusion
**What goes wrong:** Claude streams multiple event types (message_start, content_block_start, content_block_delta, message_stop), easy to process wrong ones
**Why it happens:** SSE protocol has many event types, only TextDelta contains actual response text
**How to avoid:** Match specifically on `ContentBlockDelta::TextDelta`, ignore other delta types
**Warning signs:** Empty deltas, missing text, duplicate content
**Detection:** Check if terminal UI receives empty ClaudeStreamDelta events

### Pitfall 4: Error Handling in Streaming Context
**What goes wrong:** Stream errors (network timeout, API error) can leave conversation in inconsistent state
**Why it happens:** Partial response accumulated but not added to history
**How to avoid:** Use Result return types, emit ClaudeError event on failure, don't add partial responses to history
**Warning signs:** Conversation "forgets" context after error, repeated questions
**Prevention strategy:**
```rust
// Only add to history on successful completion
match stream_response(&client, history, prompt).await {
    Ok(assistant_message) => {
        history.push(assistant_message);
    }
    Err(e) => {
        event_tx.send(SystemEvent::ClaudeError {
            error: e.to_string()
        }).await?;
        // Don't modify history on error
    }
}
```

### Pitfall 5: System Prompt Iteration
**What goes wrong:** System prompt engineering takes iteration, easy to over-promise on tone/format
**Why it happens:** Claude's behavior is sensitive to prompt wording, initial attempt rarely optimal
**How to avoid:** Start simple and minimal, iterate based on actual responses
**Warning signs:** Claude ignores instructions, provides wrong format, wrong tone
**Best practice:** Use XML tags for structured sections, be explicit about what NOT to do, provide examples

### Pitfall 6: API Key Security
**What goes wrong:** API key logged, committed, or exposed in error messages
**Why it happens:** Easy to accidentally print config during debugging
**How to avoid:** Never log ClaudeConfig, use environment variable as fallback, add config.toml to .gitignore
**Warning signs:** API key visible in terminal output or logs
**Prevention:** Implement Debug for ClaudeConfig that redacts api_key

## Code Examples

Verified patterns from official sources:

### Creating Anthropic Client
```rust
// Source: claudius docs - https://docs.rs/claudius/0.16.0/
use claudius::Anthropic;

let client = Anthropic::new(Some(api_key))?;
// Or from environment: Anthropic::new(None)? reads ANTHROPIC_API_KEY
```

### Building Message Parameters
```rust
// Source: claudius docs
use claudius::{MessageCreateParams, MessageParam, MessageRole, Model};

let mut messages = vec![
    MessageParam {
        role: MessageRole::User,
        content: MessageParamContent::String("Hello!".to_string()),
    }
];

let params = MessageCreateParams::new_streaming(
    1024,  // max_tokens
    messages,
    Model::ClaudeSonnet4_5,
).with_system_string("You are a helpful assistant.".to_string());
```

### Processing Stream Events
```rust
// Source: futures::StreamExt - https://docs.rs/futures/latest/futures/stream/trait.StreamExt.html
use futures::StreamExt;

let mut stream = client.stream(params).await?;

while let Some(result) = stream.next().await {
    match result? {
        MessageStreamEvent::ContentBlockDelta { delta, index } => {
            if let ContentBlockDelta::TextDelta { text } = delta {
                print!("{}", text);  // Real-time output
            }
        }
        MessageStreamEvent::MessageStop => break,
        _ => {}
    }
}
```

### Actor Spawn Pattern
```rust
// Source: Existing main.rs pattern
let actor_event_tx = event_tx.clone();
let actor_shutdown = shutdown_token.clone();

let handle = tokio::spawn(async move {
    actors::conversation::run(
        event_rx,
        actor_event_tx,
        actor_shutdown,
        api_key,
    ).await
});

// Later, in shutdown sequence:
match handle.await {
    Ok(Ok(())) => {},
    Ok(Err(e)) => eprintln!("Conversation actor error: {}", e),
    Err(e) => eprintln!("Conversation actor panicked: {}", e),
}
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Non-streaming responses | Server-Sent Events streaming | Claude API v1 (2023) | Real-time UX, no buffering delay |
| Manual HTTP requests | claudius SDK | 2024-2025 | Type safety, stream handling, retry logic |
| JSON mode | Structured outputs | Nov 2025 | Guaranteed schema compliance (not needed for Phase 3) |
| Extended thinking with budget_tokens | Adaptive thinking | Feb 2026 (Opus 4.6) | Automatic thinking calibration (future consideration) |

**Deprecated/outdated:**
- `output_format` parameter: Moved to `output_config.format` (claudius 0.16+ handles this)
- Prefilled assistant responses: No longer supported in Claude Opus 4.6+
- `thinking: {type: "enabled", budget_tokens: N}`: Replaced with `thinking: {type: "adaptive"}` for newest models

## Open Questions

1. **Channel Architecture for Multiple Consumers**
   - What we know: Terminal UI currently owns event_rx, conversation manager also needs UserFinishedPlaying events
   - What's unclear: Best pattern for multiple consumers in existing architecture
   - Recommendation: Option A: Broadcast channel (complex refactor) vs Option B: Conversation manager owns event_rx, forwards to terminal UI (simpler). Choose B for Phase 3, evaluate broadcast for future.

2. **Model Selection**
   - What we know: claudius supports multiple models (Opus 4.6, Sonnet 4.5, Haiku 4.5)
   - What's unclear: Cost/latency tradeoff for music teacher use case
   - Recommendation: Start with Sonnet 4.5 (balanced cost/performance), make configurable in config.toml for experimentation.

3. **Token Budget for Responses**
   - What we know: max_tokens parameter controls response length
   - What's unclear: Optimal value for conversational music feedback
   - Recommendation: Start with 512-1024 tokens (allows 1-3 paragraphs), monitor actual usage, adjust if too verbose/truncated.

4. **Conversation Reset Strategy**
   - What we know: History will eventually hit context limit (200K tokens)
   - What's unclear: When/how to reset conversation
   - Recommendation: Out of scope for Phase 3, but plan for Phase 4+. Consider session-based resets or automatic summarization.

## Sources

### Primary (HIGH confidence)
- claudius v0.16.0 documentation - https://docs.rs/claudius/0.16.0/
- claudius GitHub repository - https://github.com/rescrv/claudius
- Anthropic Claude API Streaming Messages - https://platform.claude.com/docs/en/build-with-claude/streaming
- Anthropic Claude API Prompt Engineering Best Practices - https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices
- Anthropic Structured Outputs - https://platform.claude.com/docs/en/build-with-claude/structured-outputs
- futures::StreamExt documentation - https://docs.rs/futures/latest/futures/stream/trait.StreamExt.html
- Tokio Actors with Traits - https://ryhl.io/blog/actors-with-tokio/

### Secondary (MEDIUM confidence)
- Tokio Shared State Tutorial - https://tokio.rs/tokio/tutorial/shared-state (verified with official source)
- Prompt Engineering Best Practices 2026 - https://promptbuilder.cc/blog/claude-prompt-engineering-best-practices-2026 (cross-verified with Anthropic docs)

### Tertiary (LOW confidence)
- Music education AI applications - https://www.tandfonline.com/doi/full/10.1080/10632913.2025.2451373 (general context, not technical guidance)

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH - claudius is production-ready with 100% documentation, futures is industry standard
- Architecture: HIGH - Tokio actor pattern well-established, existing codebase provides template
- Streaming implementation: HIGH - claudius docs provide complete examples, StreamExt is standard
- Pitfalls: MEDIUM-HIGH - Based on official docs and common async Rust patterns, but some are anticipated rather than verified
- System prompt design: MEDIUM - Based on Anthropic best practices, but music teacher persona will need iteration

**Research date:** 2026-02-12
**Valid until:** 30 days (stable APIs, but prompt engineering evolves quickly)
