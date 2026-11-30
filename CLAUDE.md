# midichat

## The active app is the browser page in `web/`

Since 2026-11-30 the project is a local web page, not the Rust terminal app.
When asked to start, run or change "the app", this is what is meant:

```
python3 -m http.server 8377 --bind 127.0.0.1 --directory web
```

Then open http://127.0.0.1:8377/ in Chrome (Safari has no Web MIDI). Plug the
keyboard in, press Start and allow MIDI. No build step, no config file, no
port names. Tests: `node --test web/core.test.js`.

The Rust code in `src/` (terminal UI, LLM conversation, voice, drill actor) is
kept as reference only. Do not build or start it unless asked for it by name.
`README.md` still describes the oldest version, an MCP server, and is outdated.

## What this is for

Jochen wants to get back to playing his e-piano and move towards playing by
ear. The focus is: playing by ear, reading notes, learning scales, and the
hear, sing, play bridge. `.planning/NORTH-STAR.md` has the background.

- One item (a short phrase) is practised through several doors: hear and play,
  read and play. More doors come later (sing, reverse, multiple choice).
- Scales are the curriculum. C major first, then further keys.
- Feedback on a hit is a green blink, the name of what it was (interval name
  or note names) and a sound that varies: mostly a two-note "bling" on the
  piano, sometimes the phrase repeated quickly, rarely the opening of a
  well-known tune that starts with that interval. Never a score or praise in
  words. The tunes are in `web/songs.js` and are meant to be swapped for ones
  Jochen knows.
- After two misses the answer is shown and played ("like this"), then the
  player gets a free turn to play it ("now you") that does not count.
- Between rounds the staff is empty for a moment, so rounds do not blur.
- No groove, backing track or drum sounds. Jochen decided against that.
- No LLM in the practice loop.

## Parked ideas (from 2026-11-30, not started, do not build unasked)

- Ping mode: the keyboard is always connected at Jochen's desk. Every so often
  the app plays an interval or chord that he plays back while doing other
  work. Ten seconds, then silence again.
- Conversation mode: talking with Claude about music with the keyboard in the
  room, through the original midichat MCP server on `main` (play notes, hear
  what was played).
- Shared memory: melodies Jochen invents in conversation become drill items,
  so his own music becomes the curriculum.
- Hint ladder: hints appear only after a miss, weakest first, and a round
  solved with hints does not count as solid. Hear: slower replay, first note
  on the staff, the contour, all notes. Read: play the phrase, note names,
  the pressed note as a ghost on the staff, lit keys. Never show the pressed
  note permanently in the read door, it turns reading into picture matching.
  Live display of the sung pitch belongs to the sing door, as basic feedback.
  More hint ideas from Jochen: "higher / lower" (says only whether the note
  played was too low or too high), "sing it instead" (answer with the voice
  when the keys cannot be found), and showing the note just played or sung.
- Interval names: first as a passive label when the notes are revealed at the
  end of a round (for example "major third up"), never as a question that
  needs typing or clicking. Later possibly a door "name it, play it".
- Intervals as their own item type: the player is asked for an interval
  ascending and descending. Easiest from any starting key of their choice,
  later from a given key, up and down. Through the same doors as phrases:
  by ear, by name, and sung.
- A low C under the last note of a hit, to keep the sense of home now that
  the fixed C major chord is gone. Not built.

Rule for all of these: never break the flow. Nothing that makes the player
stop, type, click or read a paragraph between rounds.

Agreed order: first confirm the page works with the real keyboard, then ping
mode, then conversation.

## How to work here

- Small steps that Jochen can try at the keyboard right away. No GSD and no
  new planning documents for this.
- The page must keep working without a MIDI keyboard (on-screen keys and
  browser synth), so changes can be tested in a browser without hardware.
- `config.toml` holds API keys and is gitignored. Never commit or print it.
