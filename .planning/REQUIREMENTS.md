# Requirements: MidiChat

**Defined:** 2026-02-11
**Core Value:** Seamless, always-listening MIDI conversation with an AI — play something and get instant feedback without manual triggering

## v1 Requirements

### Conversation Loop

- [x] **LOOP-01**: App continuously monitors MIDI input without manual triggering
- [x] **LOOP-02**: App detects when user stops playing (pause detection)
- [x] **LOOP-03**: When pause detected, app automatically sends musical events to Claude
- [x] **LOOP-04**: Claude's text response streams into terminal in real-time
- [x] **LOOP-05**: Full cycle repeats automatically: play → AI responds → play again — no manual steps
- [x] **LOOP-06**: App drives conversation with Claude API (not passive MCP server)
- [x] **LOOP-07**: Terminal displays flowing conversation (user's playing + AI responses)

## v2 Requirements

### Chord Recognition

- [ ] **CHORD-01**: App displays recognized chord names (Dm7, G7, Cmaj7) from MIDI note groups in terminal
- [ ] **CHORD-02**: App handles single notes, intervals, and common chord qualities (major, minor, dominant, diminished, augmented, sus)
- [ ] **CHORD-03**: Claude receives chord names instead of raw MIDI numbers in conversation context

### AI MIDI Playback

- [x] **PLAY-01**: Claude can play chords on the user's keyboard via tool use (play_chord tool)
- [x] **PLAY-02**: MIDI feedback loop prevention — app ignores its own output so Claude's playback doesn't trigger a new conversation turn
- [x] **PLAY-03**: MIDI playback is non-blocking — text streaming continues without stalling during chord playback
- [x] **PLAY-04**: Terminal UI shows visual indicator when Claude plays a chord (e.g., "Claude played: Dm7")

## v3+ Requirements (Deferred)

### Musical Intelligence

- **MUSC-03**: Detect multi-chord progressions (ii-V-I, circle of fifths)
- **MUSC-04**: Track musical context across conversation (key, recent progressions)
- **MUSC-05**: AI demonstrates examples in user's current key/context

### Jazz Theory

- **JAZZ-01**: Recognize jazz patterns (ii-V-I, turnarounds, backdoor progressions)
- **JAZZ-02**: Map relationships between concepts user already knows
- **JAZZ-03**: Deep theory coaching via Claude's knowledge

### Quality of Life

- **QOL-01**: Session continuity — AI remembers context within a session
- **QOL-02**: Adjustable MIDI playback speed for demonstrations
- **QOL-03**: Custom system prompt configuration
- **QOL-04**: MIDI device selection at runtime

### Sequence Playback

- **SEQ-01**: Claude plays multi-chord sequences with timing (ii-V-I progressions)
- **SEQ-02**: Adjustable playback tempo for demonstrations

## Out of Scope

| Feature | Reason |
|---------|--------|
| Voice/audio output | Text is the interface — fast, scannable, terminal-native |
| Web UI / graphical interface | Terminal-first; no GUI complexity |
| Visual piano roll / staff notation | Breaks terminal philosophy; describe in text instead |
| Multi-user / networked sessions | Single player, local tool |
| Structured lesson plans / curriculum | AI handles pedagogy via system prompts, not rigid structure |
| Session recording / replay | Focus on live interaction; user can record MIDI externally |
| Gamification / scoring | Reduces intrinsic motivation; conversational encouragement instead |
| Ear training drills | Drill-based, not conversational; many dedicated tools exist |
| Metronome / timing correction | MIDI timing is quantized; address timing conversationally |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| LOOP-01 | Phase 2 | ✓ Complete |
| LOOP-02 | Phase 2 | ✓ Complete |
| LOOP-03 | Phase 3 | ✓ Complete |
| LOOP-04 | Phase 3 | ✓ Complete |
| LOOP-05 | Phase 3 | ✓ Complete |
| LOOP-06 | Phase 3 | ✓ Complete |
| LOOP-07 | Phase 3 | ✓ Complete |
| CHORD-01 | Phase 4 | Pending |
| CHORD-02 | Phase 4 | Pending |
| CHORD-03 | Phase 4 | Pending |
| PLAY-01 | Phase 5 | In Progress (primitive: setup_midi_output in 05-01; wiring in 05-03) |
| PLAY-02 | Phase 5 | In Progress (primitive: gate + clear_collector in 05-01; driven in 05-03) |
| PLAY-03 | Phase 5 | In Progress (blocking engine unchanged in 05-01; spawn_blocking in 05-03) |
| PLAY-04 | Phase 5 | Complete |

**Coverage:**
- v1 requirements: 7 total (7 complete)
- v2 requirements: 7 total (0 complete)
- Mapped to phases: 14/14 (100%)
- Unmapped: 0

---
*Requirements defined: 2026-02-11*
*Last updated: 2026-02-13 after v2.0 roadmap creation*
