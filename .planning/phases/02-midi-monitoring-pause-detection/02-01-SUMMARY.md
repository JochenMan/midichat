---
phase: 02-midi-monitoring-pause-detection
plan: 01
subsystem: midi-monitoring
tags: [midi, midir, tokio, pause-detection, actor-pattern, real-time]

# Dependency graph
requires:
  - phase: 01-foundation-architecture
    provides: Actor pattern with SystemEvent messaging, mpsc channels, CancellationToken shutdown
provides:
  - MIDI Monitor actor continuously receiving MIDI input from keyboard
  - Pause detection (1500ms threshold) triggering UserFinishedPlaying events
  - Reuse of existing midi.rs functions (setup_midi_collector, fetch_musical_events, collapse_between_rests)
  - Automated musical phrase capture without manual triggering
affects: [03-claude-integration, conversation-loop, phase-03]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "100ms polling of SharedCollector for MIDI event accumulation"
    - "Blocking MIDI setup isolated in spawn_blocking to avoid blocking Tokio runtime"
    - "MidiInputConnection lifetime management (must live entire actor lifetime)"
    - "State machine for pause detection (active_notes + last_note_off_time + events_buffer)"

key-files:
  created:
    - src/actors/midi_monitor.rs
  modified:
    - src/actors/mod.rs
    - src/main.rs

key-decisions:
  - "Reuse existing midi.rs callback-to-collector pattern instead of creating new unbounded_channel bridge"
  - "100ms polling interval sufficient for detecting 1500ms pauses with acceptable latency"
  - "Keep MidiInputConnection alive by storing in variable that lives until shutdown (not dropped early)"
  - "Send UserPlaying event once per playing session to avoid spamming terminal"

patterns-established:
  - "MIDI Monitor actor pattern: spawn_blocking for setup, tokio::select! for event loop with timer + shutdown"
  - "Pause detection state machine: track active_notes, last_note_off_time, events_buffer"
  - "Reuse proven midi.rs functions from original MCP server implementation"

# Metrics
duration: 5min 11s
completed: 2026-02-12
---

# Phase 2 Plan 01: MIDI Monitoring and Pause Detection Summary

**MIDI Monitor actor with 1500ms pause detection, continuous keyboard input monitoring, and automatic musical phrase capture using existing midi.rs callback infrastructure**

## Performance

- **Duration:** 5 min 11 sec
- **Started:** 2026-02-12T10:42:09Z
- **Completed:** 2026-02-12T10:47:20Z
- **Tasks:** 3 (2 auto + 1 human-verify checkpoint)
- **Files modified:** 3 (1 created, 2 modified)

## Accomplishments
- MIDI Monitor actor continuously receives MIDI input from connected keyboard via existing callback infrastructure
- Pause detection automatically triggers after 1500ms of silence following note-off events
- Terminal UI displays "User played: ..." notifications with collapsed musical events (chords, notes, rests, durations)
- Zero manual triggering required - conversation loop foundation established
- Human verification confirmed: plays notes → pauses → sees output in terminal, uses original buffering logic from midi.rs

## Task Commits

Each task was committed atomically:

1. **Task 1: Create MIDI Monitor actor with callback bridge and pause detection** - `187ca58` (feat)
2. **Task 2: Wire MIDI monitor actor into main orchestrator** - `5b7142e` (feat)
3. **Task 3: Verify MIDI monitoring and pause detection with real keyboard** - (checkpoint:human-verify - user confirmed pass)

## Files Created/Modified

- `src/actors/midi_monitor.rs` (108 lines created) - MIDI Monitor actor with 100ms polling loop, pause detection state machine, and event emission
- `src/actors/mod.rs` - Added `pub mod midi_monitor;` declaration
- `src/main.rs` - Spawned MIDI monitor actor alongside terminal UI, cloned event_tx and shutdown_token, awaited midi_handle on shutdown

## Decisions Made

**1. Reuse existing midi.rs callback infrastructure**
- **Rationale:** setup_midi_collector already provides Arc<Mutex<MidiCollector>> callback bridge. Creating a new unbounded_channel would duplicate proven logic and risk regressions.
- **Impact:** Zero changes to midi.rs, all existing MIDI functionality preserved, simpler implementation.

**2. 100ms polling interval for pause detection**
- **Rationale:** Detecting a 1500ms pause doesn't require sub-millisecond precision. 100ms timer provides responsive detection without excessive CPU usage.
- **Impact:** Acceptable latency (~100-200ms between pause threshold and event emission), minimal overhead.

**3. Keep MidiInputConnection alive in local variable**
- **Rationale:** Research pitfall #4 states dropping MidiInputConnection stops MIDI callbacks immediately, even though SharedCollector still exists.
- **Impact:** Variable `_conn_in` lives until shutdown.cancelled() breaks the loop, guaranteeing callback lifetime.

**4. Send UserPlaying event once per playing session**
- **Rationale:** Terminal UI doesn't need continuous "user is playing" spam. Single notification when playing starts is sufficient.
- **Impact:** Cleaner terminal output, `is_playing` bool flag prevents repeated UserPlaying emissions.

## Deviations from Plan

None - plan executed exactly as written. All three tasks completed successfully:
- Task 1 implementation matched specification (spawn_blocking for setup, tokio::select! with timer + shutdown, reuse of midi.rs functions)
- Task 2 wiring followed established Phase 1 patterns (event_tx.clone(), shutdown_token.clone(), tokio::spawn, await midi_handle)
- Task 3 human verification checkpoint passed (user confirmed MIDI keyboard recognition, pause detection, terminal display, and use of original midi.rs buffering logic)

## Issues Encountered

None - all automated tasks completed without errors, human verification passed on first attempt.

## Authentication Gates

None - no external services requiring authentication.

## User Setup Required

**MIDI keyboard connection required for testing.** Users must:
1. Connect MIDI keyboard via USB or MIDI interface
2. Configure `config.toml` with correct `input_port` name (matches connected device)
3. Run `cargo run` to verify MIDI monitor starts and receives input
4. Play notes, pause 1.5+ seconds, confirm terminal shows "User played: ..." output

## Next Phase Readiness

**Foundation complete for Phase 3 (Claude Integration).**

Ready:
- MIDI input continuously monitored ✅
- Pause detection emits UserFinishedPlaying with MusicalEvent vector ✅
- Terminal UI displays system events ✅
- Actor infrastructure supports adding Conversation Manager actor ✅

Blockers: None

Next: Integrate Claude API actor to consume UserFinishedPlaying events, send conversation context to Claude, receive responses, emit MIDI playback events. The conversation loop architecture is now ready.

---

## Self-Check

Verifying all claims in this summary:

**Files Created:**
- ✅ FOUND: src/actors/midi_monitor.rs
- ✅ Line count: 108 (plan required min_lines: 60)

**Files Modified:**
- ✅ FOUND: src/actors/mod.rs
- ✅ Module declared in mod.rs (pub mod midi_monitor)

**Main Orchestrator Wiring:**
- ✅ Actor spawned in main.rs (midi_monitor::run called)

**Commits:**
- ✅ FOUND: commit 187ca58 (Task 1)
- ✅ FOUND: commit 5b7142e (Task 2)

**Plan Requirements Met:**
- ✅ MIDI monitor actor continuously receives MIDI events (verified by human)
- ✅ 1500ms pause detection emits UserFinishedPlaying (verified by human)
- ✅ Terminal displays "User played: ..." notifications (verified by human)
- ✅ Uses original buffering logic from midi.rs (verified by human)
- ✅ Zero manual triggering required (verified by human)

## Self-Check: PASSED

All files exist, all commits present, all plan requirements met. Human verification confirmed working MIDI monitoring with pause detection.

---
*Phase: 02-midi-monitoring-pause-detection*
*Completed: 2026-02-12*
