# MidiChat — North Star

*Captured 2026-06-23, from a vision conversation with Jochen.*

> **This supersedes the "AI music teacher that gives text feedback" framing in
> PROJECT.md / ROADMAP.md for the *motivational core* of the product.** The v2.0
> tech (MIDI in/out, chord recognition, Claude tool use to play chords) is
> reusable substrate — but the product it serves is described here.

## The one principle

**The reward is the sound, never the words.** Motivation comes from the moment
Jochen's hands make something that *feels like music*. An AI typing "nice voicing!"
is worthless — at best noise, at worst patronizing. There is **no teacher persona**.
Text drops to near-zero (functional readouts at most). The AI's job is not to talk;
it's to **run the music**.

## Who this is for

Jochen. Strong natural rhythm (beatboxer) — but beatbox is *not* a focus, it was
just the origin story. He is **not yet fluent in the language of melody and harmony**.
He has practice routines but can't yet move between them without stopping to think,
and the thinking kills the flow and the follow-through. The dream: not having to
decide what to practice next — a great teacher's *instinct* for "now try this,"
without the teacher's voice.

The far goal: be able to sit at a keyboard and comp fluently — make music on demand.

## Two frustrations to kill

1. **"I can't find a key."** — a physical/spatial problem.
2. **"Everything sounds the same."** — lack of harmonic variety / sense of progress.

## Two proven engines (things that already worked on Jochen's brain)

We build on what has *already* hooked him, not on what we'd invent.

1. **Doodle-over-a-backing-track** — playing into an existing musical context and
   feeling like he *fits*. This is the feel-good payoff; the "I'm making music" hit.
2. **Memrise** (how he learned Chinese) — fast, the same item attacked from many
   angles back-to-back (recognize → multiple-choice → produce → reverse), zero
   decision fatigue, spaced repetition quietly choosing what to resurface. This is
   the **blueprint for the director's behavior.**
   - **Borrow Memrise's structure, NOT its buzzer.** No "Correct! +10," no score,
     no scold. Confirmation is *sonic*.

## Voice: the hear → sing → play bridge

Jochen's most fluent instrument is his **voice/ear** — the easiest thing for him is to
*hear something and sing it back*. So singing is the bridge from audiation to the keys:

1. **Hear → sing** (ear → voice) — the app plays, he sings it back. Lowest-friction
   proof that he heard it.
2. **Sing → play** (voice → hands) — he sings a note/phrase, the app catches the pitch,
   and he finds it on the keyboard; the app confirms *in sound* when his hands match
   his voice.
3. **Hear → play** (the goal) — the two fused: play what you hear, routed through the
   voice you already trust.

This makes **"play what I sing"** and **"play what I hear"** first-class goals, with the
voice as the scaffolding that gets the hands there. New moves it unlocks: **sing it
back**, **play what you sang**, **play what you hear**.

**Technical reality:** voice input is a *new subsystem* — microphone capture +
monophonic pitch detection (voice → notes), separate from the MIDI path. Mature,
well-understood tech, but real new work (incl. audio capture on NixOS). It is its own
pillar / build slice, **not** a free add to the keyboard call-and-response.

## The shape: two modes the director weaves between

The **director takes the wheel** (full autopilot) and fluidly swaps modes — that
back-and-forth *is* the experience Jochen described from the start.

- **Drill mode (Memrise-style):** builds vocabulary + ear, fast and multimodal:
  - hear it → name it (multiple choice — low barrier, tired-day mode)
  - hear it → play it back (the Earpeggio drill)
  - name/show it → play it (production / recall)
  - you play → it reflects back what it was (reverse)
  - Spaced repetition tracks **solid vs. shaky** shapes/sounds and resurfaces the
    shaky ones — this is the engine that connects today's session to one weeks away.
- **Flow mode (doodle over an evolving backing):** where the drilled material gets
  *applied* and the musical reward lives. The app is the band; Jochen improvises;
  the director rotates the harmony over time (e.g. around the circle of fifths,
  where most notes carry over) so it keeps opening into new territory — directly
  attacking "everything sounds the same."

Typical loop: drill a few items → "now just play over this groove using what you
just drilled" → back to drilling. No decision fatigue, ever.

## Feedback is sonic

- Nail it → the band locks in / the chord resolves / it sounds *right*.
- Miss it → no buzzer, no score, no scolding text — it just doesn't resolve, and
  gently nudges. The drill itself *feels* like music, not a test.

## Content building blocks (from NewJazz / Oliver, + Earpeggio)

- **Pentatonic "hand grip" + perfect-5th chaining:** fix the five fingers to a
  minor-pentatonic shape `[0,3,5,7,10]`; only transpose the root by ±7 semitones.
  Adjacent grips share 4 of 5 notes → smooth, and **0% chance of a wrong note.**
  Perfect for the can't-fail safe zone *and* for smooth harmonic movement.
- **Min9 + circle-of-fifths two-finger voice leading:** min9 = root (LH) + a maj7
  on the ♭3 (RH). To move clockwise a fifth, move only two fingers a step. A
  gorgeous, low-movement drill for seamless jazz harmony.
- **Earpeggio-style call-and-response** as the canonical ear/play-back drill.

## Decisions made (all reversible once Jochen can actually play it)

- **Start constrained** — a *can't-fail safe zone* (off-zone notes are ignored/muted)
  so the "can't find a key" frustration is gone and the good feeling is guaranteed.
  This is the starting default, chosen to protect the reward loop.
- **Augmentation held in reserve** — "one finger → full lush chord" is a known
  lever to pull later if the safe-zone doodle feels too thin. Not built first.
- **Director = full autopilot** for now (Jochen asked it to take the wheel).

## Open questions — to be answered by *playing*, not by discussion

These are experiential; Jochen's gut decides the first time he sits down:

1. **Constrain vs. live keys + guidance** — start constrained; loosen if it feels
   too on-rails.
2. **Augmentation: magic or cheating?** — pull the lever and feel it.
3. Whether/when **rhythm** should become the organizing scaffold (his strength),
   given the drills could run in a groove rather than free/rubato.

## Architectural implication (flagged, not yet actioned)

The current interaction is **turn-based**: play → 1.5 s pause → response. The vision
(fluid back-and-forth, drills in quick succession, anything in *time*/groove) fights
that model. The shape of the interaction will likely have to change — the
pause-detection conversation loop is v1/v2 substrate, not the end state.

---
*Next time we pick up the vision, start from here — not from the teacher-text framing.*
