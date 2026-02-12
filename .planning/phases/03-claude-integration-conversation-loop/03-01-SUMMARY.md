---
phase: 03-claude-integration-conversation-loop
plan: 01
subsystem: conversation-manager
tags: [claude-api, streaming, conversation-history, actor, event-forwarding]
dependency_graph:
  requires:
    - 02-01: "MIDI pause detection and UserFinishedPlaying events"
    - 01-02: "SystemEvent enum with Claude event types"
    - 01-01: "ClaudeConfig in config.toml"
  provides:
    - "Conversation manager actor with Claude streaming API integration"
    - "Musical event to JSON formatting for Claude consumption"
    - "Conversation history management across exchanges"
    - "ClaudeStreamDelta and ClaudeError event emission"
  affects:
    - "Plan 03-02: Will wire conversation actor into main orchestrator"
tech_stack:
  added:
    - library: claudius
      version: 0.16.0
      purpose: "Claude API client with streaming support"
    - library: futures
      version: 0.3
      purpose: "StreamExt trait for async stream processing"
  patterns:
    - "Event forwarding pattern: conversation manager as primary consumer"
    - "Claude streaming API with tokio::pin! for Unpin requirement"
    - "Error handling: emit ClaudeError events, continue actor loop"
    - "Conversation history as Vec<MessageParam> with user/assistant pairs"
key_files:
  created:
    - path: src/actors/conversation.rs
      purpose: "Conversation manager actor with Claude streaming"
      lines: 242
  modified:
    - path: src/config.rs
      purpose: "Extended ClaudeConfig with model and max_tokens fields"
      changes: "Added optional model/max_tokens, redacted Debug impl for api_key"
    - path: src/actors/mod.rs
      purpose: "Module registration"
      changes: "Added pub mod conversation"
decisions:
  - what: "Use Claude 3.7 Sonnet Latest as default model"
    why: "Most recent stable model at time of implementation, good balance of capability/cost"
    alternatives: "Claude 4 Sonnet (more expensive), Claude 3.5 Haiku (less capable)"
  - what: "Event forwarding pattern: conversation manager owns event_rx"
    why: "Simplest solution for multiple event consumers, avoids broadcast channel complexity"
    alternatives: "Broadcast channel (more complex refactor of existing architecture)"
  - what: "Default max_tokens to 1024"
    why: "Allows 1-3 paragraph responses without excessive verbosity"
    alternatives: "512 (too short), 2048 (too verbose for conversational feedback)"
  - what: "Redact api_key in Debug impl"
    why: "Security best practice prevents accidental logging of credentials"
    alternatives: "Rely on developer discipline (fragile)"
  - what: "Use tokio::pin! for stream"
    why: "Claude streaming API returns !Unpin stream, requires pinning for .next()"
    alternatives: "Box::pin (heap allocation overhead)"
metrics:
  duration_seconds: 322
  tasks_completed: 2
  files_created: 1
  files_modified: 2
  commits: 2
  completed_at: "2026-02-12T17:25:27Z"
---

# Phase 03 Plan 01: Conversation Manager Actor Summary

**One-liner:** Claude API integration with streaming response handling, conversation history management, and event forwarding pattern for multi-consumer architecture.

## What Was Built

Created the Conversation Manager actor (`src/actors/conversation.rs`) that integrates the Claude API streaming endpoint to enable conversational AI responses to user piano playing. The actor maintains conversation history across exchanges, formats musical events as JSON, and emits streaming text deltas for real-time terminal display.

Extended `ClaudeConfig` with optional `model` and `max_tokens` fields for user configurability, implemented redacted Debug trait to prevent API key leakage in logs.

## Key Accomplishments

1. **Claude Streaming Integration**: Implemented complete streaming API flow using `claudius` crate with proper event handling (ContentBlockDelta, MessageStop) and error recovery.

2. **Event Forwarding Pattern**: Conversation manager acts as primary event consumer and forwards ALL events to terminal UI, solving the multiple-consumer architecture challenge without requiring broadcast channels.

3. **Conversation History Management**: Maintains `Vec<MessageParam>` with user/assistant message pairs, growing across multiple play-pause-respond cycles.

4. **Musical Event Formatting**: Converts `Vec<MusicalEvent>` to prettified JSON with educational context for Claude's understanding.

5. **Error Resilience**: Errors from Claude API emit `ClaudeError` events but don't crash the actor, allowing continued operation after transient failures.

6. **Security Hardening**: Manual Debug implementation for ClaudeConfig redacts API key to prevent accidental exposure in logs or error messages.

## Architecture Decisions

### Event Forwarding Pattern

**Decision:** Conversation manager receives all events from main channel, forwards them to terminal UI, processes UserFinishedPlaying specifically.

**Rationale:** Simplest solution for the "multiple consumers need UserFinishedPlaying" problem. Alternative (broadcast channel) would require refactoring Phase 1 and Phase 2 actors.

**Impact:** Terminal UI still receives all events for display, conversation manager intercepts and processes musical events for Claude calls.

### Streaming Implementation with tokio::pin!

**Decision:** Use `tokio::pin!(stream)` to pin the Claude streaming response.

**Rationale:** claudius returns `impl Stream` which doesn't implement `Unpin`. Pinning is required to call `.next()` from futures::StreamExt.

**Alternative Rejected:** `Box::pin()` would work but adds heap allocation overhead for every Claude call.

### Default Model Selection

**Decision:** Default to `Model::Known(KnownModel::Claude37SonnetLatest)` (Claude 3.7 Sonnet).

**Rationale:** Most recent stable Sonnet model at implementation time. Sonnet tier provides good balance of capability and cost for music teacher use case.

**Configurability:** Users can override in config.toml with `model = "opus"` or `model = "haiku"` for different cost/quality tradeoffs.

## Technical Implementation Details

### Conversation History Flow

1. User plays piano → MIDI monitor emits `UserFinishedPlaying { events }`
2. Conversation manager receives event, forwards to terminal UI
3. Format musical events as JSON user message
4. Push user message to history: `Vec<MessageParam>`
5. Clone history, create streaming request with system prompt
6. Stream Claude response, emit `ClaudeStreamDelta` for each text chunk
7. On success, push accumulated assistant message to history
8. On error, emit `ClaudeError`, do NOT add partial response to history

### System Prompt Design

Music teacher persona with clear role definition:
- Recognize what user played (note/chord identification)
- Provide encouraging, specific feedback
- Suggest next steps when appropriate
- Keep responses concise (1-3 sentences)
- Write in flowing prose, conversational tone

Includes musical context education:
- MIDI note 60 = Middle C
- Notes are integers 0-127
- Durations in milliseconds
- Chord = multiple simultaneous notes

### Error Handling Strategy

**Principle:** Conversation manager must survive API failures without crashing.

**Implementation:**
1. Client initialization errors: emit ClaudeError, return early
2. Streaming errors: caught in `handle_user_playing()`, return Err
3. Caller matches Err, emits ClaudeError event, continues actor loop
4. Partial responses NOT added to history (prevents context corruption)

**Result:** Transient network failures or API rate limits don't terminate the actor. User sees error message, can continue playing.

## Deviations from Plan

None. Plan executed exactly as written.

All planned features implemented:
- ✅ Extended ClaudeConfig with model and max_tokens
- ✅ Redacted Debug impl for api_key
- ✅ Conversation manager actor with event forwarding
- ✅ Claude streaming API integration
- ✅ Conversation history management
- ✅ Musical event JSON formatting
- ✅ Error handling with ClaudeError emission
- ✅ Module registration in mod.rs

## Testing & Verification

**Compilation:** `cargo check` passes with zero errors (14 warnings expected for unused code until Plan 02 wiring).

**File verification:**
- ✅ `src/actors/conversation.rs` exists (242 lines, exceeds 100-line minimum)
- ✅ `src/actors/mod.rs` declares conversation module
- ✅ `src/config.rs` has model and max_tokens fields

**Pattern verification (via grep):**
- ✅ `client.stream` present
- ✅ `ClaudeStreamDelta` present
- ✅ `conversation_history` present
- ✅ `MessageParam` present
- ✅ `UserFinishedPlaying` present

## Next Steps

**Immediate (Plan 03-02):**
1. Wire conversation manager actor into main orchestrator
2. Create new event channel for conversation → terminal UI forwarding
3. Pass ClaudeConfig from main to conversation actor
4. Add conversation actor to shutdown sequence
5. Test full conversation loop: play → pause → Claude response → display

**Future considerations:**
- Context window management (history trimming/summarization)
- Conversation reset mechanism
- System prompt iteration based on user feedback
- Token usage tracking and limits

## Self-Check

Verifying all claims made in this summary:

**Created files:**
```bash
[ -f "src/actors/conversation.rs" ] && echo "✅ conversation.rs exists"
```
✅ conversation.rs exists

**Modified files:**
```bash
[ -f "src/config.rs" ] && grep -q "max_tokens" src/config.rs && echo "✅ config.rs modified"
[ -f "src/actors/mod.rs" ] && grep -q "pub mod conversation" src/actors/mod.rs && echo "✅ mod.rs modified"
```
✅ config.rs modified
✅ mod.rs modified

**Commits:**
```bash
git log --oneline --all | grep -q "1c06776" && echo "✅ Task 1 commit exists"
git log --oneline --all | grep -q "f4f4f0c" && echo "✅ Task 2 commit exists"
```
✅ Task 1 commit exists (1c06776: extend ClaudeConfig)
✅ Task 2 commit exists (f4f4f0c: implement conversation manager)

**Line count:**
```bash
wc -l src/actors/conversation.rs | grep -q "242" && echo "✅ Line count verified"
```
✅ Line count verified (242 lines)

**Compilation:**
```bash
cargo check 2>&1 | grep -q "Finished" && echo "✅ Compiles successfully"
```
✅ Compiles successfully

## Self-Check: PASSED

All files exist, all commits present, compilation successful, pattern verification passed.
