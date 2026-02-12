# Requirements: MidiChat

**Defined:** 2026-02-11
**Core Value:** Seamless, always-listening MIDI conversation with an AI — play something and get instant feedback without manual triggering

## v1 Requirements

### Conversation Loop

- [x] **LOOP-01**: App continuously monitors MIDI input without manual triggering
- [x] **LOOP-02**: App detects when user stops playing (pause detection)
- [ ] **LOOP-03**: When pause detected, app automatically sends musical events to Claude
- [ ] **LOOP-04**: Claude's text response streams into terminal in real-time
- [ ] **LOOP-05**: Full cycle repeats automatically: play → AI responds → play again — no manual steps
- [ ] **LOOP-06**: App drives conversation with Claude API (not passive MCP server)
- [ ] **LOOP-07**: Terminal displays flowing conversation (user's playing + AI responses)

## v2 Requirements

### Musical Understanding

- **MUSC-01**: Display recognized chords/notes in human-readable format
- **MUSC-02**: AI plays MIDI demonstrations back to user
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
| LOOP-03 | Phase 3 | Pending |
| LOOP-04 | Phase 3 | Pending |
| LOOP-05 | Phase 3 | Pending |
| LOOP-06 | Phase 3 | Pending |
| LOOP-07 | Phase 3 | Pending |

**Coverage:**
- v1 requirements: 7 total
- Mapped to phases: 7
- Unmapped: 0

---
*Requirements defined: 2026-02-11*
*Last updated: 2026-02-11 after roadmap creation*
