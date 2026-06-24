---
name: flow-mode-slice-2-voice
title: "Flow Mode — Slice 2: Sing Into the Jam"
status: built (pending hardware verification)
captured: 2026-06-24
built: 2026-06-24
relates_to: .planning/NORTH-STAR.md
builds_on: .planning/specs/flow-mode-slice-1-SPEC.md
---

> **Built 2026-06-24** (commit `b1e1cb6`). New `src/actors/voice_monitor.rs` + config
> `[voice]` + `main.rs` wiring. Builds clean; 26 tests pass. **Needs real-mic
> calibration** — pitch detection / segmentation constants cannot be verified headless.

# Flow Mode — Slice 2: "Sing Into the Jam"

## Why

Jochen's most fluent instrument is his voice/ear (`NORTH-STAR.md` → the hear → sing →
play bridge). The lowest-friction input is to *sing*. This slice gives the system a
voice input so singing becomes another way to play into the Trade Fours loop — the
first rung of "play what I sing / what I hear".

## What it delivers

- Microphone capture (cpal) + monophonic pitch detection (pitch-detection / McLeod).
- Sung pitch → nearest MIDI note → segmented into a phrase → emitted as the **same
  `UserFinishedPlaying { events }`** the keyboard produces. So the AI reacts to a sung
  phrase exactly like a played one, with **no conversation-manager changes** — sing-it-
  back, trade, etc. all "just work".
- Gated by `claude_is_playing`: while Claude plays through the keyboard, the mic drops
  audio so playback can't feed back as "sung" input.
- A live **debug readout** (`♪ hearing C4`) so detection can be calibrated by ear/eye.
- Opt-in; absent/`enabled = false` leaves the app keyboard-only.

## How to enable (config.toml)

```toml
[voice]
enabled = true
# Optional: substring of your input device name (e.g. the Behringer interface).
# Omit to use the system default input.
input_device = "UMC"
# Optional: live "♪ hearing <note>" readout for calibration (default true).
debug = true
```

## Architecture note

cpal's `Stream` is `!Send`, so ALL audio work (capture, detection, segmentation,
event emission via `blocking_send`) runs on a dedicated OS thread in `voice_monitor`.
The async `run` only keeps that thread alive and stops it on shutdown.

## Calibration knobs (in `src/actors/voice_monitor.rs`)

First-cut defaults; expect to tune against the real mic:

- `CLARITY_THRESHOLD` (0.6) — raise if it triggers on noise, lower if it misses notes.
- `POWER_THRESHOLD` (0.15) — minimum loudness to attempt detection.
- `MIN_HZ` / `MAX_HZ` (70 / 1200) — accepted vocal range (rejects rumble/harmonics).
- `VOICE_PAUSE_MS` (600) — silence before a sung phrase is sent.
- `WINDOW` (2048) / `POLL_MS` (60) — analysis window size and rate.

## Out of scope (this slice)

- Explicit "play what you sang" as a distinct guided move (works implicitly: the AI
  receives the sung notes and can echo/comp them; a dedicated move can come later).
- Polyphony / harmonizing what you sing.
- Mic isolation from the keyboard's own ambient sound (use headphones for the keyboard
  or keep its volume low while singing; only *Claude's* playback is gated).
- Robust onset detection / vibrato handling — basic threshold-based segmentation only.

## Verification

- Headless: builds clean, 26 tests pass. Detection logic compiles against the real
  cpal/pitch-detection APIs (verified from crate source).
- **Manual (required):** with the Behringer connected, set `[voice] enabled = true`,
  run, and sing — confirm the `♪ hearing <note>` readout tracks your pitch, then sing a
  short phrase and confirm the AI reacts. Tune the knobs above to taste.
