# Project Research Summary

**Project:** MidiChat v2 — Tool Use and Chord Recognition
**Domain:** AI-Powered MIDI Music Education Application
**Researched:** 2026-02-13
**Confidence:** HIGH

## Executive Summary

MidiChat v2 adds two transformative capabilities to the existing always-listening MIDI conversation app: Claude-driven MIDI playback via tool use, and intelligent chord recognition with display. The existing v1 foundation (actor-based architecture with Tokio, claudius 0.16.0 streaming, midir MIDI monitoring, ratatui terminal UI) provides a solid platform that requires minimal changes. The key technical insight is that claudius 0.16.0 already supports tool use through streaming events (ContentBlockStart, InputJsonDelta, ContentBlockStop), requiring only the addition of schemars for JSON schema generation and music-note for chord identification.

The recommended approach treats tool execution as a synchronous inline operation within the streaming loop, not a separate async actor. When Claude decides to demonstrate a chord, the streaming loop receives ToolUse events, accumulates the JSON input, executes the MIDI playback directly via play_musical_events(), and returns a tool_result to continue the conversation. Chord recognition runs as a pure function in two locations: Terminal UI for immediate display ("You played: Dm7"), and Conversation Manager to enrich Claude's input with human-readable chord context. This dual-purpose pattern avoids architectural complexity while delivering immediate user value.

The primary risk is MIDI feedback loops where Claude's output is captured as user input, creating an infinite cycle. This is prevented through port separation (distinct input and output MIDI connections) or source tracking flags. Secondary risks include missing tool use stream events (must handle ALL ContentBlockDelta variants, not just TextDelta), incomplete tool loops (must send tool_result back to Claude), and blocking I/O stuttering the streaming display (wrap MIDI output in spawn_blocking). All risks have well-documented mitigation strategies from official Claude API documentation and existing production patterns.

## Key Findings

### Recommended Stack

The v2 milestone requires only two new dependencies: schemars 1.2.1 for generating JSON schemas from Rust types, and music-note 0.1.12 for MIDI note to chord name conversion. No upgrade of existing dependencies is needed.

**Core technologies:**
- **schemars 1.2.1**: JSON Schema generation from Rust types — Official tool for auto-generating schemas that match serde serialization; enables type-safe tool definitions for Claude API via `#[derive(JsonSchema)]` on tool input structs
- **music-note 0.1.12**: MIDI chord recognition — Direct API for chord identification from MIDI note arrays with `Chord::from_midi()`, returns chord names like "Dm7" or "C/E" for inversions; purpose-built for this exact use case with active maintenance
- **claudius 0.16.0**: (Already present, NO upgrade needed) — Existing version fully supports tool use via ToolUnionParam::CustomTool and streaming events; v0.18.0 available but not required
- **serde_json 1.0**: (Already present) — Sufficient for tool schema definitions and value manipulation
- **tokio 1.46**: (Already present) — Async runtime for claudius tool callbacks and spawn_blocking for MIDI I/O

**Integration pattern:** Tool schemas defined with schemars derive macros → passed to claudius as ToolParam with serde_json::Value → tool input streamed via InputJsonDelta events → parsed and executed inline → music-note identifies chord names for both display and Claude context enrichment.

### Expected Features

Research distinguishes between table stakes (users expect), differentiators (competitive advantage), and anti-features (commonly requested but problematic). The MVP focuses on the five P1 features that deliver core value without over-engineering.

**Must have (table stakes):**
- **Chord name display (basic)** — Users need to know what they played; just chord symbol like "Dm7" without voicing details (essential for learning)
- **Tool use streaming visibility** — Show when Claude calls play_chord tool during streaming; without this, sudden playback feels jarring
- **Prevent MIDI feedback loops** — Critical reliability feature; app monitors input but also sends output via tools, must filter self-generated events
- **Non-blocking chord playback** — Chord plays in background while conversation continues (standard async pattern)
- **Tool result in conversation** — Claude sees confirmation of playback ("Played Dm7") so it can reference what it demonstrated

**Should have (competitive differentiators):**
- **Fine-grained tool streaming** — Set eager_input_streaming: true to show parameters streaming in before playback (reduces perceived latency, Anthropic feature)
- **Context-aware chord display** — Show "ii7 in C major" instead of just "Dm7"; requires key detection, high educational value for jazz students
- **Voicing-aware playback** — Claude specifies inversions/voicings in tool input (root position, drop-2, etc.); much more educational but high complexity

**Defer (v2+):**
- **Sequence/melody playback** — Chords = single event, sequences = state machine with timing complexity and context window explosion
- **Real-time chord recognition during playing** — Conflicts with 1500ms pause detection; post-pause only matches conversation flow
- **Bidirectional MIDI routing** — Feedback loop nightmare requiring complex state tracking; one-way output sufficient

### Architecture Approach

Integration leverages the existing actor architecture (MIDI Monitor → Conversation Manager → Terminal UI via mpsc channels). New functionality slots into existing actors rather than adding new ones, minimizing architectural changes.

**Major components:**
1. **Conversation Manager (enhanced)** — Owns tool use loop within existing Claude streaming; handles ContentBlockStart/Delta/Stop events, accumulates InputJsonDelta into complete JSON, executes MIDI playback synchronously via direct call to play_musical_events(), constructs tool_result blocks, and continues streaming
2. **Chord Recognition (new pure function)** — src/chord.rs provides recognize_chords_in_events() called from two locations: Terminal UI for display and Conversation Manager for enriching Claude input; pattern-matches MIDI intervals against known chord structures, detects inversions by trying all rotations
3. **MIDI Output (existing, newly wired)** — midi.rs play_musical_events() already exists but wasn't connected to actors; passed as MidiOutputConnection to Conversation Manager for direct synchronous calls during tool execution (Option A: simple, no new actor needed)

**Data flow:** User plays → MIDI Monitor detects pause → UserFinishedPlaying event → Conversation Manager receives event → recognize chords → format for Claude including chord names → stream API call with tool definition → Claude streams text + ToolUse blocks → accumulate InputJsonDelta → ContentBlockStop triggers synchronous play_musical_events() → add tool_result to history → stream continues with Claude's follow-up text → Terminal UI displays complete response.

**Critical pattern:** Tool execution is synchronous and inline within the streaming loop, not spawned as separate task. MIDI playback blocks for 200-2000ms (acceptable for chord duration) wrapped in spawn_blocking to avoid stuttering terminal display. Stream processing naturally pauses waiting for tool completion, then continues when tool_result is added to history.

### Critical Pitfalls

The research identified nine specific pitfalls with concrete prevention strategies. The top five that directly impact core functionality:

1. **MIDI Feedback Loop (Claude Hears Its Own Output)** — Claude plays chord via output → monitor picks it up as input → sends to Claude as "user played this" → infinite loop. **Prevention:** Use separate virtual MIDI ports for input vs. output, OR track is_outputting flag with AtomicBool to gate input processing. **Must address in MIDI output implementation phase.**

2. **Missing Tool Use Stream Events** — Current code only handles TextDelta, silently drops ToolUse events in `_ => {}` catch-all. **Prevention:** Explicitly match ContentBlockStart (track block type), ContentBlockDelta::InputJsonDelta (accumulate JSON string), ContentBlockStop (parse complete JSON and execute tool). **Critical for tool use phase.**

3. **No Tool Result Response (Conversation Breaks)** — Execute tool but forget to send tool_result back → Claude never responds → dead air. **Prevention:** Implement full multi-turn loop: tool_use → tool_result → final response; add tool_result block to history before stream continues. **Critical for tool use phase.**

4. **Blocking MIDI I/O Stalls Streaming Display** — MIDI output is blocking I/O; calling in streaming loop blocks for 50-200ms → text stutters → poor UX. **Prevention:** Wrap play_musical_events() in tokio::task::spawn_blocking OR use separate MIDI output actor. **Must address in MIDI output implementation.**

5. **Inversion Detection Missing (Voicing Confusion)** — User plays C/E (first inversion), system identifies "E minor" (lowest note as root) → wrong analysis. **Prevention:** Calculate intervals, try all rotations to find root position, detect inversion number; distinguish root position vs. 1st/2nd inversion in display. **Must address in chord recognition phase.**

**Additional pitfalls to watch:**
- Partial JSON during max_tokens truncation (check stop_reason, handle incomplete tool input gracefully)
- Enharmonic confusion (C# vs Db depends on key context; show both spellings or track key signature)
- Single notes misidentified as chords (handle 1-note, 2-note intervals separately from 3+ note chords)

## Implications for Roadmap

Based on research, the v2 milestone naturally divides into three sequential phases with clear dependencies:

### Phase 1: Chord Recognition and Display
**Rationale:** Zero dependencies on other new features; pure function with immediate user value; de-risks complex music theory before adding tool use complexity. Proves chord recognition algorithms work correctly (including inversions) before they become part of Claude's input context.

**Delivers:**
- src/chord.rs with recognize_chords_in_events(), recognize_chord(), ChordInfo types
- Terminal UI displays "You played: Dm7" after pause detection
- Handles inversions correctly (C/E displays as "C major (1st inversion)")
- Handles edge cases (single notes, intervals, clusters)

**Addresses features:**
- Chord name display (basic) — P1 table stakes
- Lays groundwork for context-aware chord display (P2 differentiator)

**Avoids pitfalls:**
- Inversion detection missing (implement interval-based recognition from start)
- Single notes as chords (distinguish 1-note, 2-note, 3+ note events)
- Enharmonic confusion (show both spellings for black keys initially)

**Research flag:** Skip additional research — chord recognition algorithm is well-documented, standard pattern matching against intervals.

### Phase 2: MIDI Output and Tool Use Integration
**Rationale:** Core new capability requiring careful stream event handling; builds on proven chord recognition to enrich Claude's context; most complex phase due to tool use loop and streaming integration.

**Delivers:**
- MIDI output connection wired to Conversation Manager
- Tool definition (play_chord) with schemars-generated JSON schema
- Complete tool use loop: ContentBlockStart → InputJsonDelta accumulation → ContentBlockStop → execute tool → tool_result → stream continues
- Chord recognition integrated into Claude input (format_musical_events_as_json enhanced)
- Non-blocking MIDI playback via spawn_blocking

**Uses stack elements:**
- schemars for PlayChordInput schema generation
- claudius ContentBlockDelta variants (InputJsonDelta, ContentBlockStart/Stop)
- tokio::task::spawn_blocking for non-blocking MIDI I/O

**Implements architecture:**
- Conversation Manager tool use loop (inline synchronous execution)
- MIDI Output wiring (direct call, Option A from architecture research)

**Addresses features:**
- AI MIDI playback via tool use — P1 table stakes
- Tool use streaming visibility — P1 table stakes
- Tool result in conversation — P1 table stakes
- Non-blocking chord playback — P1 table stakes
- Prevent MIDI feedback loops — P1 table stakes (critical reliability)

**Avoids pitfalls:**
- MIDI feedback loop (separate input/output ports or source tracking flag)
- Missing tool use stream events (handle ALL ContentBlockDelta variants)
- No tool result response (implement complete multi-turn loop)
- Blocking MIDI I/O stalls streaming (spawn_blocking wrapper)
- Partial JSON during max_tokens (check stop_reason, defensive parsing)

**Research flag:** Needs careful validation against official Claude docs — tool use loop is complex with many event types. Reference claudius 0.16.0 streaming examples and Anthropic's tool use implementation guide. Medium risk due to event handling complexity.

### Phase 3: Enhanced Features and Polish
**Rationale:** Builds on proven core functionality; adds competitive differentiators once tool use is stable; requires user feedback to validate value.

**Delivers:**
- Fine-grained tool streaming (eager_input_streaming: true flag)
- Voicing display in chord names ("Dm7/F (1st inv)" vs just "Dm7")
- Potential: Context-aware chord display ("ii7 in C major") if key detection researched

**Addresses features:**
- Fine-grained tool streaming — P2 differentiator
- Voicing display in chord names — P2
- Context-aware chord display — P2 (high educational value)

**Research flag:** Context-aware chord display may need `/gsd:research-phase` for key detection algorithms. Fine-grained tool streaming is well-documented (Anthropic feature flag). Standard patterns otherwise.

### Phase Ordering Rationale

**Why Chord Recognition first:**
- No dependencies on tool use or MIDI output
- De-risks music theory algorithms before they affect Claude's understanding
- Immediate user value (see what you played)
- Proves inversion detection works before it becomes critical for teaching
- Pure function = easy to test and validate

**Why Tool Use second:**
- Depends on working MIDI output (chord recognition optional but beneficial)
- Most complex integration (stream event handling, multi-turn conversation)
- High risk = tackle when team is fresh, avoid stacking on other unknowns
- Enables core value proposition (Claude can demonstrate chords)
- Must solve MIDI feedback loop in this phase (critical for reliability)

**Why Enhanced Features last:**
- Requires core tool use working and stable
- Depends on user feedback to validate value (context-aware display, voicing notation)
- Can be deferred if timeline pressure
- Incremental improvements vs. foundational capabilities

**Dependency chain:**
```
Phase 1: Chord Recognition (standalone)
    ↓
Phase 2: Tool Use + MIDI Output (uses Phase 1 chord names for Claude context enrichment)
    ↓
Phase 3: Enhanced Features (builds on Phase 1 recognition + Phase 2 tool use)
```

**Pitfall mitigation by phase:**
- Phase 1 addresses: Inversion detection, single note handling, enharmonic spelling
- Phase 2 addresses: MIDI feedback loop, missing stream events, tool result response, blocking I/O, partial JSON
- Phase 3 addresses: UX polish, educational value, perceived latency

### Research Flags

**Phases needing deeper research during planning:**
- **Phase 2 (Tool Use):** Complex stream event handling; reference official Anthropic docs heavily; validate against claudius 0.16.0 examples; test all event types explicitly
- **Phase 3 (Context-Aware Display):** IF implementing key detection, needs algorithm research (circle of fifths, weighted note histogram); consider deferring to v2.1 if complex

**Phases with standard patterns (skip research-phase):**
- **Phase 1 (Chord Recognition):** Well-documented algorithm (interval pattern matching); existing Rust examples in music-note library; pure function with no external integrations
- **Phase 3 (Fine-Grained Streaming):** Anthropic feature flag, documented in official API; just set eager_input_streaming: true

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | schemars and music-note are purpose-built for this use case; claudius 0.16.0 confirmed to support tool use; no version conflicts; official docs available |
| Features | HIGH | Table stakes clearly identified from Anthropic docs and existing MIDI apps; anti-features validated against common pitfalls in community forums; MVP scope well-defined |
| Architecture | HIGH | Integration points map cleanly to existing v1 architecture; tool use loop documented in official Claude API guides; inline execution pattern validated in multiple examples |
| Pitfalls | HIGH | All critical pitfalls have concrete prevention strategies from official sources; MIDI feedback loop solution is standard (port separation); tool use patterns verified with Anthropic docs |

**Overall confidence:** HIGH

The research benefits from excellent official documentation (Anthropic tool use guides, schemars/music-note API docs) and a mature existing codebase (v1 architecture is proven). The primary unknowns are execution details (exact event handling sequence, timing of tool callbacks) but these are well-covered in official examples. No novel integrations or unproven technologies required.

### Gaps to Address

**Key detection for context-aware chord display:**
- Research shows this is high educational value but complex (requires tracking note frequency, circle of fifths logic, or explicit user specification)
- Decision point: Defer to Phase 3 or later based on implementation cost during planning
- Fallback: Show enharmonic spellings (C#/Db) or let Claude infer key from conversation context

**Voicing-aware playback schema:**
- Research identifies this as high complexity (extended tool schema, MIDI note calculation for inversions)
- Unclear if users want Claude to specify voicings vs. just root position chords
- Decision point: Validate need with early user feedback before implementing
- May defer to v3+ if not strongly requested

**Fine-grained tool streaming UX:**
- Research shows this is easy to implement (flag on tool definition) but unclear if parameter streaming improves perceived latency for chord playback
- Decision point: Test with and without during Phase 2, promote to Phase 3 if beneficial
- Low cost to add, but may not be noticeable for simple chord parameters

## Sources

### Primary (HIGH confidence)

**Tool Use & Streaming:**
- [Tool use with Claude - Anthropic Docs](https://platform.claude.com/docs/en/docs/build-with-claude/tool-use) — Official tool use implementation patterns
- [Streaming Messages - Anthropic API Docs](https://docs.anthropic.com/en/api/messages-streaming) — MessageStreamEvent types and flow
- [Fine-grained tool streaming - Anthropic Docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/fine-grained-tool-streaming) — eager_input_streaming flag
- [How to implement tool use - Anthropic Docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/implement-tool-use) — Complete tool loop examples

**Stack:**
- [claudius docs.rs 0.16.0](https://docs.rs/claudius/0.16.0/claudius/) — MessageStreamEvent, ContentBlockDelta, ToolParam API
- [claudius crates.io](https://crates.io/crates/claudius) — Version confirmation, feature support
- [schemars docs.rs](https://docs.rs/schemars/latest/schemars/) — JsonSchema derive macro, serde compatibility
- [music-note docs.rs](https://docs.rs/music-note/latest/music_note/) — Chord::from_midi(), to_string() API

**Architecture:**
- [Actors with Tokio - Alice Ryhl](https://ryhl.io/blog/actors-with-tokio/) — Used in Phase 1, actor pattern guidance
- [Bridging with sync code | Tokio](https://tokio.rs/tokio/topics/bridging) — spawn_blocking for MIDI I/O
- Existing codebase: Phase 1-3 v1 implementation (actor channels, streaming integration)

### Secondary (MEDIUM confidence)

**Features & UX:**
- [Chord ai](https://chordai.net/) — Chord recognition display patterns in production app
- [iReal Pro](https://www.irealpro.com) — Chord notation conventions, practice loop UX
- [Jazz Chord Symbols - Learn Jazz Standards](https://www.learnjazzstandards.com/blog/learning-jazz/jazz-theory/voice-it-right-understanding-jazz-chord-symbols/) — Chord notation standards
- [Open Music Theory - Chord Symbols](https://viva.pressbooks.pub/openmusictheory/chapter/chord-symbols/) — Theory notation reference

**Pitfalls:**
- [LoopBe1 - Virtual MIDI Driver](https://www.nerds.de/en/loopbe1.html) — MIDI feedback prevention mechanisms
- [Sequential Support - MIDI Feedback Loops](https://support.sequential.com/hc/en-gb/articles/12826311546642-Troubleshooting-MIDI-Feedback-Loops) — Community troubleshooting patterns
- [The Hidden Bottleneck: Blocking in Async Rust](https://cong-or.xyz/blocking-async-rust) — Performance analysis of blocking I/O

**Chord Recognition:**
- [chord-recognition GitHub Topics](https://github.com/topics/chord-recognition) — Algorithm examples and implementations
- [rust-music-theory library](https://github.com/ozankasikci/rust-music-theory) — Reference implementation (chord ID not implemented, roadmap item)
- [Chord Inversions - Hooktheory](https://www.hooktheory.com/blog/chord-inversions/) — Inversion detection theory

---
*Research completed: 2026-02-13*
*Ready for roadmap: yes*
