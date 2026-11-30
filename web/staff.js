// Draws a phrase on a treble staff with VexFlow (loaded as a classic script
// from vendor/vexflow.js, which defines the global `Vex`).

const NAMES = ['c', 'c#', 'd', 'd#', 'e', 'f', 'f#', 'g', 'g#', 'a', 'a#', 'b'];
const WIDTH = 520;
const HEIGHT = 190;
const SCALE = 1.5;
const NOTE_PAD = 14; // space between the clef and the first note
const NOTE_GAP = 52; // horizontal room per quarter note

function vexKey(midi) {
  const name = NAMES[midi % 12];
  const octave = Math.floor(midi / 12) - 1;
  return { key: `${name}/${octave}`, sharp: name.endsWith('#') };
}

/** Draw `notes` (MIDI numbers) as quarter notes. An empty list draws the bare staff. */
export function drawStaff(el, notes) {
  const VF = globalThis.Vex?.Flow ?? globalThis.Vex;
  el.replaceChildren();
  if (!VF?.Renderer) {
    el.textContent = notes.map((n) => vexKey(n).key.replace('/', '').toUpperCase()).join('  ');
    return;
  }

  const renderer = new VF.Renderer(el, VF.Renderer.Backends.SVG);
  renderer.resize(WIDTH, HEIGHT);
  const ctx = renderer.getContext();
  ctx.scale(SCALE, SCALE);

  const stave = new VF.Stave(8, 12, WIDTH / SCALE - 16);
  stave.addClef('treble');
  stave.setContext(ctx).draw();
  if (notes.length === 0) return;

  const staveNotes = notes.map((midi) => {
    const { key, sharp } = vexKey(midi);
    const note = new VF.StaveNote({ keys: [key], duration: 'q', clef: 'treble' });
    if (sharp) note.addModifier(new VF.Accidental('#'), 0);
    return note;
  });

  // Even spacing at a fixed distance per note. The default formatter would
  // stretch two notes across the whole staff, which reads badly.
  stave.setNoteStartX(stave.getNoteStartX() + NOTE_PAD);
  const room = stave.getNoteEndX() - stave.getNoteStartX() - NOTE_PAD;
  const voice = new VF.Voice({ num_beats: notes.length, beat_value: 4 }).setStrict(false);
  voice.addTickables(staveNotes);
  new VF.Formatter().joinVoices([voice]).format([voice], Math.min(room, notes.length * NOTE_GAP));
  voice.draw(ctx, stave);
}
