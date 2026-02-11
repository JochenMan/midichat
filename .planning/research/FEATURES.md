# Feature Research

**Domain:** Real-time MIDI-AI Music Teaching
**Researched:** 2026-02-11
**Confidence:** MEDIUM

## Feature Landscape

### Table Stakes (Users Expect These)

Features users assume exist. Missing these = product feels incomplete.

| Feature | Why Expected | Complexity | Notes |
|---------|--------------|------------|-------|
| Real-time MIDI input detection | Core to any MIDI teaching tool — users expect software to "hear" what they play | LOW | Already implemented via midir |
| Pause/silence detection | Every modern MIDI practice app waits for user to finish before responding | MEDIUM | Need to detect when user stops playing (timing threshold) |
| Note/chord recognition | Table stakes for music teaching — must identify what was played | MEDIUM | Existing chord collapsing provides foundation |
| Immediate feedback | All surveyed AI teachers (ROLI, Artie, MuseFlow) provide instant feedback on playing | MEDIUM | Claude API latency will be bottleneck |
| Text-based theory explanations | Standard in all music teaching software — explain what user played | LOW | Claude excels at this |
| MIDI playback/demonstrations | Teaching tools universally use playback to demonstrate concepts | LOW | Already implemented via play_events |
| Practice session continuity | Users expect software to remember context within a session | MEDIUM | Need conversation state management |
| Adjustable playback speed | Standard in all MIDI teaching software for demonstration clarity | MEDIUM | Timing control for play_events |

### Differentiators (Competitive Advantage)

Features that set the product apart. Not expected, but valued.

| Feature | Value Proposition | Complexity | Notes |
|---------|-------------------|------------|-------|
| Always-listening conversational flow | No "start recording" button — just play and AI responds naturally | HIGH | Core differentiator vs rigid lesson apps |
| Jazz theory coaching | Most MIDI teachers focus on classical/pop; jazz theory (ii-V-I, modal thinking) is underserved | MEDIUM | Leverage Claude's music theory knowledge |
| Terminal-native interface | Musicians already in terminal; no context switching to GUI | LOW | Builds on Unix philosophy, scriptable |
| Free-form practice analysis | Instead of "complete this drill," analyze what user is exploring | HIGH | Requires sophisticated pattern recognition + Claude interpretation |
| Contextual demonstrations | AI plays examples in user's current key/progression context | MEDIUM | Must track musical context across conversation |
| Progression relationship mapping | Connect what user plays to theory concepts (e.g., "that's a backdoor ii-V") | MEDIUM | Claude can identify, need to structure context |
| No lesson plan rigidity | Adaptive conversation, not fixed curriculum — follow user's exploration | LOW | System prompt design |
| Multi-chord progression analysis | Recognize sequences (e.g., circle of 5ths workout) vs single events | MEDIUM | Build on existing chord collapsing |

### Anti-Features (Commonly Requested, Often Problematic)

Features that seem good but create problems.

| Feature | Why Requested | Why Problematic | Alternative |
|---------|---------------|-----------------|-------------|
| Visual piano roll / staff notation | "Professional tools show notation" | Breaks terminal-native philosophy; increases complexity massively | Describe notes/chords in text; focus on theory over visual reading |
| Session recording/replay | "I want to review my practice" | Scope creep; shifts focus from live learning to archival | Emphasize live interaction; user can record MIDI externally if needed |
| Gamification/scoring | "Apps like Melodics have points" | Reduces intrinsic motivation; jazz exploration is non-linear | Conversational encouragement from Claude instead |
| Structured lesson plans | "Like Piano Marvel's curriculum" | Contradicts core value of fluid conversation; users can get this elsewhere | Free-form coaching that adapts to what user plays |
| Multi-user/networked mode | "Practice with friends" | Massive architectural complexity; unclear value for solo practice tool | Keep single-player; focus on quality of AI interaction |
| Voice/audio AI responses | "Make it speak to me" | Adds latency, complexity; terminal musicians want text | Text is fast, scannable, and terminal-native |
| Ear training drills | "Play this back to me" | Drill-based, not conversational; many dedicated tools exist | Focus on theory understanding and free play analysis |
| Metronome/timing correction | "Fix my rhythm" | MIDI timing is already quantized; rhythm teaching needs different UX | Address timing in conversational feedback, not strict correction |

## Feature Dependencies

```
Always-listening mode
    └──requires──> Pause detection
    └──requires──> MIDI input (existing)

Free-form practice analysis
    └──requires──> Chord recognition (existing)
    └──requires──> Progression sequence detection
    └──requires──> Claude integration

Contextual demonstrations
    └──requires──> Musical context tracking
    └──requires──> MIDI playback (existing)
    └──requires──> Key/progression state

Conversational loop
    └──requires──> Always-listening mode
    └──requires──> Claude integration
    └──requires──> Terminal chat interface
    └──requires──> Immediate feedback

Jazz theory coaching
    └──enhances──> Free-form practice analysis
    └──requires──> Claude integration
    └──enhances──> Contextual demonstrations

Multi-chord progression analysis
    └──enhances──> Free-form practice analysis
    └──requires──> Chord recognition (existing)
```

### Dependency Notes

- **Always-listening mode requires Pause detection:** Can't auto-respond without knowing when user finished playing
- **Free-form practice analysis requires Progression sequence detection:** Single-chord recognition insufficient for jazz patterns (ii-V-I, circle of 5ths)
- **Contextual demonstrations require Musical context tracking:** Must remember current key, last progression to demonstrate in context
- **Conversational loop requires Always-listening mode:** The "seamless conversation" value prop depends on automatic listening
- **Jazz theory coaching enhances Free-form practice analysis:** Domain expertise makes pattern recognition more valuable

## MVP Definition

### Launch With (v1)

Minimum viable product — what's needed to validate the "always-listening AI music teacher" concept.

- [ ] Always-listening mode with pause detection — Core differentiator; validates concept
- [ ] Claude integration driving conversation loop — No AI, no product
- [ ] Terminal chat interface with MIDI activity log — Need to see conversation + what was played
- [ ] Basic note/chord recognition (leverage existing) — Must know what user played
- [ ] Text theory feedback from Claude — Table stakes for teaching
- [ ] MIDI playback demonstrations — Table stakes for musical teaching
- [ ] Single-event analysis (play chord → get feedback) — Foundation before sequences

### Add After Validation (v1.x)

Features to add once core conversational loop proves valuable.

- [ ] Multi-chord progression sequence detection — Elevates from "chord identifier" to "practice coach"
- [ ] Musical context tracking (key, recent progressions) — Enables more sophisticated feedback
- [ ] Contextual MIDI demonstrations — Play examples in user's key/context
- [ ] Jazz theory pattern recognition (ii-V-I, turnarounds, etc.) — Target user's specific learning goal
- [ ] Adjustable demonstration playback speed — Quality of life for complex examples
- [ ] Session context memory — Remember what was discussed/played earlier in session

### Future Consideration (v2+)

Features to defer until product-market fit is established.

- [ ] Custom system prompt configuration — Let users tune AI personality/teaching style
- [ ] MIDI-out device selection — Currently hardcoded; allow multiple output devices
- [ ] Drill mode (if requested) — Optional structured exercises, but not default flow
- [ ] Export conversation logs — If users want to save insights
- [ ] Multi-language support — Low priority for v1 musician audience

## Feature Prioritization Matrix

| Feature | User Value | Implementation Cost | Priority |
|---------|------------|---------------------|----------|
| Always-listening mode | HIGH | MEDIUM | P1 |
| Pause detection | HIGH | MEDIUM | P1 |
| Claude integration | HIGH | MEDIUM | P1 |
| Terminal chat interface | HIGH | LOW | P1 |
| Chord recognition | HIGH | LOW (exists) | P1 |
| Text theory feedback | HIGH | LOW | P1 |
| MIDI demonstrations | HIGH | LOW (exists) | P1 |
| Progression sequence detection | HIGH | MEDIUM | P2 |
| Musical context tracking | MEDIUM | MEDIUM | P2 |
| Contextual demonstrations | MEDIUM | MEDIUM | P2 |
| Jazz theory patterns | HIGH | LOW | P2 |
| Adjustable playback speed | LOW | MEDIUM | P2 |
| Session memory | MEDIUM | MEDIUM | P2 |
| Custom system prompts | LOW | LOW | P3 |
| MIDI device selection | LOW | MEDIUM | P3 |
| Drill mode | LOW | HIGH | P3 |
| Export logs | LOW | LOW | P3 |

**Priority key:**
- P1: Must have for launch (validates core concept)
- P2: Should have, add when possible (elevates from MVP to compelling product)
- P3: Nice to have, future consideration (feature requests after PMF)

## Competitor Feature Analysis

| Feature | Melodics / MuseFlow | ROLI AI Coach | Synthesia | MidiChat Approach |
|---------|---------------------|---------------|-----------|-------------------|
| **MIDI input** | Yes, structured lessons | Yes + camera tracking | Yes, game-like | Yes, always-listening |
| **Real-time feedback** | Note accuracy + timing | Hand position + playing | Note correctness | Conversational theory analysis |
| **Teaching style** | Rigid lesson progression | Adaptive but lesson-based | Follow-along game | Free-form conversation |
| **Theory explanations** | Minimal (drill-focused) | Some, lesson context | None | Deep theory via Claude |
| **Demonstrations** | Play-along tracks | AI demonstrates techniques | MIDI playback | Contextual MIDI examples |
| **Jazz focus** | Limited (genre option) | Classical/pop bias | None | Core use case |
| **Interface** | GUI (desktop/mobile) | GUI + hardware camera | GUI (desktop/mobile) | Terminal-native |
| **Practice mode** | Structured exercises | Guided lessons | Free play (no feedback) | Coached free play |
| **Progression tracking** | Scores, levels, unlocks | Progress through lessons | Song completion | Conversation continuity |

**Key differentiators vs competition:**
1. **Conversational, not drill-based:** Competitors use rigid lesson structures; MidiChat adapts to free exploration
2. **Jazz theory depth:** Most tools are classical/pop; jazz harmony is underserved
3. **Terminal interface:** All competitors are GUI-heavy; terminal is unique positioning
4. **Always-listening:** No "start lesson" button; seamless play → feedback flow
5. **Claude-powered insights:** Deeper theory explanations than drill-based competitors

## Research Sources & Confidence

### HIGH Confidence (Multiple sources + official docs)
- Real-time MIDI feedback is table stakes (ROLI, Melodics, MuseFlow, Synthesia all implement)
- Pause/silence detection is standard (Midiano, PianoBooster explicitly document)
- MIDI playback demonstrations are universal (all surveyed platforms)
- Text theory explanations are expected (EarMaster, MidiStickers, teaching platforms)

### MEDIUM Confidence (Multiple web sources, not yet verified in official docs)
- Jazz theory is underserved in MIDI teaching market (inferred from competitor analysis, no dominant jazz-focused tool found)
- Terminal musicians want text-first interfaces (reasonable extrapolation, not empirically validated)
- Always-listening is differentiating (no surveyed competitor has this; most use lesson/drill start triggers)

### LOW Confidence (Single sources or assumptions)
- Gamification reduces intrinsic motivation for jazz learners (pedagogical assumption, not verified for this demographic)
- Session recording is low-value compared to live interaction (design opinion, not user-validated)

### Gaps to Validate
- **Do terminal musicians want a TUI music teacher?** No direct evidence found; closest analogs are terminal music players (termusic, moc)
- **Is "always-listening" actually desired, or is explicit triggering preferred?** Assumption based on "seamless" value prop; needs user testing
- **What pause threshold feels natural?** Technical question requiring experimentation (0.5s? 1s? 2s?)

## Sources

### MIDI Teaching Software Features
- [MIDIculous 4 - Music Learning Software](https://gospelmusicians.com/products/midiculous-4)
- [Melodics - MIDI Keyboard Lessons](https://melodics.com/)
- [MuseFlow - AI Piano Learning App](https://www.museflow.ai/)
- [Midiano - Interactive Piano Learning](https://midiano.com/)
- [PianoBooster - Open Source Piano Teaching](https://www.pianobooster.org/)
- [Best Online Piano Lessons 2026](https://www.pianodreamers.com/best-online-piano-lessons/)

### AI Music Teachers with Real-Time Feedback
- [ROLI AI Music Coach - Real-time Piano Lessons](https://newatlas.com/music/roli-ai-music-coach-piano)
- [ROLI AI Music Coach - MusicRadar Exclusive](https://www.musicradar.com/music-tech/can-rolis-new-ai-music-coach-really-match-up-to-a-human-piano-teacher-we-get-the-exclusive-first-look)
- [Artie - AI Music Teacher - ArtMaster](https://www.artmaster.com/artie)
- [Trinity NoteLab Music - AI Practice Tool](https://www.trinitycollege.com/news/viewarticle/trinity-launches-notelab-music)

### Interactive Piano Teaching Features
- [Best Piano Learning Apps 2026 - Skoove](https://www.skoove.com/blog/best-piano-apps/)
- [Piano Marvel - Piano Teaching Software](https://pianomarvel.com/en/teachers)
- [Flowkey - Piano Learning App](https://www.flowkey.com/en)

### Jazz Theory Teaching Tools
- [5 Ways MIDI Pianos Help Teach Music Theory - Cooper Piano](https://cooperpiano.com/5-ways-midi-pianos-help-teach-music-theory/)
- [MidiStickers - Music Teaching Tools & Harmony Lab](https://midistickers.com/)
- [Master Chord Progressions on MIDI Keyboard - Melodics](https://melodics.com/blog/chord-progressions-with-midi-keyboard)

### Ear Training & Chord Recognition
- [EarMaster - Ear Training Software](https://www.earmaster.com/)
- [Chordio - Chord Detection for macOS](https://chordio.co.uk/)
- [Chord Detector - Real-time MIDI Chord Detection](https://www.reasonstudios.com/shop/rack-extension/chord-detector/)

### Conversational AI Music Teaching
- [Claude for Music Theory - Music Tech Helper](https://www.musictechhelper.com/blog/move-over-chatgpt-here-comes-claude)
- [Teaching ChatGPT, Claude, and Gemini Music Theory - Prompt Index](https://www.thepromptindex.com/-can-ai-learn-music-theory-like-a-human-teaching-chatgpt-claude-and-gemini-with-step-by-step-prompts.html)
- [How Music Teachers Use AI Tools - Practice Space](https://www.practicespaceapp.com/music-practice/how-music-teachers-are-using-ai-tools)
- [ChatGPT as Music Teacher - Medium](https://medium.com/@richwhite08/is-chat-gpt-a-good-music-teacher-heres-my-experience-0aa28975ad81)

### Free Play Practice with Feedback
- [PianoLympics - Free Scales & Arpeggios with Feedback](https://pianolympics.net/)
- [Synthesia - Piano for Everyone](https://synthesiagame.com/)

### Terminal/TUI Music Tools
- [Termusic - Music Player TUI in Rust](https://github.com/tramhao/termusic)
- [Awesome TUIs - Terminal User Interfaces](https://github.com/rothgar/awesome-tuis)
- [MOC - Music Player with TUI](https://terminaltrove.com/moc/)

### Technical: Pause Detection & Audio Segmentation
- [Auditok - Audio Activity Detection](https://github.com/amsehili/auditok)
- [Pause Detection for Audio Segmentation](https://github.com/jim-schwoebel/pauses)

---
*Feature research for: Real-time MIDI-AI Music Teaching*
*Researched: 2026-02-11*
