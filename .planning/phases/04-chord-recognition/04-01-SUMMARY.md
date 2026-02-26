---
phase: 04-chord-recognition
plan: 01
subsystem: algorithm
tags: [chord-recognition, music-theory, midi, rust, music-note, tdd]

# Dependency graph
requires: []
provides:
  - "pub fn recognize_notes(&[u8]) -> String in src/chord.rs"
  - "Chord recognition for 12 qualities: major/minor/dim/aug/sus2/sus4/dom7/maj7/m7/dim7/m7b5/mMaj7"
  - "Inversion detection: 1st/2nd/3rd inversion labels"
  - "music-note crate integration for MIDI -> note name conversion"
affects:
  - "04-chord-recognition plan 02: integration into MIDI event pipeline"
  - "Phase 5: Claude receives chord names instead of raw MIDI numbers"

# Tech tracking
tech-stack:
  added:
    - "music-note = 0.3 (music theory library with MidiNote::from_byte, Pitch display)"
  patterns:
    - "Pitch class arithmetic: (pc + 12 - root) % 12 for interval calculation"
    - "Try-each-note-as-root algorithm for chord detection"
    - "Inversion by bass pitch class comparison to root"
    - "Sharp-first naming via music-note Pitch Display (C#, not Db)"

key-files:
  created:
    - "src/chord.rs"
  modified:
    - "Cargo.toml"
    - "Cargo.lock"
    - "src/main.rs"

key-decisions:
  - "Sharps-first spelling (C#, not Db) via music-note crate Pitch Display"
  - "Try-each-root algorithm: try every unique pitch class as root, match intervals to known pattern"
  - "Interval patterns include root (0): e.g., major=[0,4,7] not [4,7]"
  - "Major chord format: '{root} major' (e.g., 'C major'), not just 'C'"
  - "nix-native cargo/rustc (1.92.0) used over rustup wrapper due to build toolchain conflict"

patterns-established:
  - "Chord recognition: pitch class reduction -> try each as root -> match intervals -> detect inversion"
  - "TDD for music algorithms: tests cover all chord types before implementation"

# Metrics
duration: 11min
completed: 2026-02-26
---

# Phase 4 Plan 01: Chord Recognition Core Algorithm Summary

**Pure `recognize_notes()` function using music-note crate with try-each-root algorithm, recognizing 12 chord qualities and inversions with sharp-first enharmonic spelling**

## Performance

- **Duration:** 11 min
- **Started:** 2026-02-26T07:42:50Z
- **Completed:** 2026-02-26T07:53:45Z
- **Tasks:** 2 (TDD RED + GREEN)
- **Files modified:** 4

## Accomplishments

- Created `src/chord.rs` with `pub fn recognize_notes(notes: &[u8]) -> String`
- Implemented 12 chord quality patterns (triads + 7th chords) including sus2, sus4, and minor-major 7th
- Inversion detection for triads (1st, 2nd inv) and 7th chords (1st, 2nd, 3rd inv)
- 26 comprehensive tests passing: single notes, intervals, all chord types, inversions, clusters, non-C roots

## Task Commits

Each TDD phase was committed atomically:

1. **TDD RED: Failing chord tests** - `d1b19e3` (test)
   - Stub `recognize_notes` returning "not implemented"
   - 26 tests all failing
   - music-note dependency added to Cargo.toml
   - `mod chord;` added to main.rs

2. **TDD GREEN: Chord recognition implementation** - `51a7669` (feat)
   - Full implementation: note_name, pitch_class_name, format_chord, inversion_label
   - All 26 tests passing
   - Fixed: major chords display as "C major" not bare "C"

**Plan metadata:** (docs commit to follow)

_TDD tasks have two commits: test (RED) then feat (GREEN)_

## Files Created/Modified

- `src/chord.rs` - Core chord recognition module with recognize_notes() and 26 tests
- `Cargo.toml` - Added `music-note = "0.3"` dependency
- `Cargo.lock` - Updated with music-note 0.3.1 and num-traits 0.2.19 transitive
- `src/main.rs` - Added `mod chord;` declaration

## Decisions Made

- **Sharp-first spelling:** music-note crate Pitch Display naturally uses sharps (C#, D#, F#, G#, A#). This matches the plan requirement.
- **Major chord format:** "C major" (with space) rather than "Cmajor". Matches plan spec exactly.
- **Try-each-root algorithm:** Iterate unique pitch classes as candidate roots, compute intervals, match against patterns. First match wins — this correctly handles inversions because all rotations find the same root.
- **nix-native Rust:** Used `nix-shell -p cargo -p rustc` (Rust 1.92.0) instead of rustup-managed toolchain (1.93.1). The rustup wrapper caused `unicode_segmentation` build failures due to toolchain fingerprint issues with the Nix wrapper.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Fixed major chord display format**
- **Found during:** TDD GREEN (first test run)
- **Issue:** `format_chord` returned just the root name ("C") for major quality, not "C major"
- **Fix:** Changed `"major" => root.to_string()` to `"major" => format!("{} major", root)`
- **Files modified:** src/chord.rs
- **Verification:** test_c_major_triad, test_g_major_triad, test_f_sharp_major_triad pass
- **Committed in:** 51a7669 (GREEN implementation commit)

---

**Total deviations:** 1 auto-fixed (Rule 1 - bug in format_chord)
**Impact on plan:** Necessary correctness fix. No scope creep.

## Issues Encountered

**Build toolchain conflict (nix + rustup):** The rustup-managed Rust toolchain (1.93.1) failed to build dependencies in the Nix environment. Root cause: Nix's rustc wrapper doesn't emit fingerprint metadata correctly, causing cargo to see `unicode_segmentation` as compiled by an incompatible version. Resolution: used `nix-shell -p cargo -p rustc` (1.92.0 native Nix package) which works cleanly. This does not affect the chord.rs implementation — it's purely a build environment concern.

**Previously compiled artifacts:** The target/ directory contained artifacts from a prior build with a different rustc (from before this session). Required full target directory removal to get clean build.

## User Setup Required

None - no external service configuration required.

## Next Phase Readiness

- `src/chord.rs` exports `recognize_notes()` ready for integration
- Next: Phase 4, Plan 02 will integrate chord recognition into the MIDI event pipeline
- Claude will receive chord names (e.g., "Cmaj7") instead of raw MIDI note arrays
- The `recognize_notes` function handles all edge cases including clusters (5+ notes return individual note names)

## Self-Check: PASSED

All verified:
- `src/chord.rs` exists with `pub fn recognize_notes`
- `Cargo.toml` contains `music-note = "0.3"`
- `src/main.rs` contains `mod chord;`
- `.planning/phases/04-chord-recognition/04-01-SUMMARY.md` exists
- Commit `d1b19e3` (RED) exists
- Commit `51a7669` (GREEN) exists
- 26 tests passing via `nix-shell -p cargo -p rustc ... cargo test`

---
*Phase: 04-chord-recognition*
*Completed: 2026-02-26*
