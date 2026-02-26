---
phase: 04-chord-recognition
plan: 02
subsystem: ui
tags: [chord-recognition, midi, rust, terminal-ui, claude-api, conversation]

# Dependency graph
requires:
  - phase: 04-01
    provides: "pub fn recognize_notes(&[u8]) -> String in src/chord.rs"
provides:
  - "Terminal UI displays chord names (C major, Dm7, C4) instead of raw MIDI (chord [60,64,67], note 60)"
  - "Claude receives chord names + MIDI numbers in conversation context (C major [60, 64, 67] (500ms))"
  - "CHORD-01, CHORD-02, CHORD-03 all satisfied — chord recognition v2.0 complete"
affects:
  - "Phase 5 (MIDI Output & Tool Use): Claude now understands chord context, can suggest MIDI numbers naturally"

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "recognize_notes() called at display boundaries: format_musical_events in terminal_ui, format_musical_events_as_json in conversation"
    - "Claude prompt format: 'C major [60, 64, 67] (500ms)' — chord name + raw MIDI for dual understanding"
    - "Rest filtering (>= 500ms) applied consistently in both display paths"

key-files:
  created: []
  modified:
    - "src/actors/terminal_ui.rs"
    - "src/actors/conversation.rs"

key-decisions:
  - "Include both chord name and raw MIDI in Claude messages: name for quick understanding, MIDI for precise analysis"
  - "Remove MIDI reference table from system prompt: chord names now provided automatically, mapping no longer needed"
  - "format_musical_events_as_json renamed conceptually (kept same fn name for minimal diff) — now produces human-readable text not JSON"

patterns-established:
  - "Chord integration pattern: import recognize_notes, call at format boundary, format as 'name (duration)' or 'name [midi] (duration)'"

# Metrics
duration: 1min
completed: 2026-02-26
---

# Phase 4 Plan 02: Chord Recognition Integration Summary

**recognize_notes() wired into both display paths: terminal shows "C major (500ms)", Claude receives "C major [60, 64, 67] (500ms)" replacing raw JSON MIDI arrays**

## Performance

- **Duration:** 1 min
- **Started:** 2026-02-26T07:57:29Z
- **Completed:** 2026-02-26T07:58:49Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments

- Terminal UI now displays human-readable chord names: "C major (500ms)", "Dm7 (500ms)", "C4 (500ms)" instead of "chord [60, 64, 67] (500ms)", "note 60 (500ms)"
- Claude conversation context enriched: messages now include "- C major [60, 64, 67] (500ms)" giving Claude both chord name and MIDI data
- System prompt updated: removed MIDI reference table (C4=60, etc.), added note that chord names are provided automatically
- All 26 chord recognition tests still pass after integration

## Task Commits

Each task was committed atomically:

1. **Task 1: Integrate chord names into Terminal UI display** - `f3c25ed` (feat)
   - Added `use crate::chord::recognize_notes;` to terminal_ui.rs
   - Replaced 5-line if/else MIDI display with 2-line `recognize_notes(notes)` call
2. **Task 2: Integrate chord names into Claude conversation context** - `9f23f40` (feat)
   - Added `use crate::chord::recognize_notes;` to conversation.rs
   - Replaced serde_json serialization with human-readable chord+MIDI format
   - Updated system prompt to reference chord names, removed MIDI reference table

## Files Created/Modified

- `src/actors/terminal_ui.rs` - format_musical_events uses recognize_notes for Notes variant
- `src/actors/conversation.rs` - format_musical_events_as_json uses recognize_notes, system prompt updated

## Decisions Made

- **Include both chord name and MIDI numbers for Claude:** The plan specified both; this gives Claude fast pattern recognition via name plus precise note data via MIDI array. Kept in implementation exactly as specified.
- **Remove MIDI reference table from system prompt:** No longer needed since chord names are provided in each message. Keeps prompt focused on teaching directives.
- **Function name kept as format_musical_events_as_json:** Despite now producing human-readable text (not JSON), the internal function name is private and stable — renaming would be cosmetic churn with no user-visible benefit.

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered

None - both tasks compiled cleanly on first attempt. All pre-existing build warnings are unrelated to this plan's changes (unused imports/functions in other modules from Phase 5 prep code).

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- All three CHORD requirements satisfied: CHORD-01, CHORD-02, CHORD-03
- Phase 4 (Chord Recognition) is complete
- Phase 5 (MIDI Output & Tool Use) can begin: Claude now understands chord context and can naturally suggest MIDI note numbers in responses
- No blockers

## Self-Check: PASSED

All verified:
- `src/actors/terminal_ui.rs` uses `recognize_notes` for Notes variant
- `src/actors/conversation.rs` uses `recognize_notes` and produces chord+MIDI format
- Commit `f3c25ed` (Task 1) exists
- Commit `9f23f40` (Task 2) exists
- `cargo build` compiles without errors
- `cargo test` passes all 26 tests

---
*Phase: 04-chord-recognition*
*Completed: 2026-02-26*
