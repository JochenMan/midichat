---
phase: 05-midi-output-tool-use-integration
verified: 2026-06-23T00:00:00Z
status: human_needed
score: 12/12 must-haves code-verified (4 success criteria require hardware acceptance)
overrides_applied: 0
human_verification:
  - test: "Connect a real MIDI keyboard with both input and output, run the app, play a chord and ask Claude to demonstrate a chord (e.g. 'play me a Dm7')."
    expected: "Audible chord plays on the keyboard's output/sound source when Claude calls play_chord (Success Criterion 2)."
    why_human: "Requires real MIDI output hardware/ALSA; audible playback cannot be observed headless."
  - test: "While the keyboard sustains/echoes Claude's played notes, observe whether the app starts a new conversation turn from those echoed notes."
    expected: "No new conversation turn is triggered by Claude's own playback — the feedback loop is prevented (Success Criterion 4, PLAY-02)."
    why_human: "Real feedback echo timing depends on the physical MIDI loopback path and the 250ms guard delay; cannot be reproduced headless."
  - test: "Watch the terminal while Claude calls play_chord."
    expected: "A magenta line '♪ Claude played: <chord> [notes]' appears in the terminal at the moment of playback (Success Criterion 3, PLAY-04)."
    why_human: "On-screen rendering + timing is a visual UI behavior; the render arm exists in code but visible output needs a running terminal session."
  - test: "Have Claude produce a longer text response that includes a play_chord call mid-stream."
    expected: "Text continues streaming without a perceptible stall while the chord plays (Success Criterion 5, PLAY-03)."
    why_human: "'Smooth, non-stalling' is a perceptual real-time quality; spawn_blocking is verified in code but the feel must be observed live."
---

# Phase 5: MIDI Output & Tool Use Integration Verification Report

**Phase Goal:** Claude can play chords on the user's keyboard via tool use
**Verified:** 2026-06-23
**Status:** human_needed
**Re-verification:** No — initial verification

## Goal Achievement

All four requirement mechanisms (PLAY-01..04) are present in code and wired end-to-end. The crate builds clean (4 dead-code warnings only) and all 26 tests pass. The remaining items are hardware/perceptual acceptance checks that cannot run headless and are routed to human verification.

### Observable Truths

| # | Truth | Status | Evidence |
|---|-------|--------|----------|
| 1 | MIDI output connection establishes at startup or gracefully returns None (no panic) | ✓ VERIFIED | `midi.rs:239-266` `setup_midi_output` returns `Option`, uses `try_resolve_midi_port` (non-panicking) and returns `None` on missing port/connect failure |
| 2 | While the gate is set, incoming MIDI is dropped instead of collected | ✓ VERIFIED | `midi.rs:20-31` `collect_midi_callback` early-returns on `state.1.load(Ordering::Relaxed)` before pushing |
| 3 | Collector buffer can be cleared on demand to discard echo | ✓ VERIFIED | `midi.rs:55-58` `clear_collector` clears `guard.messages` |
| 4 | Monitor still detects user playing/pause when gate is clear | ✓ VERIFIED | `midi_monitor.rs:66-112` unchanged poll/pause logic; gate only affects the input callback |
| 5 | `ClaudePlayedChord { name, notes }` event exists and flows through channels | ✓ VERIFIED | `events.rs:25` variant; emitted `conversation.rs:418-421`; forwarded via conversation `event_tx.send(event.clone())` `conversation.rs:89` |
| 6 | Terminal renders a distinct line when Claude plays a chord | ✓ VERIFIED | `terminal_ui.rs:118-128` match arm appends magenta `"♪ Claude played: {name} {notes:?}"` |
| 7 | Claude can call play_chord during streaming; notes sent to MIDI output | ✓ VERIFIED | `conversation.rs:149-172` tool def; `play_chord_tool` `366-424` calls `midi::play_simultaneous_notes_for_duration` `399` which sends `0x90`/`0x80` `midi.rs:214-228` |
| 8 | Tool use fully looped: parse tool_use, execute, append tool_result, re-stream until non-ToolUse stop | ✓ VERIFIED | `conversation.rs:206-359` loop: ContentBlockStart `228`, InputJsonDelta accumulation `245-249`, ContentBlockStop parse `255-269`, MessageDelta stop_reason `270-274`; on `StopReason::ToolUse` appends assistant + tool_result turns and `continue` `285-349` |
| 9 | Claude's playback does not trigger a new turn (gate + guard delay + buffer flush) | ✓ VERIFIED (mechanism) | `conversation.rs:392` gate set true; `404` 250ms guard sleep; `405-407` `clear_collector`; `410` gate false. Real-world efficacy → human |
| 10 | Text streaming not stalled by playback (spawn_blocking) | ✓ VERIFIED (mechanism) | `conversation.rs:397-401` `tokio::task::spawn_blocking` runs blocking `play_simultaneous_notes_for_duration` off the async worker. Perceptual smoothness → human |
| 11 | Terminal shows a 'Claude played: <chord>' indicator per play_chord call | ✓ VERIFIED (mechanism) | emit `conversation.rs:418-421` + render `terminal_ui.rs:118-128`. Visible output → human |
| 12 | No MIDI output port → runs input-only, play_chord not offered, no panic | ✓ VERIFIED | `main.rs:46-48` `setup_midi_output` via spawn_blocking → `Option`; `conversation.rs:213-215` `with_tools` only `if output.is_some()`; defensive `(Some(_), None)` arm `330-332` |

**Score:** 12/12 truths code-verified. 4 success criteria additionally require hardware/perceptual human acceptance (see Human Verification).

### Required Artifacts

| Artifact | Expected | Status | Details |
|----------|----------|--------|---------|
| `src/midi.rs` | setup_midi_output, gated callback, clear_collector, PlaybackGate | ✓ VERIFIED | All present (lines 18, 20-31, 55-58, 239-266); substantive, non-panicking output path |
| `src/actors/midi_monitor.rs` | accepts PlaybackGate, shares collector handle | ✓ VERIFIED | `run(.., gate, collector_out)` passes gate into `setup_midi_collector`, sends collector via oneshot (lines 27-43) |
| `src/events.rs` | ClaudePlayedChord variant | ✓ VERIFIED | line 25 |
| `src/actors/terminal_ui.rs` | render arm for ClaudePlayedChord | ✓ VERIFIED | lines 118-128 |
| `src/main.rs` | creates gate, output (Option via spawn_blocking), shares collector, wires actors | ✓ VERIFIED | lines 41-48, 62, 91-97, 110-122 |
| `src/actors/conversation.rs` | play_chord tool + stream tool loop + gated non-blocking playback + ClaudePlayedChord | ✓ VERIFIED | lines 149-424; full implementation, no stubs |

### Key Link Verification

| From | To | Via | Status | Details |
|------|----|-----|--------|---------|
| collect_midi_callback | AtomicBool gate | `load(Ordering)` early return | ✓ WIRED | `midi.rs:26` |
| midi_monitor::run | setup_midi_collector(gate) | gate passed, collector returned via oneshot | ✓ WIRED | `midi_monitor.rs:35-43` |
| conversation stream loop | ContentBlockStart/InputJsonDelta/ContentBlockStop/MessageDelta | match arms accumulate tool_use by index | ✓ WIRED | `conversation.rs:228-274` |
| conversation tool execution | play_simultaneous_notes_for_duration via spawn_blocking | gate true → spawn_blocking → guard delay → clear_collector → gate false | ✓ WIRED | `conversation.rs:392-410` |
| conversation | ClaudePlayedChord | event_tx.send after playback w/ recognize_notes | ✓ WIRED | `conversation.rs:415-421` |
| main.rs | setup_midi_output / monitor::run(gate) / conversation::run(output, gate, collector) | spawn_blocking + oneshot handshake + actor spawns | ✓ WIRED | `main.rs:46, 91-94, 97, 110-122` |
| main.rs gate | shared with BOTH monitor (collector) and conversation manager | `Arc::clone` to `monitor_gate` and `conv_gate` | ✓ WIRED | `main.rs:41, 91, 110` — same Arc<AtomicBool> shared three ways |
| terminal_ui handle_event | ClaudePlayedChord | match arm appends styled line | ✓ WIRED | `terminal_ui.rs:118-128` |

Note: `gsd-sdk query verify.key-links` reported "Source file not found" for some links because it parses the `from` descriptor literally (e.g. "src/midi.rs collect_midi_callback") as a path. Verified manually by code inspection above; all links WIRED.

### Data-Flow Trace (Level 4)

| Artifact | Data Variable | Source | Produces Real Data | Status |
|----------|---------------|--------|--------------------|--------|
| terminal_ui ClaudePlayedChord arm | `name`, `notes` | emitted from `play_chord_tool` after real playback with `recognize_notes(&notes)` on the actually-sent notes | Yes (when output present) | ✓ FLOWING |
| conversation play_chord_tool | `notes` from `input["notes"]` | parsed from Claude's streamed `InputJsonDelta` accumulation | Yes — real model tool input | ✓ FLOWING |
| midi output send | note bytes | `notes` validated to 0..=127, sent `0x90`/`0x80` to live `MidiOutputConnection` | Yes (hardware-gated) | ✓ FLOWING (audible output → human) |

### Behavioral Spot-Checks

| Behavior | Command | Result | Status |
|----------|---------|--------|--------|
| Crate compiles | `cargo build` | Finished dev profile, 4 dead-code warnings | ✓ PASS |
| Test suite | `cargo test` | 26 passed; 0 failed | ✓ PASS |
| Audible playback / feedback / UI / streaming feel | n/a | requires MIDI hardware | ? SKIP → human |

### Probe Execution

| Probe | Command | Result | Status |
|-------|---------|--------|--------|
| (none) | — | No `scripts/*/tests/probe-*.sh` found; no probes declared in PLAN/SUMMARY | N/A |

### Requirements Coverage

| Requirement | Source Plan | Description | Status | Evidence |
|-------------|-------------|-------------|--------|----------|
| PLAY-01 | 05-01, 05-03 | play_chord tool + playback | ✓ SATISFIED (code); audible play → human | tool def + with_tools gating + play_simultaneous_notes_for_duration |
| PLAY-02 | 05-01, 05-03 | Feedback loop prevention | ✓ SATISFIED (mechanism); real efficacy → human | gated callback + guard delay + clear_collector + shared gate |
| PLAY-03 | 05-01, 05-03 | Non-blocking playback | ✓ SATISFIED (mechanism); feel → human | spawn_blocking off async worker |
| PLAY-04 | 05-02, 05-03 | Terminal indicator | ✓ SATISFIED (mechanism); visual → human | event emitted + rendered |

No orphaned requirements — REQUIREMENTS.md maps exactly PLAY-01..04 to Phase 5, all claimed by plans.

### Anti-Patterns Found

| File | Line | Pattern | Severity | Impact |
|------|------|---------|----------|--------|
| midi.rs | 218, 224 | `conn_out.send(...).unwrap()` in playback | ℹ️ Info | Panic is contained: caller runs it in `spawn_blocking` and surfaces the join error via `play_result?` after the gate is always cleared (`conversation.rs:401-413`). Tool returns an error result rather than crashing the actor. |
| midi.rs | 303-313 | `get_midi_output_port` unused (dead code warning) | ℹ️ Info | Superseded by `setup_midi_output`/`try_resolve_midi_port`; harmless. |

No `TODO/FIXME/XXX/PLACEHOLDER` markers, no stub returns, no empty handlers. No blockers.

### Human Verification Required

1. **Audible playback (PLAY-01 / SC2)** — With a real MIDI keyboard connected, ask Claude to demonstrate a chord. Expected: chord is audible. Why human: needs hardware/ALSA; not observable headless.
2. **Feedback-loop prevention (PLAY-02 / SC4)** — Confirm Claude's own playback does not start a new conversation turn. Expected: no spurious turn. Why human: depends on physical MIDI loopback timing vs the 250ms guard.
3. **Visual indicator (PLAY-04 / SC3)** — Watch the terminal during a play_chord call. Expected: magenta `♪ Claude played: <chord> [notes]` line appears. Why human: visible UI rendering needs a live terminal.
4. **Non-stalling stream (PLAY-03 / SC5)** — Trigger a play_chord mid-response. Expected: text keeps streaming smoothly. Why human: perceptual real-time quality.

### Gaps Summary

No code-level gaps. Every mechanism for PLAY-01..04 exists, is substantive, and is wired end-to-end: the shared `Arc<AtomicBool>` gate flows from `main.rs` to both the monitor's gated input callback and the conversation manager; the shared collector handshake via oneshot lets the conversation manager flush echo; the streaming tool-use loop correctly parses, executes, results, and re-streams; playback runs in `spawn_blocking`; the `ClaudePlayedChord` event is emitted and rendered; and the no-output path disables the tool without panicking. The crate builds clean and all 26 tests pass.

Status is `human_needed` (not `passed`) solely because the four success criteria that prove the user-facing outcome — audible playback, real-world feedback suppression, the on-screen indicator, and non-stalling streaming — are hardware/perceptual and cannot be verified headless. These are MANUAL acceptance items, not failures. This is the final phase of the milestone, so no items are deferred to a later phase.

---

_Verified: 2026-06-23_
_Verifier: Claude (gsd-verifier)_
