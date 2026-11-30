// Sound and input. Talks to the keyboard through Web MIDI when one is there,
// and falls back to a small browser synth plus on-screen keys when not, so
// the page is usable (and testable) without any hardware.

const GUARD_MS = 250; // input stays muted this long after the app stops playing
const VELOCITY = 80;
const TAP_MS = 350;

/** Sleep that rejects when the signal aborts, so a stopped session unwinds. */
export function sleep(ms, signal) {
  return new Promise((resolve, reject) => {
    if (signal?.aborted) return reject(signal.reason);
    const onAbort = () => {
      clearTimeout(timer);
      reject(signal.reason);
    };
    const timer = setTimeout(() => {
      signal?.removeEventListener('abort', onAbort);
      resolve();
    }, ms);
    signal?.addEventListener('abort', onAbort, { once: true });
  });
}

// Virtual loopback ports are not instruments: ALSA always offers "Midi Through",
// and macOS offers the "IAC Driver" bus when it is enabled.
const usable = (port) => !/through|iac driver/i.test(port.name || '');

export function createIO({ onNote, onStatus }) {
  let audio = null;
  let midi = null;
  let out = null;
  let gateDepth = 0; // > 0 while the app is playing: the player's input is ignored
  const voices = new Map(); // synth voices by note
  const sounding = new Set();

  function report() {
    const inputs = midi ? [...midi.inputs.values()].filter(usable).map((p) => p.name) : [];
    onStatus({ inputs, output: out ? out.name : null });
  }

  function rescan() {
    if (!midi) return report();
    for (const port of midi.inputs.values()) {
      port.onmidimessage = usable(port) ? onMidiMessage : null;
    }
    out = [...midi.outputs.values()].filter(usable)[0] ?? null;
    report();
  }

  function onMidiMessage(event) {
    const [status, note, velocity] = event.data;
    const isNoteOn = (status & 0xf0) === 0x90 && velocity > 0;
    if (isNoteOn && gateDepth === 0) onNote(note, 'midi');
  }

  /** Must be called from a user gesture (the browser requires it for audio). */
  function init() {
    if (audio) {
      audio.resume?.();
      return;
    }
    const Ctx = globalThis.AudioContext ?? globalThis.webkitAudioContext;
    audio = Ctx ? new Ctx() : null;
    report();

    // Not awaited: the permission prompt may stay open for a while, and the
    // page must work on screen keys in the meantime.
    if (navigator.requestMIDIAccess) {
      navigator.requestMIDIAccess().then(
        (access) => {
          midi = access;
          midi.onstatechange = rescan;
          rescan();
        },
        () => report(),
      );
    }
  }

  function synthOn(note) {
    if (!audio) return;
    synthOff(note);
    const t = audio.currentTime;
    const osc = audio.createOscillator();
    const gain = audio.createGain();
    osc.type = 'triangle';
    osc.frequency.value = 440 * 2 ** ((note - 69) / 12);
    gain.gain.setValueAtTime(0, t);
    gain.gain.linearRampToValueAtTime(0.22, t + 0.012);
    osc.connect(gain).connect(audio.destination);
    osc.start(t);
    voices.set(note, { osc, gain });
  }

  function synthOff(note) {
    const voice = voices.get(note);
    if (!voice) return;
    voices.delete(note);
    const t = audio.currentTime;
    voice.gain.gain.cancelScheduledValues(t);
    voice.gain.gain.setTargetAtTime(0, t, 0.06);
    voice.osc.stop(t + 0.5);
  }

  function noteOn(note, velocity = VELOCITY) {
    sounding.add(note);
    if (out) out.send([0x90, note, velocity]);
    else synthOn(note);
  }

  function noteOff(note) {
    sounding.delete(note);
    if (out) out.send([0x80, note, 0]);
    else synthOff(note);
  }

  function allOff() {
    for (const note of [...sounding]) noteOff(note);
  }

  /** Run `play` with the player's input muted, plus a short guard afterwards. */
  async function gated(play) {
    gateDepth += 1;
    try {
      await play();
    } finally {
      allOff();
      setTimeout(() => {
        gateDepth -= 1;
      }, GUARD_MS);
    }
  }

  function playPhrase(notes, noteMs, signal) {
    return gated(async () => {
      for (const note of notes) {
        noteOn(note);
        await sleep(noteMs * 0.9, signal);
        noteOff(note);
        await sleep(noteMs * 0.1, signal);
      }
    });
  }

  /** Play `steps` of `{ note, ms }` one after another, each with its own length. */
  function playSequence(steps, signal, velocity = VELOCITY) {
    return gated(async () => {
      for (const { note, ms } of steps) {
        noteOn(note, velocity);
        await sleep(ms * 0.9, signal);
        noteOff(note);
        await sleep(ms * 0.1, signal);
      }
    });
  }

  /** A note from the on-screen or computer keyboard. It has to sound itself. */
  function tap(note) {
    if (gateDepth > 0) return;
    noteOn(note);
    setTimeout(() => noteOff(note), TAP_MS);
    onNote(note, 'screen');
  }

  return { init, playPhrase, playSequence, tap, allOff };
}
