# Feature Research

**Domain:** AI MIDI Playback (Tool Use) and Chord Recognition - v2 Milestone
**Researched:** 2026-02-13
**Confidence:** MEDIUM

**Context:** This research focuses ONLY on the NEW features for v2 milestone: AI MIDI playback via Claude tool use, and chord recognition/display. Existing v1 features (always-listening, pause detection, Claude integration, terminal UI) are already built.

## Feature Landscape

### Table Stakes (Users Expect These)

Features users assume exist. Missing these = product feels incomplete.

| Feature | Why Expected | Complexity | Notes | Dependencies |
|---------|--------------|------------|-------|--------------|
| Chord name display (basic) | Users need to know what they played | LOW | Just chord symbol (e.g., "Dm7", "Cmaj7") without voicing details. Essential for learning. | MIDI input monitoring (EXISTS) |
| Tool use streaming visibility | Users need to see AI taking action | MEDIUM | Show when Claude calls `play_chord` tool during streaming. Without this, sudden playback feels jarring. | Claude streaming API (EXISTS) |
| Prevent MIDI feedback loops | App shouldn't respond to its own output | MEDIUM | Critical: app monitors MIDI input, but also sends MIDI output via tool use. Must filter out self-generated events. | Tool execution infrastructure |
| Non-blocking chord playback | Text continues while chord plays | LOW | Chord plays in background, conversation flow continues. Standard async pattern. | MIDI output capability (EXISTS) |
| Tool result in conversation | Claude sees confirmation of playback | LOW | Tool result returned to Claude ("Played Dm7") so it can reference what it played. | Tool use implementation |

### Differentiators (Competitive Advantage)

Features that set the product apart. Not required, but valuable.

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| Context-aware chord display | Shows relationship to key/progression | MEDIUM | Instead of just "Dm7", show "ii7 in C major". Jazz students care about function. Requires key detection or context tracking. |
| Voicing-aware playback | Claude specifies inversions/voicings | HIGH | Tool input includes voicing info (root position, 1st inversion, drop-2, etc.). Much more educational. Requires extended tool schema. |
| Fine-grained tool streaming | Parameters stream as generated | LOW | Using `eager_input_streaming: true` shows chord notes streaming in before playback. Perceived latency reduction. Anthropic feature, just needs flag. |
| Chord transition highlighting | Visual indication of voice leading | MEDIUM | Shows how chord tones move between chords. Valuable for jazz education. Requires history tracking. |
| Intent-driven tool use | Claude decides when to demonstrate | LOW | No explicit "play this" command - Claude naturally demonstrates concepts during teaching. Already user preference, just needs good prompting. |

### Anti-Features (Commonly Requested, Often Problematic)

Features that seem good but create problems.

| Feature | Why Requested | Why Problematic | Alternative |
|---------|---------------|-----------------|-------------|
| Sequence/melody playback | "Why just chords?" | Creates timing synchronization complexity, context window explosion with long sequences, unclear pause detection (is AI still playing?). Chords = single event, sequences = state machine. | Chord-only playback. If sequences needed later, separate feature with explicit start/stop. |
| Real-time chord recognition during playing | "Show chords while I play" | 1500ms pause detection conflicts with real-time display. Either show incomplete chords or delay display. Streaming note data to Claude wasteful. | Post-pause chord recognition only. Matches existing conversation flow. |
| Bidirectional MIDI routing | "Let Claude hear what it plays" | Feedback loop nightmare. Claude plays → monitor picks up → formats as user input → Claude responds → plays again → loop. Requires complex state tracking. | One-way output only. Tool execution bypasses monitoring. Simple port filtering. |
| Multiple simultaneous playback | "Play chord progression" | Timing coordination required. Which chord is "now"? How does pause detection work during playback? Conversation flow unclear. | Single chord per tool call. Progressions via sequential tool calls with text between. |
| Automatic chord voicing selection | "Pick the best voicing" | "Best" is subjective (close, open, drop-2, spread). Context-dependent (register, previous chord). Over-engineering for v2. | Claude specifies voicing explicitly in tool input, or use default root position. Let teacher decide. |

## Feature Dependencies

```
Chord Name Display (basic)
    └──requires──> MIDI input monitoring (EXISTS IN V1)

Tool Use Streaming Visibility
    └──requires──> Claude streaming API integration (EXISTS IN V1)

Prevent MIDI Feedback Loops
    └──requires──> MIDI port filtering or event source tracking
    └──requires──> Tool execution outside monitoring path

Tool Result in Conversation
    └──requires──> Tool use implementation (return result to Claude)

Context-Aware Chord Display ──enhances──> Chord Name Display
    └──requires──> Key detection or context tracking
    └──requires──> Chord function analysis (Roman numeral calculation)

Voicing-Aware Playback ──enhances──> AI MIDI Playback
    └──requires──> Extended tool schema (voicing parameter)
    └──requires──> MIDI note calculation for inversions

Fine-Grained Tool Streaming ──enhances──> Tool Use Streaming Visibility
    └──requires──> eager_input_streaming flag in tool definition

Chord Transition Highlighting ──conflicts with──> Real-time recognition
    (Both want to modify display during different phases)
```

### Dependency Notes

- **Prevent MIDI Feedback Loops is foundational:** Must be solved before tool use can work reliably. Without this, first `play_chord` call triggers infinite loop.
- **Tool Use Streaming Visibility before Fine-Grained:** Basic visibility (showing "🎹 Playing chord...") should work before optimizing with fine-grained streaming.
- **Context-Aware Display independent of Playback:** Chord recognition and playback features don't depend on each other. Can implement separately.
- **Voicing-Aware Playback conflicts with simplicity:** Adds significant complexity to tool schema and MIDI calculation. Defer unless user testing shows strong need.

## MVP Definition

### Launch With (v2 - This Milestone)

Minimum viable addition to existing always-listening MIDI app.

- [x] **Chord name display (basic)** — Essential for user to understand what they played. Shows "Dm7" instead of "[60, 64, 67, 72]". Uses existing MIDI event data.
- [x] **AI MIDI playback via tool use** — Core new capability. `play_chord` tool with basic parameters (root, chord type). Claude decides when to demonstrate.
- [x] **Tool use streaming visibility** — Show when Claude calls tool during response. Minimal: "🎹 Playing [chord]..." indicator in terminal UI.
- [x] **Prevent MIDI feedback loops** — Critical reliability feature. Filter out app's own MIDI output from monitoring input. Likely port-based or timestamp-based filtering.
- [x] **Tool result in conversation** — Return "Played Dm7" to Claude so it can reference what it demonstrated. Maintains conversation coherence.

### Add After Validation (v2.x)

Features to add once core tool use works and user feedback collected.

- [ ] **Fine-grained tool streaming** — Set `eager_input_streaming: true` on `play_chord` tool. See parameters stream in. Reduces perceived latency. Easy addition once basic tool use stable.
- [ ] **Voicing display in chord names** — Show "Dm7/F (1st inv)" instead of just "Dm7". Helps users understand what voicing they played. Doesn't require voicing-aware playback yet.
- [ ] **Context-aware chord display** — Show "ii7 in C major" below chord name. Requires key detection. High educational value for jazz students. Research key detection algorithms needed.

### Future Consideration (v3+)

Features to defer until product-market fit is established.

- [ ] **Voicing-aware playback** — Claude specifies inversions in tool input. Requires extended schema, complex MIDI calculation, testing. High complexity, unclear user value without validation.
- [ ] **Chord transition highlighting** — Visual voice leading between chords. Cool for education, but requires significant UI work in terminal. Consider after GUI version.
- [ ] **Multiple tool calls per response** — Claude plays progression with explanatory text between chords. Wait for parallel tool use patterns to stabilize in ecosystem.
- [ ] **Chord quality variations** — Extended chord types (sus, add, altered). Basic maj/min/dom/dim/aug sufficient for MVP. Add when users request specific types.

## Feature Prioritization Matrix

| Feature | User Value | Implementation Cost | Priority |
|---------|------------|---------------------|----------|
| Chord name display (basic) | HIGH | LOW | P1 |
| AI MIDI playback via tool use | HIGH | MEDIUM | P1 |
| Prevent MIDI feedback loops | HIGH | MEDIUM | P1 |
| Tool use streaming visibility | MEDIUM | LOW | P1 |
| Tool result in conversation | MEDIUM | LOW | P1 |
| Fine-grained tool streaming | MEDIUM | LOW | P2 |
| Voicing display in chord names | MEDIUM | MEDIUM | P2 |
| Context-aware chord display | HIGH | HIGH | P2 |
| Voicing-aware playback | MEDIUM | HIGH | P3 |
| Chord transition highlighting | MEDIUM | HIGH | P3 |

**Priority key:**
- P1: Must have for v2 launch (this milestone)
- P2: Should have, add when P1 stable
- P3: Nice to have, future consideration

## Implementation Notes

### Tool Use UX Flow (Based on Official Docs)

**Standard Flow (NOT Fine-Grained):**
1. User plays MIDI → pause detected → conversation sent to Claude
2. Claude streams response: "Let me show you that chord. " (text content)
3. **Stream stops** → `stop_reason: "tool_use"` → tool_use block appears
4. Terminal UI shows: "🎹 Playing Dm7..."
5. Execute `play_chord` tool → MIDI output plays chord
6. Return tool_result to Claude: `{"content": "Played Dm7 (D F A C)"}`
7. Claude continues: "Notice how the minor third gives it that melancholy sound."

**With Fine-Grained Streaming (v2.x):**
1-2. Same
3. Stream continues with tool input appearing incrementally: `{"root": "D", "type": "m7", "notes": [60,` ...
4. Terminal UI updates as parameters stream: "🎹 Playing Dm7..." (before all params received)
5-7. Same

**Key Insight from Research:** Text generation STOPS when tool_use block begins (standard flow). This is why streaming visibility matters - user sees pause, needs indication of what's happening. Fine-grained streaming reduces perceived latency but doesn't let text continue during tool execution.

Source: [Tool use with Claude - Anthropic Docs](https://platform.claude.com/docs/en/docs/build-with-claude/tool-use), [Fine-grained tool streaming](https://platform.claude.com/docs/en/agents-and-tools/tool-use/fine-grained-tool-streaming)

### Chord Recognition Display Patterns

Based on research into existing chord apps ([Chord ai](https://chordai.net/), [iReal Pro](https://www.irealpro.com)):

**Minimal (P1):**
```
You played: Dm7
```

**Voicing-aware (P2):**
```
You played: Dm7/F (1st inversion)
Notes: F A C D
```

**Context-aware (P2):**
```
You played: Dm7
Function: ii7 in C major
Notes: D F A C
```

**Full (P3):**
```
┌─────────────────────────┐
│ Dm7 (ii7 in C major)    │
│ ‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾‾ │
│ Root: D                 │
│ Quality: Minor 7th      │
│ Voicing: 1st inv (3rd)  │
│ Notes: F A C D          │
│                         │
│ Voice Leading:          │
│   From Cmaj7: C↑D E↓F   │
└─────────────────────────┘
```

Start minimal. Add layers based on user feedback.

### Feedback Loop Prevention Strategies

**Port-based (RECOMMENDED for Rust):**
- Open separate MIDI input port (monitoring) and output port (playback)
- Monitor only input port events
- Tool execution writes to output port only
- Simple, reliable, no state tracking needed
- Example: midir crate supports distinct ports

**Timestamp-based:**
- Tag each tool execution with timestamp
- Ignore MIDI events within 100ms of tool execution
- Fragile: timing-dependent, fails if user plays during playback

**Event source tracking:**
- Track tool-generated MIDI events in set
- Ignore events matching tracked set
- Complex: requires exact note matching, cleanup logic

**Recommendation:** Port-based filtering. Existing architecture likely already separates input/output. Tool use just writes to output port, monitoring ignores output port.

Sources: [MIDI feedback prevention - LoopBe1](https://www.nerds.de/en/loopbe1.html), [midifilter - GitHub](https://github.com/dodgyrabbit/midifilter)

## Competitor Feature Analysis

| Feature | Chord ai | iReal Pro | Our Approach (MidiChat v2) |
|---------|----------|-----------|---------------------------|
| Chord recognition | Real-time from audio | Pre-loaded charts | Post-pause from MIDI (matches conversation flow) |
| Display format | Symbol + beat grid | Lead sheet notation | Minimal terminal text (P1), add detail later (P2-P3) |
| Playback | Backing tracks | Chord/track playback | AI-driven single chords (conversational) |
| Education | Pattern detection | Practice loops | Jazz theory teacher responses (unique differentiator) |
| Context awareness | Key detection | Preset key | Planned for P2 (high value for students) |

**Key Differentiation:** MidiChat is conversational, not a reference tool. Chord recognition and playback serve the teaching conversation, not standalone features. This informs "when" features activate (post-pause, Claude-initiated) vs always-on.

## Sources

### Tool Use & Streaming
- [Tool use with Claude - Anthropic Docs](https://platform.claude.com/docs/en/docs/build-with-claude/tool-use)
- [Fine-grained tool streaming - Anthropic Docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/fine-grained-tool-streaming)
- [Introducing advanced tool use - Anthropic Engineering](https://www.anthropic.com/engineering/advanced-tool-use)
- [AI SDK UI: Stream Protocols](https://ai-sdk.dev/docs/ai-sdk-ui/stream-protocol)
- [Streaming Messages - Anthropic API Docs](https://docs.anthropic.com/en/api/messages-streaming)
- [Smooth Text Streaming in AI SDK v5 - Upstash Blog](https://upstash.com/blog/smooth-streaming)

### Chord Recognition & Display
- [Chord ai - AI chord recognition](https://chordai.net/)
- [iReal Pro - Practice Made Perfect](https://www.irealpro.com)
- [Best AI Chord Finder Tools - TopMedia](https://www.topmediai.com/ai-music/ai-chord-identifier/)
- [Chord Symbols - Open Music Theory](https://viva.pressbooks.pub/openmusictheory/chapter/chord-symbols/)
- [Jazz Chord Symbols - Learn Jazz Standards](https://www.learnjazzstandards.com/blog/learning-jazz/jazz-theory/voice-it-right-understanding-jazz-chord-symbols/)

### MIDI Feedback Prevention
- [MIDI feedback loop prevention - LoopBe1](https://www.nerds.de/en/loopbe1.html)
- [midifilter - GitHub](https://github.com/dodgyrabbit/midifilter)
- [Filter MIDI channels - Bome Forum](https://forum.bome.com/t/filter-exclude-all-channels-on-virtual-bmt-port-except-for-channel-5/6625)
- [Disable MIDI input monitoring - Cakewalk Discuss](https://discuss.cakewalk.com/topic/4742-midi-disable-input-monitoring/)

### Music Theory & Voicing
- [Chord Inversions - Hooktheory](https://www.hooktheory.com/blog/chord-inversions/)
- [Chord Voicing - Music Theory Academy](https://www.musictheoryacademy.com/understanding-music/chord-inversions/)
- [Figured Bass Inversion Symbols](https://musictheory.pugetsound.edu/mt21c/FiguredBassInversionSymbols.html)

---
*Feature research for: AI MIDI Playback (Tool Use) and Chord Recognition - v2 Milestone*
*Researched: 2026-02-13*
*Confidence: MEDIUM - Tool use patterns verified with official Anthropic docs (HIGH). Chord display conventions from established apps (MEDIUM). MIDI feedback prevention from community forums (MEDIUM). No production examples of exactly this combination found.*
