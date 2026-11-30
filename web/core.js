// Pure drill logic: no DOM, no audio, no MIDI. Runs under `node --test`.
//
// One item is a short phrase. It is practised through several "doors":
//   hear: the app plays it, the player plays it back
//   read: the app shows it on the staff, the player plays it
// Each door has its own strength, so an item the player can copy by ear but
// cannot read yet keeps coming back through the reading door.

export const SCALE = [60, 62, 64, 65, 67]; // C major, first five notes: C D E F G
export const DOORS = ['hear', 'read'];

export const START_LEVEL = 2; // level = phrase length
export const MAX_LEVEL = 5;
export const SOLID_AT = 2; // strength at which a door counts as solid
export const SOLID_TO_ADVANCE = 3; // solid items needed before phrases grow
export const MAX_ATTEMPTS = 2; // tries at one phrase before it is let go
const MAX_STRENGTH = 9;

export function newState() {
  return { version: 1, level: START_LEVEL, items: [], lastKey: null };
}

export const keyOf = (notes) => notes.join('-');

/** Small seeded PRNG (mulberry32) so tests are repeatable. */
export function seededRng(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Build a phrase from the set using small steps: singable, no wild leaps. */
export function makePhrase(rng, level, set = SCALE) {
  let pos = Math.floor(rng() * set.length);
  const notes = [set[pos]];
  while (notes.length < level) {
    // Step by -2, -1, +1 or +2 within the set, never standing still.
    let step = Math.floor(rng() * 4) - 2;
    if (step >= 0) step += 1;
    const next = Math.min(set.length - 1, Math.max(0, pos + step));
    if (next === pos) continue;
    pos = next;
    notes.push(set[pos]);
  }
  return notes;
}

/**
 * Judge only the LAST `target.length` notes the player produced. Hunting for
 * the key, false starts and noodling do not count against them, only how they
 * finish.
 *
 * With `octaveFree`, the whole phrase may sit any number of octaves away: by
 * ear, the right shape in the wrong octave is a right answer. Reading is
 * judged at the written pitch, so the read door passes `octaveFree: false`.
 */
export function matchesTarget(answer, target, { octaveFree = true } = {}) {
  if (target.length === 0 || answer.length < target.length) return false;
  const tail = answer.slice(answer.length - target.length);
  const offset = tail[0] - target[0];
  if (octaveFree ? offset % 12 !== 0 : offset !== 0) return false;
  return tail.every((n, i) => n - target[i] === offset);
}

export const isSolid = (item) => DOORS.every((d) => item.strength[d] >= SOLID_AT);

function newItem(notes) {
  return { key: keyOf(notes), notes, strength: { hear: 0, read: 0 }, seen: 0 };
}

/**
 * Prefer a shaky item (the spaced-repetition engine), otherwise bring in a
 * phrase at the current level. The item just played never comes straight
 * back: a phrase the player just missed is the shakiest one there, and
 * without this rule the drill would grind on it forever.
 */
export function pickItem(state, rng) {
  const shaky = state.items.filter((i) => !isSolid(i) && i.key !== state.lastKey);

  let item = null;
  if (shaky.length > 0 && rng() < 0.5) {
    item = shaky[Math.floor(rng() * shaky.length)];
  } else {
    for (let tries = 0; tries < 12 && !item; tries++) {
      const notes = makePhrase(rng, state.level);
      const key = keyOf(notes);
      if (key === state.lastKey) continue;
      item = state.items.find((i) => i.key === key) ?? null;
      if (!item) {
        item = newItem(notes);
        state.items.push(item);
      }
    }
    if (!item) item = shaky[0] ?? state.items.find((i) => i.key !== state.lastKey) ?? state.items[0];
  }

  state.lastKey = item.key;
  return item;
}

/** Send the item through its weaker door. A tie is decided by chance. */
export function pickDoor(item, rng) {
  const { hear, read } = item.strength;
  if (hear !== read) return hear < read ? 'hear' : 'read';
  return rng() < 0.5 ? 'hear' : 'read';
}

/** Record a result. Returns true if the phrases just got longer. */
export function record(state, item, door, ok) {
  item.seen += 1;
  item.strength[door] = ok ? Math.min(MAX_STRENGTH, item.strength[door] + 1) : 0;

  const solid = state.items.filter((i) => i.notes.length === state.level && isSolid(i)).length;
  if (solid >= SOLID_TO_ADVANCE && state.level < MAX_LEVEL) {
    state.level += 1;
    return true;
  }
  return false;
}

// ---------- names and rewards ----------

export const NOTE_NAMES = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'];

const INTERVAL_NAMES = [
  'unison', 'minor second', 'major second', 'minor third', 'major third', 'perfect fourth',
  'tritone', 'perfect fifth', 'minor sixth', 'major sixth', 'minor seventh', 'major seventh', 'octave',
];

/** What a phrase is called: two notes are an interval, more are spelled out. */
export function describe(notes) {
  if (notes.length === 2) {
    const diff = notes[1] - notes[0];
    const size = Math.abs(diff);
    const name = INTERVAL_NAMES[size] ?? `${size} semitones`;
    return diff === 0 ? name : `${name} ${diff > 0 ? 'up' : 'down'}`;
  }
  return notes.map((n) => NOTE_NAMES[n % 12]).join(' ');
}

/**
 * Which sound a hit gets. It varies on purpose: a reward that is always the
 * same turns into a buzzer and stops being heard.
 *   bling:  a short neutral sparkle, the usual case
 *   repeat: the phrase itself again, quickly
 *   quote:  the opening of a well-known tune that starts with this interval
 */
export function pickReward(notes, rng, hasSong) {
  const r = rng();
  if (notes.length === 2 && hasSong && r < 0.15) return 'quote';
  if (r < (notes.length === 2 ? 0.4 : 0.3)) return 'repeat';
  return 'bling';
}
