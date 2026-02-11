# Project Research Summary

**Project:** MidiChat
**Domain:** Real-time MIDI-AI Music Teaching
**Researched:** 2026-02-11
**Confidence:** MEDIUM-HIGH

## Executive Summary

MidiChat is a terminal-based, always-listening AI music teacher that analyzes MIDI keyboard input and provides conversational coaching through Claude. This product combines real-time MIDI processing, asynchronous API communication, and terminal UI rendering—three independent concurrent systems that must coordinate without blocking each other. The recommended approach uses the actor model with Tokio (spawning independent tasks for MIDI monitoring, conversation management, and UI rendering that communicate via message passing), ratatui for terminal UI, and claudius for Claude API integration with streaming support.

The architecture is well-established: concurrent tasks (actors) connected by bounded channels, with pause detection triggering API calls and responses streaming back for both text display and MIDI playback. The critical technical challenges are: (1) detecting musical phrase boundaries without cutting users off mid-performance (adaptive pause detection starting at 1500ms threshold), (2) maintaining MIDI timing accuracy during async API calls (lock-free ring buffers in callbacks, separate timing threads), (3) preventing MIDI feedback loops where the AI responds to its own output (event filtering), and (4) managing LLM context growth as musical data accumulates (compress MIDI to music theory notation, implement sliding window).

Key risks center on real-time audio discipline: MIDI callbacks must be lock-free and allocation-free or events will drop under load. The existing code violates this (uses Mutex locks and Vec allocations in callbacks) and must be refactored early. Secondary risks include context explosion (musical JSON is verbose—hits token limits after 10-15 turns without compression) and poor musical representation (raw MIDI numbers vs music theory concepts reduces teaching effectiveness). These are manageable with proper architecture and music theory layer.

## Key Findings

### Recommended Stack

The stack is mature and battle-tested for this use case. **Tokio 1.46+** provides the async runtime for concurrent MIDI monitoring, API calls, and UI rendering. **ratatui 0.30+** (successor to archived tui-rs) offers sub-millisecond terminal rendering with async compatibility. **crossterm 0.29+** provides cross-platform terminal manipulation with async event streams. **claudius 0.16+** is the most comprehensive Rust SDK for Anthropic's API, with native streaming support and agent framework. **tokio::sync::mpsc** channels enable message passing between actors. **tracing** provides structured logging essential for debugging async flows.

**Core technologies:**
- **Tokio (multi-threaded runtime):** Async runtime for concurrent MIDI, API, UI tasks without blocking
- **ratatui + crossterm:** Modern TUI library (18.2k stars) with immediate-mode rendering and async event handling
- **claudius:** Complete Claude SDK with streaming, tool support, type-safe APIs
- **tokio::sync::mpsc:** Bounded channels for inter-actor messaging with backpressure
- **tracing:** Structured logging with span tracking for async systems

**Critical version notes:** Use dotenvy (not dotenv—unmaintained since 2020, has security advisory). Ratatui 0.30+ required (major API reorganization). Multi-threaded tokio runtime recommended despite slight overhead (handles concurrent I/O more naturally).

### Expected Features

The core value proposition is "always-listening conversational music teacher"—no lesson structure, just play and get intelligent feedback. This requires seamless pause detection, real-time MIDI monitoring, and streaming Claude responses that interleave text with MIDI demonstrations.

**Must have (table stakes):**
- Real-time MIDI input detection — every music teaching tool has this
- Pause/silence detection — users expect automatic "I'm done" triggering
- Note/chord recognition — must identify what was played
- Immediate feedback — standard in AI teaching tools (ROLI, MuseFlow)
- Text theory explanations — table stakes for teaching
- MIDI playback demonstrations — universal in music teaching software
- Practice session continuity — conversation state across turns

**Should have (competitive advantage):**
- Always-listening conversational flow — NO "start recording" button (core differentiator)
- Jazz theory coaching — underserved market (most tools are classical/pop focused)
- Terminal-native interface — musicians already work in terminal, no GUI context switch
- Free-form practice analysis — analyze exploration, not drill completion
- Contextual demonstrations — play examples in user's current key/context
- Multi-chord progression analysis — recognize sequences (ii-V-I, circle of 5ths)

**Defer (v2+):**
- Visual piano roll/staff notation — breaks terminal philosophy, massive complexity
- Session recording/replay — scope creep, shifts from live learning to archival
- Gamification/scoring — reduces intrinsic motivation for jazz learners
- Structured lesson plans — contradicts free-form coaching value prop

**Anti-features to avoid:** Rigid curriculum, drill-based scoring, GUI widgets, voice synthesis (adds latency and complexity).

### Architecture Approach

The standard architecture for this domain is the **actor model**: independent tokio tasks (actors) for MIDI monitoring, conversation management, and terminal UI, coordinated via message passing through bounded mpsc channels. A central orchestrator spawns actors and routes SystemEvent messages between them. MIDI monitoring runs continuously with a pause detector (timer-based, checking elapsed time since last note-off). When pause threshold exceeded, system extracts musical events and sends to conversation manager, which formats them and calls Claude API with full conversation history (stateless API pattern). Responses stream back with text for terminal display and optional MIDI events for playback.

**Major components:**
1. **MIDI Monitor Actor** — runs midir callback, tracks active notes, detects pauses, emits UserFinishedPlaying events
2. **Conversation Manager Actor** — maintains message history, calls Claude API with streaming, parses responses
3. **Terminal UI Actor** — renders with ratatui, handles keyboard input, displays messages/MIDI activity using tokio::select! for non-blocking events
4. **Main Orchestrator** — spawns actors, routes SystemEvents between them, coordinates shutdown
5. **Pause Detector** — integrated into MIDI Monitor, timer-based (1500ms default threshold)

**Critical patterns:**
- **Actor handles:** Each actor has a handle with mpsc sender for command messages
- **Event-driven pause detection:** Timer checks elapsed time since last note-off, emits event on threshold
- **Stateless API with full history:** Claude API requires sending complete conversation history on every request (implement sliding window for long sessions)
- **Async TUI with tokio::select!:** UI event loop handles keyboard, render ticks, and system messages concurrently
- **Lock-free MIDI callback:** Use ringbuf or try_lock pattern, never block in callback

### Critical Pitfalls

1. **Naive pause detection truncates phrases** — Fixed thresholds (e.g., 500ms) cut off slow playing or lag on fast playing. Musical phrasing is context-dependent. **Solution:** Adaptive thresholds starting at 1500ms, adjust based on recent tempo, allow brief pauses within phrases. Start simple, add sophistication if users complain.

2. **MIDI timing corruption during async API calls** — API latency (500-2000ms) causes event buffering. The existing code uses `thread::sleep()` during playback, blocking entire thread and preventing concurrent MIDI input. **Solution:** Separate MIDI I/O into dedicated threads, store events with relative timing (delta between events, not absolute timestamps), use tokio::time::sleep instead of blocking sleep, implement lock-free ring buffer for event collection.

3. **MIDI feedback loop (AI hears itself)** — AI plays notes via MIDI output, which routes back to input (virtual cables, monitoring mode). System responds to its own output, creating infinite loop. **Solution:** Track outgoing note-ons in 100-500ms buffer, filter incoming events that match recently sent notes, use separate virtual ports for input/output, document safe routing patterns.

4. **LLM context explosion from musical data** — Musical JSON is verbose (200+ tokens per chord progression). After 10-15 turns, sending 50KB+ conversation history, hitting token limits and spiking costs. **Solution:** Multi-level memory (immediate: last 2-3 turns full detail, episodic: summarize earlier, semantic: extract patterns), compress MIDI to music theory notation (ABC, roman numerals vs raw numbers), implement sliding window at 50-60% of context limit.

5. **Real-time audio violations in MIDI callback** — Current code locks Mutex and pushes to Vec in midir callback. Under load (fast playing), this blocks/allocates, causing dropped events. **Solution:** Lock-free SPSC ring buffer (single producer from MIDI, single consumer from main thread), use try_push that drops on full rather than blocking, never allocate in callback, verify with assert_no_alloc crate.

6. **Streaming responses not truly streaming** — Implementing LLM streaming but buffering entire response before MIDI playback starts. User sees partial text but doesn't hear music until complete. **Solution:** Design for streaming structured data from start—use newline-delimited JSON events, play complete events as they arrive, implement interrupt/resume pattern for user to stop mid-playback.

## Implications for Roadmap

Based on research, the architecture has clear dependencies and natural phase boundaries. The critical path is: message types → MIDI monitoring with pause detection → Claude conversation with streaming → terminal UI integration. These must be built sequentially due to dependencies. However, once message types are defined, the three actor implementations (MIDI, conversation, terminal) can be built in parallel.

### Suggested Phase Structure

#### Phase 1: Foundation and Core Loop
**Rationale:** Must establish message-passing architecture and prove basic conversational loop before adding sophistication. This phase addresses the highest-risk integration: MIDI pause detection triggering Claude API calls with response display.

**Delivers:**
- SystemEvent message types for inter-actor communication
- MIDI Monitor actor with basic pause detection (fixed 1500ms threshold)
- Conversation Manager actor with Claude API integration
- Terminal UI actor with basic message display
- Main orchestrator connecting all actors
- Working demonstration: play notes → pause → see Claude response

**Addresses features:**
- Real-time MIDI input detection (table stakes)
- Pause/silence detection (table stakes)
- Immediate feedback (table stakes)
- Text theory explanations (table stakes)
- Always-listening conversational flow (key differentiator)

**Avoids pitfalls:**
- MIDI feedback loop (implement event filtering from start)
- Concurrent tool deadlock (design actor handles with proper concurrency from start)
- Naive pause detection (start with researched 1500ms threshold, document need for adaptation)

**Research flag:** Standard patterns—actor model with Tokio is well-documented (Alice Ryhl's blog, ratatui async template). Skip research-phase.

---

#### Phase 2: Real-Time Safety and Context Management
**Rationale:** Phase 1 will reveal MIDI timing issues and demonstrate context growth. Before adding features, fix architectural violations that cause production failures.

**Delivers:**
- Lock-free ring buffer for MIDI callback (replaces Mutex+Vec)
- Separate timing thread for MIDI playback (replaces thread::sleep blocking)
- Conversation history compaction with sliding window
- Music theory layer (convert MIDI numbers to chord/scale names)
- Graceful error handling for API failures (timeouts, rate limits)
- Adaptive pause detection (tune threshold based on user feedback)

**Implements:**
- Real-time audio best practices (lock-free callbacks, no allocations)
- Musical representation layer (pitch class, chord quality, roman numerals)
- Context window management (sliding window at 50-60% limit)

**Avoids pitfalls:**
- MIDI timing corruption (fixed by separating I/O threads)
- Real-time audio violations (fixed by lock-free ring buffer)
- Context explosion (fixed by compression and sliding window)
- Musical representation mismatch (fixed by theory layer)

**Research flag:** Real-time audio in Rust needs careful study (basedrop, midir best practices). Consider `/gsd:research-phase` for MIDI timing implementation.

---

#### Phase 3: Streaming and Progressive Disclosure
**Rationale:** With stable real-time foundation, add streaming to reduce perceived latency and improve conversational feel. This requires coordinating incremental text display with incremental MIDI playback.

**Delivers:**
- Claude API streaming with incremental response parsing
- Progressive MIDI playback (play events as they arrive in stream)
- Interrupt handling (user can stop AI mid-response)
- Proper TUI layout (split screen: MIDI log, conversation, status)
- Visual feedback during API latency ("thinking..." with elapsed time)

**Addresses features:**
- Immediate feedback (reduces perceived latency)
- MIDI playback demonstrations (table stakes, now streaming)
- Terminal-native interface (polished TUI)

**Avoids pitfalls:**
- Streaming responses not truly streaming (addressed by incremental playback design)
- Terminal UI corruption (addressed by proper TUI framework with regions)
- No feedback during API latency (addressed by progress indicators)

**Research flag:** Streaming structured data (JSON events) needs design attention. Standard LLM streaming is text-only; this requires custom protocol.

---

#### Phase 4: Jazz Theory and Musical Intelligence
**Rationale:** With robust technical foundation and streaming UX, add domain expertise that differentiates product in jazz teaching market.

**Delivers:**
- Multi-chord progression sequence detection (ii-V-I, circle of 5ths, turnarounds)
- Musical context tracking (current key, recent progressions, harmonic analysis)
- Contextual MIDI demonstrations (play examples in user's key/context)
- Jazz theory pattern recognition (modal thinking, voice leading, substitutions)
- Enhanced system prompts for jazz coaching

**Addresses features:**
- Jazz theory coaching (key differentiator)
- Free-form practice analysis (competitive advantage)
- Multi-chord progression analysis (competitive advantage)
- Contextual demonstrations (competitive advantage)

**Research flag:** Jazz theory algorithms (chord sequence classification, voice leading analysis) may need domain research if not readily available in libraries.

---

#### Phase 5: Polish and Configuration
**Rationale:** Product is functional; add quality-of-life improvements and configurability based on early user feedback.

**Delivers:**
- Adjustable playback speed for demonstrations
- User-configurable pause sensitivity
- Session context memory (remember earlier conversation)
- MIDI device selection (multiple input/output devices)
- Configuration file management (thresholds, API keys, preferences)
- Comprehensive error messages and validation

**Addresses features:**
- Adjustable playback speed (table stakes)
- Practice session continuity (table stakes)

---

### Phase Ordering Rationale

- **Foundation first (Phase 1):** Cannot build sophisticated features without proving basic actor coordination and API integration works
- **Architecture fixes before features (Phase 2):** Real-time violations will cause production failures; must fix before scaling complexity
- **UX improvements mid-development (Phase 3):** Streaming and polish make system feel responsive; improves developer experience for remaining phases
- **Domain expertise last (Phase 4-5):** Jazz theory intelligence requires stable foundation; add when technical risks are resolved

**Parallelization opportunities:**
- Phase 1: After defining SystemEvent, MIDI Monitor, Conversation Manager, and Terminal UI actors can be built simultaneously
- Phase 4: Progression detection and context tracking are independent and can be parallelized

**Critical path:** Phase 1 → Phase 2 → Phase 3 (must be sequential due to architectural dependencies). Phase 4-5 can be reordered based on user feedback.

### Research Flags

**Phases needing deeper research during planning:**
- **Phase 2 (Real-time safety):** Rust real-time audio is nuanced; research lock-free data structures (ringbuf crate), basedrop garbage collection, assert_no_alloc verification. Timing precision in Tokio may need platform-specific tuning.
- **Phase 4 (Jazz theory):** If no libraries exist for chord sequence classification and voice leading analysis, may need music theory research or expert consultation.

**Phases with standard patterns (skip research-phase):**
- **Phase 1 (Foundation):** Actor model with Tokio is well-documented; ratatui async template provides reference implementation
- **Phase 3 (Streaming):** Standard LLM streaming patterns apply; custom protocol is implementation detail
- **Phase 5 (Polish):** Configuration management and error handling are standard software engineering

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | **HIGH** | All technologies verified with official docs, active GitHub repos, and current crates.io versions. No unknowns. |
| Features | **MEDIUM** | Table stakes and differentiators identified from competitor analysis and MIDI teaching tools. Gap: terminal musician demographic not empirically validated (extrapolation). |
| Architecture | **MEDIUM-HIGH** | Actor model pattern is proven for this use case (multiple examples found). Real-time MIDI best practices are well-documented. Gap: specific integration of MIDI + LLM streaming is novel (few precedents). |
| Pitfalls | **MEDIUM** | High confidence on MIDI timing, real-time audio, LLM streaming (official sources). Medium confidence on MIDI+AI integration patterns (emerging domain). Low confidence on jazz teaching UX (assumptions, not user-validated). |

**Overall confidence:** **MEDIUM-HIGH** — Core technologies and architecture patterns are proven; risks are known and mitigatable. Primary uncertainty is product-market fit (do terminal musicians want this?) and jazz teaching effectiveness (does conversational AI work better than drills?). Technical risks are manageable.

### Gaps to Address

- **Terminal musician product-market fit:** No direct evidence found that terminal users want a TUI music teacher. Closest analogs are terminal music players (termusic, moc). Mitigation: Build minimal Phase 1, validate with target users before investing in Phases 4-5.

- **Always-listening vs explicit triggering:** Assumption that seamless auto-triggering is preferred over "record" button. No user research found. Mitigation: Implement both modes in Phase 1, observe which users prefer.

- **Optimal pause threshold:** Research suggests 1500ms for interactive systems, but musical phrasing varies widely. Mitigation: Start with 1500ms, make configurable in Phase 2, collect telemetry on false positives/negatives.

- **MIDI + LLM streaming protocol:** No precedent found for streaming structured musical data (JSON events) from LLM. Mitigation: Design custom protocol in Phase 3; consider fallback to batch responses if streaming structured data proves problematic.

- **Jazz theory algorithm availability:** Uncertain if libraries exist for chord sequence classification and voice leading analysis in Rust ecosystem. Mitigation: Research during Phase 4 planning; may need to port algorithms from Python (music21) or implement from music theory literature.

- **Long-term context management:** Sliding window loses conversation context after 20-40 turns. May need summarization or episodic memory for extended teaching sessions. Mitigation: Implement basic sliding window in Phase 2, observe whether context loss affects teaching quality, add summarization in later phase if needed.

## Sources

### Primary (HIGH confidence)
- **Stack:** Official docs for tokio, ratatui, crossterm, claudius; GitHub repos with 18k+ stars; crates.io version verification
- **Architecture:** Alice Ryhl's "Actors with Tokio" blog (definitive guide); ratatui async template (reference implementation); Claude Messages API official docs
- **Pitfalls:** Sound on Sound articles (MIDI timing problems); Tokio GitHub issues (high-precision timers); peer-reviewed papers (pause detection in music segmentation); anthropic.com (token streaming and interruption)

### Secondary (MEDIUM confidence)
- **Features:** Competitor analysis (ROLI AI Coach, Melodics, MuseFlow, Synthesia); music teaching platform docs (Piano Marvel, EarMaster)
- **Architecture:** Medium articles (Tokio actor patterns, conversation state management); GitHub repos (async-ratatui, tuichat)
- **Pitfalls:** LogRocket and Medium articles (LLM latency optimization, context management); ArXiv papers (music representation for LLMs, phrase boundary detection)

### Tertiary (LOW confidence)
- **Features:** Assumptions about terminal musician preferences (no empirical data)
- **Pitfalls:** Community forum discussions (Gearspace, Squarp) on MIDI feedback loops; assumptions about jazz learner motivation

---

*Research completed: 2026-02-11*
*Ready for roadmap: yes*
