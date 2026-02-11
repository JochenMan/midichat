# Domain Pitfalls: Real-time MIDI-AI Conversation Systems

**Domain:** Real-time MIDI-AI music teaching interaction
**Researched:** 2026-02-11
**Confidence:** MEDIUM

## Critical Pitfalls

### Pitfall 1: Naive Pause Detection Leading to Phrase Truncation

**What goes wrong:**
Using a fixed timeout threshold for pause detection causes the system to either cut off musical phrases mid-performance (threshold too short) or create frustrating lag waiting for phrase completion (threshold too long). Musical phrasing is context-dependent: a pause between chords in a slow ballad might be 2+ seconds, while a pause in a fast jazz improvisation might be 200ms.

**Why it happens:**
Developers treat pause detection as a simple timer problem rather than a musical segmentation problem. The existing code uses "rest between note-offs" but doesn't account for musical context, tempo, or phrase structure.

**How to avoid:**
Implement adaptive pause detection using multiple signals:
- Minimum duration constraint (200-400ms baseline)
- Maximum interruption constraint (allow brief pauses within phrases)
- Pitch movement detection (pitch breaks >200ms are strong phrase boundaries)
- Dynamic threshold adjustment based on recent tempo
- Optional user-configurable "sensitivity" parameter

**Warning signs:**
- Users complain about "getting cut off mid-phrase"
- Chord progressions are split across multiple API calls
- System feels "sluggish" or "impatient" depending on playing style
- Different users report opposite problems (too fast vs too slow)

**Phase to address:**
Phase 1 (Core pause detection logic) - Start with simple adaptive threshold. Phase 3+ can add ML-based phrase boundary detection if needed.

---

### Pitfall 2: MIDI Timing Corruption During Async API Calls

**What goes wrong:**
While waiting for LLM API responses (500ms-2000ms), incoming MIDI events accumulate in buffers. When processing resumes, timing information is either lost entirely (events collapse to "now") or preserved as absolute timestamps that become meaningless after the delay. Playback feels robotic or out-of-sync.

**Why it happens:**
MIDI timing is asynchronous and event-driven, but async/await in Tokio can introduce unpredictable delays. The `thread::sleep()` in `play_simultaneous_notes_for_duration` blocks the entire thread, preventing concurrent MIDI input collection during playback. USB MIDI itself adds 2-6ms jitter, which compounds with processing delays.

**How to avoid:**
- Separate MIDI I/O threads from API call threads (use message passing)
- Store MIDI events with relative timing (delta time between events, not absolute timestamps)
- During API calls, continue collecting MIDI in background with high-resolution timestamps
- For playback: use non-blocking scheduling (tokio::time::sleep or dedicated timer thread) instead of thread::sleep
- Consider time-stretching/compression for musical event sequences that span API latency

**Warning signs:**
- MIDI playback sounds "choppy" or loses rhythmic feel
- Notes that should be simultaneous arrive staggered
- Input timing drift over long sessions
- Different latency on first vs subsequent interactions

**Phase to address:**
Phase 2 (Architecture refactor) - Extract MIDI I/O into dedicated thread(s), implement message-passing architecture before adding streaming LLM responses.

---

### Pitfall 3: MIDI Feedback Loop (AI Hears Itself Playing)

**What goes wrong:**
The AI plays notes via MIDI output, which routes back to the MIDI input (either through software routing, virtual cables, or physical loopback). The system interprets its own output as user input, creating a feedback loop where the AI responds to itself, rapidly consuming tokens and producing nonsense musical "conversations."

**Why it happens:**
MIDI routing configurations often include "through" or "monitor" modes. Virtual MIDI cables (IAC Bus on Mac, loopMIDI on Windows) can create bidirectional connections. Without explicit filtering, the system can't distinguish "notes I played" from "notes the user played."

**How to avoid:**
- Track all outgoing note-on events with timestamps in a "recently played" buffer (100-500ms window)
- Filter incoming MIDI events that match recently sent events (same note, similar timing)
- Use separate virtual MIDI ports for input vs output (enforce unidirectional flow)
- Add configuration validation that warns about potential feedback routing
- Implement "mute input during playback" mode as option
- Document safe MIDI routing patterns in setup guide

**Warning signs:**
- System plays a note, then immediately reports "user played [same note]"
- Infinite loops of AI responding to its own output
- Unexpectedly high token usage with no user interaction
- Logs show input events milliseconds after output events with identical note values

**Phase to address:**
Phase 1 (Input filtering) - Implement basic "ignore own output" logic before first release. Phase 2 can add sophisticated routing detection.

---

### Pitfall 4: LLM Context Explosion from Musical Data

**What goes wrong:**
After 10-15 turns of musical conversation, token usage explodes. Each turn adds: user's played notes (as JSON MIDI data), AI's response notes, conversation history, and intermediate reasoning. A single chord progression can be 200+ tokens. By turn 20, you're sending 50KB+ of conversation history with each request, hitting token limits and dramatically increasing costs.

**Why it happens:**
Musical data is verbose when serialized. The current `fetch_collapsed_events` returns raw JSON arrays of MIDI note numbers and durations. Developers don't account for how quickly structured musical data fills context windows compared to text conversations.

**How to avoid:**
Use multi-level memory management:
- Immediate working memory (last 2-3 turns, full detail)
- Episodic memory (summarize earlier progressions as "user practiced ii-V-I in C major")
- Semantic memory (extract patterns: "user struggles with minor 7th chords")
- Compress MIDI data: use music notation strings (ABC notation, roman numeral analysis) instead of raw MIDI
- Prune tool call outputs from history after summarization
- Implement smart compaction at 50-60% of context window

Hybrid approach (tested at 42% token reduction with <10ms overhead):
- Semantic filtering: keep only musically relevant history
- Explicit memory formation: convert detailed MIDI into music theory observations
- Summary generation when approaching limits

**Warning signs:**
- API latency increases dramatically after 10+ turns
- Token usage grows faster than message count
- Context limit errors in long sessions
- API costs scale non-linearly with session length

**Phase to address:**
Phase 2 (Context management) - Implement basic summarization. Phase 3+ (Adaptive memory) - Add semantic filtering and music-specific compression.

---

### Pitfall 5: Treating LLM Streaming as Simple Text Display

**What goes wrong:**
Developer implements streaming LLM responses to reduce perceived latency but doesn't account for streaming structured data (MIDI events). The UI shows partial JSON streaming in, but MIDI playback can't start until the complete event structure arrives. Result: streaming appears to work, but musical response still feels laggy because playback waits for full response.

**Why it happens:**
Text streaming and structured output streaming have different patterns. You can render partial text tokens immediately, but you can't play partial MIDI events (can't play "half a chord"). Developers treat streaming as a UI-only concern rather than a protocol design problem.

**How to avoid:**
Design for streaming structured data from the start:
- Use streaming-friendly format: newline-delimited JSON events, not single massive array
- Enable "incremental playback" - play complete events as they arrive in stream
- Implement interrupt/resume pattern: user can interrupt streaming response mid-playback
- UI shows: "AI is thinking..." → "AI is responding..." → "Playing note 1 of 4..." with progress
- For conversational responses: interleave text chunks with playback instructions

Example streaming format:
```json
{"type": "text", "content": "Great! Let's try a"}
{"type": "text", "content": " C major scale:"}
{"type": "play", "notes": [60], "duration_ms": 500}
{"type": "play", "notes": [62], "duration_ms": 500}
```

**Warning signs:**
- Streaming is enabled but users don't perceive faster response
- First note plays only after entire response completes
- UI shows loading, then sudden burst of playback
- No ability to interrupt AI during long musical sequences

**Phase to address:**
Phase 3 (Streaming responses) - Add streaming support with incremental playback architecture. Critical for real-time feel.

---

### Pitfall 6: Ignoring Rust Real-Time Audio Best Practices

**What goes wrong:**
Code performs allocations, locks, or blocking operations in MIDI callback thread. Under light load everything works, but under stress (fast playing, multiple simultaneous notes, background system load), MIDI input drops events, playback stutters, or the callback thread deadlocks.

**Why it happens:**
Developers coming from GC languages don't internalize real-time audio constraints. Rust allows allocations by default. The MIDI callback (`collect_midi_callback`) currently locks a Mutex and pushes to a Vec - both operations can block/allocate.

**How to avoid:**
Follow real-time audio discipline:
- MIDI callbacks must be lock-free and allocation-free
- Use lock-free ring buffer (e.g., `ringbuf` crate) for MIDI input collection
- Pre-allocate all buffers, never grow Vec in callback
- Use `assert_no_alloc` crate in development to catch violations
- Profile with MIDI stress test (rapid note spam)
- If locks are unavoidable, use try_lock and drop events on contention rather than block

Current code violation:
```rust
fn collect_midi_callback(_stamp: u64, message: &[u8], state: &mut SharedCollector) {
    let mut guard = state.lock().unwrap(); // BLOCKS if locked elsewhere
    guard.messages.push((std::time::Instant::now(), message.to_vec())); // MAY ALLOCATE
}
```

Better approach:
```rust
// Use lock-free SPSC queue (single producer from MIDI, single consumer from main thread)
fn collect_midi_callback(_stamp: u64, message: &[u8], producer: &mut Producer<MidiEvent>) {
    producer.try_push(/* event */).ok(); // Drops if full, never blocks
}
```

**Warning signs:**
- Occasional dropped MIDI notes under fast playing
- System freezes briefly during heavy MIDI input
- Performance degrades over time (allocator fragmentation)
- Works perfectly in testing, fails during real performance

**Phase to address:**
Phase 2 (Real-time architecture) - Refactor MIDI callback to use lock-free ring buffer before adding complexity.

---

## Moderate Pitfalls

### Pitfall 7: Terminal UI Concurrency Without State Management

**What goes wrong:**
MIDI events stream in continuously while LLM responses stream out. The terminal UI tries to render both simultaneously, resulting in flickering, overlapping output, cursor position corruption, or garbled text. The user can't read the AI's feedback because it's constantly interrupted by MIDI event logs.

**Why it happens:**
Terminal rendering is stateful (cursor position, scroll state) but multiple sources try to write concurrently without coordination. The code uses raw `eprintln!()` without considering concurrent output.

**Prevention:**
Implement event-driven terminal UI architecture:
- Use TUI framework (ratatui/crossterm) with centralized render loop
- Divide screen into regions: MIDI input display, AI conversation, status bar
- Buffer all output events, render in single thread
- Use Start → Data → End lifecycle for streaming content
- Update UI at fixed framerate (30-60fps), not on every event

Alternative: Use structured logging with separate debug channel vs user-facing output.

**Phase to address:**
Phase 3 (UI improvements) - Once streaming is working, add proper TUI to make concurrent streams readable.

---

### Pitfall 8: No Graceful Degradation for API Latency Spikes

**What goes wrong:**
LLM API response time is normally 500-1000ms, but occasionally spikes to 5-10 seconds (rate limits, model busy, network issues). System hangs with no feedback, user doesn't know if it crashed or is working. In music teaching context, this breaks flow state.

**Prevention:**
Build latency-aware interaction patterns:
- Show timeout indicators: "Still thinking... (3s)" with progress
- Pre-load encouragement: "Keep playing while I think about that..."
- Implement request timeout (10-15s) with retry logic
- Cache common responses: "Good job!" for simple affirmations
- Have "offline mode" with rule-based feedback for common patterns
- Log latency percentiles to detect API degradation

**Phase to address:**
Phase 2 (Resilience) - Add timeout handling and user feedback before production use.

---

### Pitfall 9: Assuming Single-Threaded Tool Execution

**What goes wrong:**
User rapidly triggers multiple tool calls (plays chords quickly, asks question during playback). System doesn't handle concurrent `fetch_collapsed_events` + `play_events` correctly. Result: race conditions in shared state, notes cut off mid-playback, or deadlock on MIDI connection mutex.

**Prevention:**
Design for concurrent tool execution from start:
- Make tool calls idempotent where possible
- Implement request queuing for conflicting operations (play_events must serialize)
- Allow concurrent read operations (multiple fetches okay)
- Use RwLock for read-heavy shared state
- Document tool concurrency semantics in MCP schema
- Add integration tests that call tools in parallel

Current risk in code:
```rust
async fn play_events(&self, ...) {
    let mut conn_out = self.midi_out.lock().unwrap(); // Holds lock during entire playback
    play_musical_events(&mut conn_out, events); // Could be 10+ seconds
}
```

If fetch_collapsed_events runs during this, it might work (different lock), but if another play_events calls comes in, it blocks indefinitely.

**Phase to address:**
Phase 1 (Concurrency safety) - Add command queue for serializing playback, allow concurrent reads.

---

### Pitfall 10: Musical Representation Mismatch (MIDI vs Music Theory)

**What goes wrong:**
System sends LLM raw MIDI note numbers (60, 64, 67) instead of music theory concepts ("C, E, G = C major chord"). LLM struggles to provide meaningful feedback because it's working with numbers instead of musical meaning. Prompt engineering can't fully compensate for poor representation.

**Prevention:**
Implement music theory layer between MIDI and LLM:
- Convert MIDI notes to pitch classes with octave (C4, E4, G4)
- Detect chord quality (major, minor, diminished, etc.)
- Identify scale degrees and roman numeral analysis
- Provide context: key signature, time signature, tempo
- Send both representations: theory for reasoning, MIDI for playback

Example transformation:
```rust
// Raw: {"notes": [60, 64, 67], "duration_ms": 1000}
// Enhanced: {
//   "notes": ["C4", "E4", "G4"],
//   "chord": "C major (I)",
//   "key_context": "C major",
//   "midi": [60, 64, 67],
//   "duration_ms": 1000
// }
```

Recent research shows MEI (Music Encoding Initiative) XML format performs better than raw MIDI for LLM music understanding. ABC notation is also effective.

**Phase to address:**
Phase 2 (Music theory layer) - Add chord detection and music theory annotation before scaling to complex teaching scenarios.

---

## Technical Debt Patterns

| Shortcut | Immediate Benefit | Long-term Cost | When Acceptable |
|----------|-------------------|----------------|-----------------|
| Using thread::sleep for note duration | Simple implementation | Blocks entire thread, prevents concurrent MIDI input during playback | Only for initial prototype (Phase 0) |
| Mutex-locked Vec for MIDI collection | Easy to implement | Can drop events under load, blocks callback | Never in production - refactor by Phase 2 |
| Sending raw MIDI numbers to LLM | No music theory code needed | Poor teaching quality, limits LLM effectiveness | Only for proof-of-concept |
| Fixed 1-second pause threshold | Avoids complex pause detection | Frustrating UX for all users | Only during Phase 1 development, must be adaptive by release |
| Single-threaded tool execution | Simpler state management | Deadlocks on concurrent playback requests | Never - concurrency is inherent to MIDI |
| No conversation summarization | Don't need to compress history | Context explosion after 10-15 turns | Only for demo sessions, not real teaching |
| Printing MIDI events to stderr | Quick debugging visibility | UI becomes unreadable with concurrent streams | Acceptable until Phase 3 UI work |

## Integration Gotchas

| Integration | Common Mistake | Correct Approach |
|-------------|----------------|------------------|
| Claude API streaming | Buffering entire response before playback | Parse streaming JSON incrementally, play events as they complete |
| Virtual MIDI routing | Bidirectional routing creates feedback loops | Use separate virtual ports for input/output, document safe routing patterns |
| Tokio async runtime | Assuming async = real-time | Real-time MIDI needs dedicated threads, async is for I/O coordination only |
| MCP tool schema | Returning unstructured strings | Use structured JSON with type annotations so LLM understands musical data |
| MIDI USB devices | Assuming instant event delivery | Account for 2-6ms jitter, buffer management, driver variance |

## Performance Traps

| Trap | Symptoms | Prevention | When It Breaks |
|------|----------|------------|----------------|
| Unbounded message buffer growth | Memory increases over session, eventual OOM | Bounded ring buffer with overflow policy (drop old or new) | After 10-30 minutes of continuous playing |
| Context window linear growth | Each turn slower than previous | Implement compaction at 50-60% of limit | After 10-15 conversational turns |
| Synchronous API calls in MIDI thread | UI freezes during API response | Move API calls to separate async task, never block MIDI thread | First time user plays during AI response |
| Allocations in MIDI callback | Occasional dropped notes, stuttering | Lock-free ring buffer, pre-allocated buffers | Under fast playing (>10 notes/second) |
| Terminal output flood from MIDI events | UI becomes unreadable, terminal lag | Throttle debug output, use proper TUI with regions | When playing continuous passages |

## Security Mistakes

Domain-specific security issues beyond general web security.

| Mistake | Risk | Prevention |
|---------|------|------------|
| No rate limiting on tool calls | Malicious LLM could spam MIDI playback creating audio assault | Implement rate limiting (max N play_events per second) |
| Unbounded event duration | LLM could request 999999ms note duration, locking up system | Validate duration_ms < reasonable max (5000ms), reject otherwise |
| No validation of MIDI note range | Out-of-range notes (>127) could cause driver crashes | Validate 0 <= note <= 127, clamp or reject |
| Exposing raw filesystem in config | Config parsing could be exploited for path traversal | Use relative paths only, validate config schema strictly |
| No authentication on MCP server | Anyone on system could connect and play MIDI | Document security model (localhost-only by default) |

## UX Pitfalls

| Pitfall | User Impact | Better Approach |
|---------|-------------|-----------------|
| No feedback during API latency | User doesn't know if system hung or is processing | Show "thinking..." with elapsed time, keep UI responsive |
| Cutting off user mid-phrase | Frustration, feels like system isn't listening | Adaptive pause detection, err on side of waiting too long |
| No way to interrupt AI playback | Forced to listen to 30-second AI performance | Implement interrupt handling (any keypress stops playback) |
| Raw MIDI numbers in feedback | User sees "[60, 64, 67]" instead of "C major chord" | Always present music theory names alongside MIDI data |
| Silent failures | MIDI routing wrong, but no error shown | Validate configuration at startup, clear error messages |
| No indication of what AI heard | User doesn't know if pause detection worked | Echo back what was detected: "I heard you play: Dm7 → G7 → CM7" |

## "Looks Done But Isn't" Checklist

Things that appear complete but are missing critical pieces.

- [ ] **Pause detection:** Often missing adaptive threshold adjustment - verify it works for both slow/fast playing styles
- [ ] **MIDI callback:** Often has allocations/locks - verify with assert_no_alloc and stress test
- [ ] **Streaming responses:** Often buffers entire response - verify playback starts before stream completes
- [ ] **Context management:** Often missing compaction logic - verify long sessions don't hit token limits
- [ ] **Error handling:** Often uses .unwrap() everywhere - verify graceful degradation on API errors
- [ ] **Concurrent tool calls:** Often has race conditions - verify parallel play_events + fetch_events works
- [ ] **MIDI feedback filtering:** Often missing - verify system doesn't respond to its own output
- [ ] **Music theory layer:** Often sends raw MIDI - verify LLM receives meaningful musical context

## Recovery Strategies

When pitfalls occur despite prevention, how to recover.

| Pitfall | Recovery Cost | Recovery Steps |
|---------|---------------|----------------|
| MIDI feedback loop | LOW | Add event filtering, restart session, clear conversation history |
| Context explosion | LOW | Implement emergency compaction, summarize last N turns, continue |
| Timing corruption | MEDIUM | Requires architecture refactor to separate timing from I/O threads |
| Callback blocking | MEDIUM | Replace with lock-free queue, may need to refactor state management |
| Pause detection too aggressive | LOW | Add user-configurable sensitivity parameter in config.toml |
| Missing music theory layer | HIGH | Requires new module for chord/scale detection, prompt reengineering |
| Terminal UI corruption | MEDIUM | Switch to proper TUI framework, refactor output handling |
| API latency spikes | LOW | Add timeout + retry logic, cache common responses |

## Pitfall-to-Phase Mapping

How roadmap phases should address these pitfalls.

| Pitfall | Prevention Phase | Verification |
|---------|------------------|--------------|
| MIDI feedback loop | Phase 1: Core input/output | Test: System ignores own output, verify with loopback routing |
| Pause detection truncation | Phase 1: Pause detection | Test: Record slow/fast playing, verify phrase boundaries |
| Timing corruption | Phase 2: Architecture refactor | Test: MIDI playback during API call maintains accurate timing |
| Callback blocking | Phase 2: Real-time safety | Test: Stress test with rapid MIDI input, use assert_no_alloc |
| Context explosion | Phase 2: Context management | Test: 30-turn session stays under 50% of context limit |
| Concurrent tool deadlock | Phase 1: Concurrency model | Test: Rapid parallel tool calls don't deadlock or corrupt state |
| Streaming playback delay | Phase 3: Streaming implementation | Test: First note plays before full response received |
| Terminal UI corruption | Phase 3: UI improvements | Test: Concurrent MIDI input + streaming output renders cleanly |
| Musical representation mismatch | Phase 2: Music theory layer | Test: LLM receives "C major chord" not "[60, 64, 67]" |
| API latency no feedback | Phase 2: Resilience | Test: 10s API delay shows progress, doesn't appear hung |

## Sources

### Latency and Real-Time Systems
- [How do you optimize latency for Conversational AI?](https://elevenlabs.io/blog/how-do-you-optimize-latency-for-conversational-ai) - MEDIUM confidence
- [Voice AI Latency Benchmarks: What Agencies Need to Know in 2026](https://www.trillet.ai/blogs/voice-ai-latency-benchmarks) - MEDIUM confidence
- [The 300ms rule: Why latency makes or breaks voice AI applications](https://www.assemblyai.com/blog/low-latency-voice-ai) - HIGH confidence
- [Why Real-Time Is the Missing Piece in Today's AI Agents](https://getstream.io/blog/realtime-ai-agents-latency/) - MEDIUM confidence

### MIDI Timing and Technical Issues
- [Solving MIDI Timing Problems](https://www.soundonsound.com/techniques/solving-midi-timing-problems) - HIGH confidence
- [Identifying & Solving PC MIDI & Audio Timing Problems](https://www.soundonsound.com/techniques/identifying-solving-pc-midi-audio-timing-problems) - HIGH confidence
- [MIDI Clock / Timing - Rust Forum](https://users.rust-lang.org/t/midi-clock-timing/90884) - MEDIUM confidence
- [High-precision timers - Tokio Issue #970](https://github.com/tokio-rs/tokio/issues/970) - HIGH confidence

### Pause Detection and Musical Phrase Segmentation
- [Pause concepts for audio segmentation at different semantic levels](https://www.researchgate.net/publication/221571760_Pause_concepts_for_audio_segmentation_at_different_semantic_levels) - MEDIUM confidence
- [Domain-Specific Expectations in Music Segmentation](https://pmc.ncbi.nlm.nih.gov/articles/PMC6680451/) - MEDIUM confidence
- [Barwise Section Boundary Detection in Symbolic Music Using CNNs](https://arxiv.org/html/2509.16566v1) - MEDIUM confidence
- [Neural Network for Musical Data Mining for Phrase Boundary Detection](https://ieeexplore.ieee.org/document/10371997/) - MEDIUM confidence

### LLM Streaming and Interruption Handling
- [Production-Grade Agentic Apps with AG-UI: Real-Time Streaming Guide 2026](https://medium.datadriveninvestor.com/production-grade-agentic-apps-with-ag-ui-real-time-streaming-guide-2026-5331c452684a) - MEDIUM confidence
- [Add Token Streaming and Interruption Handling to Twilio Voice](https://www.twilio.com/en-us/blog/developers/tutorials/product/token-streaming-interruption-handling-twilio-voice-mistral) - HIGH confidence
- [Can you really interrupt an LLM?](https://www.zansara.dev/posts/2025-06-02-can-you-really-interrupt-an-llm/) - MEDIUM confidence
- [How LLMs stream responses - Chrome for Developers](https://developer.chrome.com/docs/ai/streaming) - HIGH confidence

### Context Management and Token Optimization
- [Managing Context in a Conversation Bot with Fixed Token Limits](https://community.openai.com/t/managing-context-in-a-conversation-bot-with-fixed-token-limits/1093181) - MEDIUM confidence
- [LLM Chat History Summarization Guide October 2025](https://mem0.ai/blog/llm-chat-history-summarization-guide-2025) - HIGH confidence
- [Context Window Management: Strategies for Long-Context AI Agents](https://www.getmaxim.ai/articles/context-window-management-strategies-for-long-context-ai-agents-and-chatbots/) - MEDIUM confidence
- [memory-optimized-agent: 42% cost reduction with semantic similarity](https://github.com/connectwithprakash/memory-optimized-agent) - HIGH confidence

### Musical Representation for LLMs
- [Teaching LLMs Music Theory with In-Context Learning and Chain-of-Thought](https://arxiv.org/pdf/2503.22853) - HIGH confidence
- [Large Language Models' Internal Perception of Symbolic Music](https://arxiv.org/html/2507.12808v1) - MEDIUM confidence
- [MIDI-LLaMA: An Instruction-Following Multimodal LLM for Symbolic Music](https://arxiv.org/abs/2601.21740) - HIGH confidence

### Rust Real-Time Audio Best Practices
- [Real Time Audio Processing - Rust Forum](https://users.rust-lang.org/t/real-time-audio-processing/129845) - MEDIUM confidence
- [Basedrop: A garbage collector for real-time audio in Rust](https://micahrj.github.io/posts/basedrop/) - HIGH confidence
- [Rust for Audio Programming in 2025: Libraries, Tools, and Best Practices](https://andrewodendaal.com/rust-audio-programming-ecosystem/) - MEDIUM confidence
- [midir - Cross-platform realtime MIDI processing in Rust](https://github.com/Boddlnagg/midir) - HIGH confidence (official repository)

### MIDI Feedback Loop Prevention
- [Preventing midi feedback loop? - Gearspace](https://gearspace.com/board/music-computers/1311307-preventing-midi-feedback-loop.html) - LOW confidence (community discussion)
- [How to avoid a MIDI feedback loop? - Squarp Forum](https://squarp.community/t/how-to-avoid-a-midi-feedback-loop/8516) - LOW confidence (community discussion)

### Terminal UI and Concurrent Rendering
- [Claude Code Internals, Part 11: Terminal UI](https://kotrotsos.medium.com/claude-code-internals-part-11-terminal-ui-542fe17db016) - MEDIUM confidence
- [Terminal UI flickering, overlapping output - Claude Code Issue](https://github.com/anthropics/claude-code/issues/15875) - MEDIUM confidence

---

*Pitfalls research for: Real-time MIDI-AI music teaching*
*Researched: 2026-02-11*
*Overall confidence: MEDIUM - combination of high-confidence domain knowledge (MIDI timing, real-time audio, LLM streaming) with lower-confidence emerging patterns (MIDI+AI integration, music teaching UX)*
