---
name: flow-mode-slice-1
title: "Flow Mode — Slice 1: Trade Fours"
status: built (pending hardware verification)
captured: 2026-06-23
revised: 2026-06-24
built: 2026-06-24
relates_to: .planning/NORTH-STAR.md
supersedes_design: "Drop-In (continuous backing loop + real-time lock-in) — replaced by led call-and-response"
---

> **Built 2026-06-24** (commit `7e6aff1`). Implemented in `src/actors/conversation.rs`
> (bandmate prompt, kickoff turn, idle-pivot loop, `play_melody` tool) and
> `src/actors/midi_monitor.rs` (`PAUSE_MS = 600`). Reuses the Phase 5 tool-use loop.
> Builds clean; 26 tests pass. **Still needs hardware verification** at the keyboard —
> audible playback, the call-and-response feel, fast turns, and that idle-pivot/kickoff
> behave well live. Sound routes via MIDI through Jochen's keyboard (its own synth).
> Voice (sing-it-back) is the next slice.
---

# Flow Mode — Slice 1: "Trade Fours"

## Why (the skill being trained)

Build the ear→hands skill of **joining**: hear your way into music and find your fit.
Trained as a **led musical call-and-response** — the AI takes the lead, plays at you,
and keeps yanking you in fresh directions, fast and exciting. (See `NORTH-STAR.md`.)

## The feel

Jamming with a bandmate who leads — **not** a drill. No cards, no multiple-choice, no
scores, no "correct ✓", no fixed sequence. The AI mostly **plays**; it **talks only in
short nudges** to point you somewhere ("follow me down a fifth", "now you lead"). You
answer with your hands. It reacts in **sound**, then pivots you somewhere new.

The words are never the reward and never praise — they're a bandmate's nod. The good
feeling comes entirely from the playing and the sound.

## The loop

1. The AI **plays** something — a riff, vamp, chord, or phrase.
2. Optional *short* spoken nudge: "jump in," "echo this," "find home."
3. **You play** on the keys. Your keyboard sounds your notes — fits and clashes both;
   the clash is your ear's teacher.
4. The AI **reacts musically** — fitting → it grooves with you / builds / locks in
   (the reward, in sound); lost → it simplifies, repeats slower, lands on the root to
   hand you the anchor.
5. It **pivots** — new vibe / key / direction. Quick and varied.

## The "directions" it guides you between

The AI **improvises which move to call next, live, from what you just played** — no
fixed order. The repertoire for this slice:

- **Echo me** — plays a short phrase, you play it back (ear → hands).
- **Find home** — vamps, you hunt for the tonic / the note that feels like rest.
- **Join me** — grooves, you find any notes that fit and lock in.
- **Trade** — you play, it answers, you answer back.
- **Follow the move** — it shifts key/chord; you must *hear* the move and go with it.
- **You lead** — you start; it comps under you and makes you sound good.

## What it delivers (MVP)

- On start, the AI **plays first** and opens a session — no reading or setup to begin.
- A fast, turn-based **call-and-response**: it plays → you play → it reacts and pivots.
- The AI **demonstrates by sound** and uses at most a handful of steering words per turn.
- It **changes direction often**, picking the next move live from what you just did.
- Musical reactions are **sonic**: lock-in/groove when you fit; anchor-on-root when
  you're lost. No score, no praise text.

## Explicitly OUT of scope (this slice)

- A **continuous real-time backing track** + lock-in detection (the old "Drop-In"
  design) — replaced by turn-based call-and-response.
- **Strict tempo / groove-in-time** playing (free-time trading is fine for slice 1).
- **Drill mode** / spaced repetition / any Memrise-like card or score UI.
- **Augmentation** (one finger → full chord).
- **Muting / enforcing** "wrong" notes — impossible (keyboard self-sounds) and counter
  to the goal; the clash teaches the ear.
- Any **praise / analysis paragraphs** or teacher persona beyond terse steering.
- Cross-session **progress tracking** / long arc.
- **Voice / singing input** (sing-it-back, play-what-you-sang) — a major capability and
  the natural *next* slice; needs a new mic + monophonic pitch-detection subsystem
  separate from MIDI. Out of scope here, but the end goal it serves ("play what I sing /
  what I hear") is why this slice exists. See `NORTH-STAR.md` → "Voice: the
  hear → sing → play bridge".

## Acceptance criteria (falsifiable)

1. On start, the AI **plays audible music within ~2s without the player playing first.**
2. A turn cycle completes fast: after the player plays a short phrase, the AI responds
   (music ± a brief nudge) **quickly** — target a short pause threshold (default ~600ms,
   tunable), well under v2's 1500ms.
3. The AI's spoken output per turn is **terse** — a short steering phrase, never a
   paragraph of analysis or praise. (Falsifiable: cap/observe response length.)
4. The AI **keeps initiative**: if the player goes silent for a few seconds, the AI
   takes a turn / pivots rather than waiting indefinitely.
5. The AI demonstrably **changes direction** across a session — uses **≥3 distinct
   moves** from the repertoire within a few minutes, chosen from what the player did.
6. When the player echoes/fits, the AI's musical reaction differs audibly from when the
   player misses (e.g. grooves/builds vs. re-anchors on the root).
7. The player's **own keyboard sound is untouched**; the app only adds its own playing
   via MIDI out.

## Hard constraints (from gear + goal)

- **The keyboard makes its own sound** (MIDI to the tower, but sounds its own notes).
  The app can hear input and emit output, but **cannot silence** the player. "Can't-fail"
  is impossible and unwanted — hearing the clash is how the ear learns. The app
  **guides** in sound; it does not enforce.
- **Reward is sonic, never verbal** (`NORTH-STAR.md`).

## Reuses vs. new

**Reuses (shipped in Phase 5):** MIDI in (monitor), note/chord recognition, the
streaming **tool-use loop** that lets the AI play via MIDI, the turn-based architecture.

**New (the change is mostly attitude, not architecture):**
- The AI **leads** — plays first on session start; keeps initiative; pivots on silence.
- **Faster turns** — drop the pause threshold from 1500ms toward ~600ms.
- **New system prompt** — a bandmate running fast, playful call-and-response who
  demonstrates by ear, says few words, never praises, and changes direction often.
- Likely a **move-selection** notion so the AI varies the "direction" deliberately.

## Open implementation questions (resolve in discuss/plan)

- **Sound source for the AI's playing:** route MIDI-out to the keyboard's own synth
  (multi-timbral / GM channels) vs. a softsynth on the tower; confirm what plays back
  while the player also plays.
- **Proactivity mechanism:** how the AI "takes a turn" on player silence within a
  turn-based loop (idle timer → prompt the model to continue).
- **Keeping it terse + musical:** prompt/temperature/max-tokens settings so it plays
  more than it talks.
- **Move variety:** purely prompt-driven, or a lightweight director that nudges which
  move comes next.
