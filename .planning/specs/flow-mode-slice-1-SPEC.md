---
name: flow-mode-slice-1
title: "Flow Mode — Slice 1: Drop-In"
status: draft
captured: 2026-06-23
relates_to: .planning/NORTH-STAR.md
---

# Flow Mode — Slice 1: "Drop-In"

## Why (the skill being trained)

Build the ear→hands skill of **joining**: hear your way into a musical context and
find your fit — fast, fun, and across many short, contrasting scenarios. This is the
miniature of dropping into a jam and hearing yourself in. (See `NORTH-STAR.md`.)

The fun is the **variety and pace**: the director drops you into a fresh vibe, you
find your way in, then it yanks you into another. Each scenario stays simple to join;
the *session* feels exciting because new ones keep coming.

## What it delivers (MVP)

- On start, the app immediately plays an audible **backing** — a groove (e.g. drums +
  bass + a simple anchor like a held root/chord) that clearly establishes **one key /
  mode and a vibe**. No reading or setup required to begin.
- Within a scenario the context is **static** — home does not move.
- Jochen plays on his keyboard (which **sounds its own notes** — see constraints).
  His job: hear his way in and find notes that fit the current key.
- The app listens to his MIDI and gives **sonic** feedback: when his recent notes fit
  the scenario's key and he commits/sustains, the backing **rewards him** — settles,
  adds a layer, digs in harder ("locked in"). When notes don't fit, there's simply no
  lock-in; the clash is just *heard*. **No text praise, no score.**
- After a short window (or on a manual "next" trigger), the director drops him into a
  new, **contrasting** scenario — different key and/or groove/mode. Repeat.

## Explicitly OUT of scope (this slice)

- Harmonic **movement within** a scenario (chord changes / following) — variety comes
  from rotating *between* scenarios, not from changes inside one. (Next slice.)
- **Drill mode** / spaced repetition (the other mode in the north star).
- **Augmentation** (one finger → full chord).
- **Muting / enforcing** "wrong" notes — physically impossible here (the keyboard
  self-sounds) and counter to the goal: the clash is the ear-teacher.
- Any **teacher persona** or textual coaching.
- Cross-session **progress tracking** / long arc.
- A visual **lesson UI**. (A tiny functional label — current key / scenario name — is
  allowed; a "teacher" is not.)

## Acceptance criteria (falsifiable)

1. Starting a session produces an audible backing groove in a clear key within ~2s,
   with no text instruction needed to begin.
2. At least **6 distinct scenarios** exist, differing in key and/or groove/mode, and a
   session moves between them.
3. Scenarios **advance quickly** — auto-advance within a short window (default ~30s,
   tunable) and/or a manual "next" trigger (a keypress). Advancing never requires
   reading anything.
4. When the player **sustains notes that fit** the current scenario's key, the app
   produces an audible **"locked-in"** change in the backing within ~1–2s. When the
   played notes do **not** fit, no lock-in occurs (the clash is simply audible).
5. The whole loop runs **hands-free after start**: play → sonic feedback → next
   scenario, with no required reading.
6. The player's **own keyboard sound is untouched**; the app only adds the backing and
   lock-in layers via MIDI out.

## Hard constraints (from gear + goal)

- **The keyboard makes its own sound** (connected to the tower by MIDI but sounds its
  own notes). The app can hear input and emit output, but **cannot silence** what
  Jochen plays. Therefore "can't-fail" is impossible — and unwanted, since hearing the
  clash is how the ear learns. The app **guides** (anchors home in sound), it does not
  enforce.
- **Reward is sonic, never verbal.** Consistent with `NORTH-STAR.md`.

## Open implementation questions (resolve in discuss/plan — not blocking this spec)

- **Backing sound source:** route the app's MIDI-out to the keyboard's own synth
  (multi-timbral / GM channels) vs. a softsynth on the tower. Confirm what the keyboard
  can render while Jochen also plays on it.
- **"Fit" detection:** which scale/chord tones count as fitting per scenario, and the
  threshold/timing that triggers "locked in."
- **Advance cadence:** timed, on-lock-in, manual, or a mix.
- **Backing source:** hand-authored loops vs. generated grooves.

## Architectural note

The current app is **turn-based** (play → 1.5s pause → response). This slice needs a
**continuous real-time backing loop** plus **continuous fit-listening** — neither
exists yet. Expect new infra: a backing/sequencer actor and a continuous note-fit
analyzer. The existing MIDI I/O and note recognition are reusable substrate; the
pause-detection conversation loop is not the engine for this mode.
