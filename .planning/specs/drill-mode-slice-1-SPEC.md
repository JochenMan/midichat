---
name: drill-mode-slice-1
title: "Drill Mode — Slice 1: Play What You Hear"
status: spec
captured: 2026-07-14
relates_to: .planning/NORTH-STAR.md
supersedes_design: "LLM-as-director (Trade Fours) — the model stays, but leaves the inner loop"
---

# Drill Mode — Slice 1: "Play What You Hear"

## Why

Trade Fours was built and works, but playing it revealed the flaw: **all musical
direction lived in the LLM.** A model with no memory of what's shaky, no curriculum,
and no difficulty ladder defaults to the safest move — echoing the player back. The
result felt dull, and the roles were ambiguous ("I don't know when I'm supposed to
lead").

The one moment that *did* land was **"Echo this"** — the app plays, the player copies.
That is the Earpeggio call-and-response drill the north star names as canonical, and
it's the hear → play rung of the hear → sing → play bridge.

The north star already said this: borrow **Memrise's structure**. Memrise is not a
chat partner — it's an *engine*. It picks the item, it knows what's shaky, it
resurfaces it. An LLM is the wrong component for that job.

## The core decision

**The app owns the drill loop. The LLM leaves the inner loop entirely.**

Consequences, all of which the player explicitly asked for:

- **Unambiguous roles** — it plays, you copy. Always. No "who leads?" confusion.
- **Zero latency** — no API round-trip between hearing and answering, so it can
  actually feel like music.
- **Runs in the background indefinitely** — no API cost, no drift. The player can
  leave it running and be taught to play by ear while doing other things.

The LLM is not deleted; it is demoted. It may later choose *what territory to open
next* between rounds. It no longer decides every note.

## What it delivers

A deterministic director actor (`src/actors/drill.rs`) that loops forever:

1. **Pick** an item — a shaky one that's due, or a fresh phrase at the current level.
2. **Play** it through the keyboard (gated, so the app doesn't hear its own echo).
3. **Listen** for the player's answer (the existing `UserFinishedPlaying` event, so a
   *sung* answer works identically to a played one).
4. **Compare** and respond **sonically**:
   - **Match** → the phrase resolves (tonic triad). The item gets stronger. Move on.
   - **Miss** → no buzzer, no score, no scolding text. It simply **replays the phrase,
     slower**, and waits again. It does not advance.
5. **Repeat.**

### Curriculum (slice 1)

- Safe set: **C major pentatonic** (`C D E G A` = `[60, 62, 64, 67, 69]`). No wrong-
  sounding note exists in the set — this is the can't-fail zone that kills the
  "everything sounds the same" / "I can't find a key" frustrations.
- Phrases are built from small steps within the set (no wild leaps).
- **Level = phrase length.** Starts at 2 notes, grows to 5 as items become solid.

### Spaced repetition

Each item carries a `strength`. Correct → stronger, and it comes back later. Miss →
reset to shaky, and it comes back soon. Shaky items are preferentially resurfaced.
This is the engine that connects today's session to one weeks away.

### Answer matching

An answer matches if it has the same note sequence as the target, **allowing a
constant octave displacement** (the whole phrase up or down an octave still counts).
Judging by ear, not by keyboard geography — playing the right shape in the wrong
octave is a *right* answer.

Timing and rhythm are **not** judged in this slice.

## Feedback is sonic (non-negotiable)

- No score. No streak. No "Correct!". No buzzer.
- Success = it **resolves**. Miss = it just **plays it again**, slower.
- Text is limited to functional cues (`♪ listen` / `→ your turn`) so the player knows
  whose turn it is. Nothing evaluative ever appears.

## How to enable (config.toml)

```toml
[drill]
enabled = true
```

When enabled, the drill director replaces the LLM conversation manager. Requires a
MIDI output (it must be able to play to you).

## Out of scope (this slice)

- Persistence of item strength across runs (in-memory only for now).
- The LLM choosing what territory to open next.
- Rhythm/groove as the organizing scaffold.
- Flow mode (doodle over a backing) and weaving between drill and flow.
- Augmentation ("one finger → lush chord").
- Naming/multiple-choice drill variants (hear it → name it).

## Verification

**Manual (required):** with `[drill] enabled = true`, run and let it lead. Confirm:
the phrase is audible, copying it correctly makes it resolve and move on, getting it
wrong makes it patiently replay slower without advancing, and the whole thing can run
unattended in the background without wandering.
