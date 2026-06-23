---
phase: 05-midi-output-tool-use-integration
plan: 01
subsystem: midi
tags: [midir, midi-output, atomicbool, feedback-prevention, actor, tokio-oneshot]

# Dependency graph
requires:
  - phase: 04-chord-recognition
    provides: chord::recognize_notes used downstream by Plan 03 to label playback
provides:
  - "midi::setup_midi_output() -> Option<MidiOutputConnection> (non-panicking output port resolution)"
  - "midi::PlaybackGate (Arc<AtomicBool>) type for feedback-loop prevention"
  - "gated collect_midi_callback that drops input while Claude is playing"
  - "midi::clear_collector() helper to flush buffered echo events"
  - "midi_monitor::run accepts a PlaybackGate and shares the SharedCollector via a oneshot channel"
affects: [05-02 terminal-ui, 05-03 conversation-tool-loop, main.rs wiring]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "AtomicBool gate threaded into the midir input callback state tuple for source-aware drop"
    - "oneshot channel to hand an actor-owned resource handle back to the orchestrator"

key-files:
  created: []
  modified:
    - src/midi.rs
    - src/actors/midi_monitor.rs

key-decisions:
  - "Carry the gate in the callback state as a (SharedCollector, PlaybackGate) tuple rather than a new struct"
  - "Share the collector handle via tokio::sync::oneshot so main.rs (Plan 03) can hand the same SharedCollector to the conversation manager for clear_collector"
  - "clear_collector uses Vec::clear (keeps allocation) rather than std::mem::take"

patterns-established:
  - "Pattern: non-panicking *_resolve_midi_port variant returns Option<usize> for optional resources"
  - "Pattern: feedback prevention via Ordering::Relaxed load at the top of the input callback"

requirements-completed: [PLAY-01, PLAY-02, PLAY-03]

# Metrics
duration: 6min
completed: 2026-06-23
---

# Phase 5 Plan 01: MIDI Output & Feedback-Loop Primitives Summary

**Added non-panicking MIDI output setup, an Arc<AtomicBool> playback gate that drops echoed input in the collector callback, a clear_collector flush helper, and threaded the gate + a shared collector handle through the MIDI monitor actor.**

## Performance

- **Duration:** ~6 min
- **Started:** 2026-06-23T12:33:00Z
- **Completed:** 2026-06-23T12:39:33Z
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments
- `setup_midi_output()` establishes a `MidiOutputConnection` at startup and returns `None` (after logging) on missing/unconfigured/unconnectable port — no panic (PLAY-01, mitigates T-05-02).
- `PlaybackGate = Arc<AtomicBool>` gate: `collect_midi_callback` now early-returns while the flag is set, dropping Claude's own playback echo (PLAY-02, mitigates T-05-01).
- `clear_collector()` flushes the buffered messages to discard any echo that slipped through before the gate engaged.
- `midi_monitor::run` accepts the gate, passes it into `setup_midi_collector(gate)`, and shares the `SharedCollector` back to the caller via a `oneshot` channel so Plan 03's conversation manager can hold the same handle.
- Existing blocking playback engine (`thread::sleep`) left untouched — Plan 03 wraps it in `spawn_blocking` (PLAY-03 scope boundary respected).

## Task Commits

Each task was committed atomically (hooks on, no --no-verify):

1. **Task 1: setup_midi_output, gate type, gated callback, clear_collector in midi.rs** - `6561aad` (feat)
2. **Task 2: thread PlaybackGate through midi_monitor and share collector** - `f628824` (feat)

## Files Created/Modified
- `src/midi.rs` - Added `PlaybackGate` type; gated `collect_midi_callback` (now takes `(SharedCollector, PlaybackGate)` state); changed `setup_midi_collector` to accept the gate and return a connection over the tuple state; added `clear_collector`, `setup_midi_output`, and the non-panicking `try_resolve_midi_port`. Existing `resolve_midi_port`, `get_midi_output_port`, `get_midi_input_port` untouched.
- `src/actors/midi_monitor.rs` - `run` now takes `gate: midi::PlaybackGate` and `collector_out: oneshot::Sender<midi::SharedCollector>`; moves the gate into `spawn_blocking(setup_midi_collector(gate))`; sends an `Arc::clone` of the collector out for sharing. `_conn_in` kept alive; pause-detection logic and the 1500ms threshold unchanged.

## Decisions Made
- Callback state is a `(SharedCollector, PlaybackGate)` tuple (per plan), accessed as `state.0`/`state.1`, avoiding a new struct.
- Collector sharing uses `tokio::sync::oneshot` so main.rs owns distribution (Plan 03 wires the receiver to the conversation manager).

## Deviations from Plan

None — both tasks executed exactly as written in their `<action>` blocks. No Rule 1–4 deviations were needed; source logic matched the plan.

## Issues Encountered

1. **Build environment: missing system libs in nix-shell.**
   - `cargo` is not on PATH directly on this NixOS host; builds run under `nix-shell -p cargo rustc pkg-config alsa-lib` (per project memory). The first build also failed on `openssl-sys` (a transitive dependency build script needing system OpenSSL). Resolved for verification only by adding `openssl` to the nix-shell invocation: `nix-shell -p cargo rustc pkg-config alsa-lib openssl`. No code or manifest change was made — this is purely a build-environment note for future executors.

2. **Acceptance-criterion grep mismatch (`grep -c "1500" == 1`).**
   - The criterion expected exactly one `1500` occurrence, but `src/actors/midi_monitor.rs` already contained three before this plan (a doc-comment "Detects 1500ms pause", an inline comment, and the actual `Duration::from_millis(1500)` constant). The criterion's intent — "pause-detection constant unchanged" — is satisfied: the real threshold `Duration::from_millis(1500)` is byte-for-byte untouched and pause-detection logic was not modified. This is a stale criterion vs. pre-existing file reality, not a code defect.

## Build / Verification Output

Symbol checks (Task 1):
```
18:pub type PlaybackGate = Arc<AtomicBool>;
26:    if state.1.load(Ordering::Relaxed) {
55:pub fn clear_collector(collector: &SharedCollector) {
239:pub fn setup_midi_output() -> Option<MidiOutputConnection> {
272:fn try_resolve_midi_port<T>(
setup_midi_output: 1 | PlaybackGate type: 1 | clear_collector: 1 | try_resolve: 1 | existing helpers: 3
```

Symbol checks (Task 2):
```
6:use tokio::sync::oneshot;
30:    gate: midi::PlaybackGate,
31:    collector_out: oneshot::Sender<midi::SharedCollector>,
36:        setup_midi_collector(gate)
43:    let _ = collector_out.send(Arc::clone(&collector));
PlaybackGate: 1 | _conn_in: 3 | zero-arg setup_midi_collector(): 0
```

Whole-crate build (`cargo build` under nix-shell with openssl):
```
error[E0061]: this function takes 4 arguments but 2 arguments were supplied
  --> src/main.rs:94:9
   |
94 |         actors::midi_monitor::run(midi_event_tx, midi_shutdown).await
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^------------------------------ two arguments ... are missing
note: function defined here
  --> src/actors/midi_monitor.rs:27:14
error: could not compile `midichat` (bin "midichat") due to 1 previous error
```

`cargo build 2>&1 | grep -E "midi.rs|midi_monitor.rs"` returns ONLY the `note: function defined here` reference at `midi_monitor.rs:27:14` (the new signature definition) — **no compiler error points at `src/midi.rs` or `src/actors/midi_monitor.rs`**. The single `error[E0061]` is localized to the call site in `src/main.rs:94` (old 2-arg signature), which is **expected** and resolved by Plan 05-03. This matches the plan's `<verification>` exactly.

## Next Phase Readiness
- Primitives ready for Plan 05-02 (UI indicator) and Plan 05-03 (conversation tool loop + main.rs wiring).
- Plan 05-03 must: create the `Arc<AtomicBool>` gate and a `oneshot` channel in `main.rs`, pass the gate + sender into `midi_monitor::run`, call `setup_midi_output()` in `spawn_blocking`, and hand the received `SharedCollector` + gate to the conversation manager (which drives `clear_collector` and `spawn_blocking` playback).
- Until 05-03 lands, the whole crate intentionally does not build (main.rs old signature).

## Self-Check: PASSED

- src/midi.rs — FOUND
- src/actors/midi_monitor.rs — FOUND
- 05-01-SUMMARY.md — FOUND
- Commit 6561aad — FOUND
- Commit f628824 — FOUND

---
*Phase: 05-midi-output-tool-use-integration*
*Completed: 2026-06-23*
