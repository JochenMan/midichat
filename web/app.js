// The director. It owns the loop: pick an item, pick a door, present it,
// listen, and answer in sound. A hit resolves, a miss is replayed slower.
// No score and no evaluative text (see .planning/NORTH-STAR.md).

import * as core from './core.js';
import { createIO, sleep } from './io.js';
import { drawStaff } from './staff.js';

const NOTE_MS = 420;
const REPLAY_NOTE_MS = 620; // a replay after a miss is slower, the only hint given
const RESOLVE_MS = 900;
const TURNAROUND_MS = 350; // beat between the phrase ending and the player's turn
const BREATH_MS = 1300; // silence after a round, so rounds do not run together
const ANSWER_TIMEOUT_MS = 20000; // silence before the drill nudges
const SETTLE_MS = 1600; // quiet after a note before a non-matching answer is judged
const HIT_MS = 250; // let the last correct note ring before resolving
const COPY_TIMEOUT_MS = 8000; // how long the free turn after a reveal stays open

const STATE_KEY = 'midichat.web.state.v1';
const LOG_KEY = 'midichat.web.log.v1';
const LOG_MAX = 5000;

const CUES = {
  idle: 'Press Start, then listen and copy.',
  listen: '♪ listen',
  reveal: '♪ like this',
  copy: '→ now you',
  rest: '',
  hear: '→ play it back',
  read: '→ play what you see',
  hit: '✓',
};

const el = {
  staff: document.getElementById('staff'),
  cue: document.getElementById('cue'),
  status: document.getElementById('status'),
  keys: document.getElementById('keys'),
  toggle: document.getElementById('toggle'),
  export: document.getElementById('export'),
};

// ---------- persistence ----------

function load(key, fallback) {
  try {
    const raw = localStorage.getItem(key);
    return raw ? JSON.parse(raw) : fallback;
  } catch {
    return fallback;
  }
}

function save(key, value) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Storage full or blocked: the session still works, it just is not saved.
  }
}

const saved = load(STATE_KEY, null);
const state = saved?.version === 1 ? saved : core.newState();
const log = load(LOG_KEY, []);

function logRound(entry) {
  log.push(entry);
  if (log.length > LOG_MAX) log.splice(0, log.length - LOG_MAX);
  save(LOG_KEY, log);
}

// ---------- input and sound ----------

let noteSink = null; // set while the drill waits for an answer
let current = null; // the round in progress, for debugging

const io = createIO({
  onNote(note) {
    flashKey(note);
    noteSink?.(note);
  },
  onStatus({ inputs, output }) {
    document.body.classList.toggle('has-midi', inputs.length > 0);
    const input = inputs.length > 0
      ? `Keyboard: ${inputs.join(', ')}`
      : 'No MIDI keyboard found. Use the keys below or A S D F G on the computer keyboard.';
    el.status.textContent = `${input} Sound: ${output ? 'keyboard' : 'browser'}.`;
  },
});

function cue(name) {
  el.cue.textContent = CUES[name] ?? '';
  el.cue.dataset.cue = name;
}

/**
 * Wait for the player's answer.
 * Resolves `{ ok, answer }`, or `null` if they stayed silent.
 * A matching ending resolves almost at once. Anything else is only judged
 * after SETTLE_MS of quiet, so hesitating mid-phrase is not a wrong answer.
 */
function awaitAnswer(target, octaveFree, signal, silenceMs = ANSWER_TIMEOUT_MS) {
  return new Promise((resolve, reject) => {
    const answer = [];
    let timer = setTimeout(() => finish(null), silenceMs);

    function cleanup() {
      clearTimeout(timer);
      noteSink = null;
      signal.removeEventListener('abort', onAbort);
    }
    function finish(result) {
      cleanup();
      resolve(result);
    }
    function onAbort() {
      cleanup();
      reject(signal.reason);
    }
    signal.addEventListener('abort', onAbort, { once: true });

    noteSink = (note) => {
      answer.push(note);
      clearTimeout(timer);
      const ok = core.matchesTarget(answer, target, { octaveFree });
      timer = setTimeout(() => finish({ ok, answer }), ok ? HIT_MS : SETTLE_MS);
    };
  });
}

// ---------- the drill loop ----------

async function playRound(signal) {
  const item = core.pickItem(state, Math.random);
  const door = core.pickDoor(item, Math.random);
  const target = item.notes;
  const octaveFree = door === 'hear'; // by ear any octave counts, reading does not
  current = { target, door };

  let attempts = 0;
  let ok = false;
  let leveledUp = false;
  let noteMs = NOTE_MS;
  let play = door === 'hear'; // the read door starts silent: the staff is the question

  drawStaff(el.staff, door === 'read' ? target : []);

  for (;;) {
    if (play) {
      cue('listen');
      await io.playPhrase(target, noteMs, signal);
      await sleep(TURNAROUND_MS, signal);
    }
    cue(door);

    const result = await awaitAnswer(target, octaveFree, signal);
    if (result === null) {
      // Silence. By ear: nudge with a slower replay. Reading: just keep waiting.
      play = door === 'hear';
      noteMs = REPLAY_NOTE_MS;
      continue;
    }

    attempts += 1;
    if (result.ok) {
      ok = true;
      leveledUp = core.record(state, item, door, true);
      break;
    }
    core.record(state, item, door, false);
    if (attempts >= core.MAX_ATTEMPTS) break;

    // Miss: no buzzer. Play it again, slower. For the read door this is the
    // moment the written notes get their sound.
    play = true;
    noteMs = REPLAY_NOTE_MS;
  }

  // Every round ends with eye and ear together: the notes are on the staff
  // and the sound is in the air, whether it was a hit or not.
  drawStaff(el.staff, target);
  let copied = false;
  if (ok) {
    cue('hit');
    await io.playChord(core.TONIC_TRIAD, RESOLVE_MS, signal);
  } else {
    cue('reveal');
    await io.playPhrase(target, REPLAY_NOTE_MS, signal);
    await sleep(TURNAROUND_MS, signal);

    // After hearing the answer the hands want to play it once. That gets a
    // turn of its own, with the notes still on the staff. Otherwise the
    // player is still on this phrase while the next question has already
    // started. It is a free turn: it resolves when they get it, it does not
    // make the item stronger, and silence or a wrong try simply moves on.
    cue('copy');
    const again = await awaitAnswer(target, true, signal, COPY_TIMEOUT_MS);
    if (again?.ok) {
      copied = true;
      cue('hit');
      await io.playChord(core.TONIC_TRIAD, RESOLVE_MS, signal);
    }
  }

  save(STATE_KEY, state);
  logRound({ t: Date.now(), notes: target, door, ok, copied, attempts, level: state.level, leveledUp });

  // A visible gap between rounds: empty staff, no cue. The next question
  // then arrives, it does not just replace the old one.
  drawStaff(el.staff, []);
  cue('rest');
  await sleep(BREATH_MS, signal);
}

let session = null;

async function run(signal) {
  try {
    await sleep(400, signal);
    while (!signal.aborted) await playRound(signal);
  } catch (err) {
    if (!signal.aborted) throw err;
  }
}

function start() {
  io.init();
  session = new AbortController();
  el.toggle.textContent = 'Stop';
  run(session.signal).catch((err) => {
    console.error(err);
    stop();
  });
}

function stop() {
  session?.abort(new DOMException('stopped', 'AbortError'));
  session = null;
  current = null;
  io.allOff();
  save(STATE_KEY, state);
  el.toggle.textContent = 'Start';
  drawStaff(el.staff, []);
  cue('idle');
}

el.toggle.addEventListener('click', () => (session ? stop() : start()));

// ---------- on-screen and computer keyboard ----------

const FIRST_KEY = 60;
const LAST_KEY = 72;
const BLACK = new Set([1, 3, 6, 8, 10]);
const COMPUTER_KEYS = {
  a: 60, w: 61, s: 62, e: 63, d: 64, f: 65, t: 66, g: 67, y: 68, h: 69, u: 70, j: 71, k: 72,
};
const NOTE_NAMES = ['C', 'C♯', 'D', 'D♯', 'E', 'F', 'F♯', 'G', 'G♯', 'A', 'A♯', 'B'];
const keyEls = new Map();

function buildKeys() {
  const whites = [];
  for (let n = FIRST_KEY; n <= LAST_KEY; n++) if (!BLACK.has(n % 12)) whites.push(n);

  for (let n = FIRST_KEY; n <= LAST_KEY; n++) {
    const black = BLACK.has(n % 12);
    const key = document.createElement('button');
    key.type = 'button';
    key.className = black ? 'key black' : 'key white';
    key.tabIndex = -1;
    key.setAttribute('aria-label', NOTE_NAMES[n % 12]);
    key.dataset.note = String(n);
    const hint = document.createElement('span');
    hint.className = 'hint';
    hint.textContent = NOTE_NAMES[n % 12];
    key.append(hint);
    if (black) {
      const whitesBelow = whites.filter((w) => w < n).length;
      key.style.left = `calc(${(whitesBelow * 100) / whites.length}% - var(--black-w) / 2)`;
    }
    key.addEventListener('pointerdown', (event) => {
      event.preventDefault();
      if (session) io.tap(n);
    });
    keyEls.set(n, key);
    el.keys.append(key);
  }
}

function flashKey(note) {
  const key = keyEls.get(note);
  if (!key) return;
  key.classList.add('down');
  setTimeout(() => key.classList.remove('down'), 220);
}

document.addEventListener('keydown', (event) => {
  if (event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
  const note = COMPUTER_KEYS[event.key.toLowerCase()];
  if (note !== undefined && session) io.tap(note);
});

// ---------- export ----------

el.export.addEventListener('click', () => {
  const blob = new Blob([JSON.stringify({ exported: new Date().toISOString(), state, log }, null, 2)], {
    type: 'application/json',
  });
  const link = document.createElement('a');
  link.href = URL.createObjectURL(blob);
  link.download = 'midichat-progress.json';
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 1000);
});

// ---------- boot ----------

buildKeys();
drawStaff(el.staff, []);
cue('idle');

// Debug handle for the console and for browser tests.
globalThis.midichat = {
  state,
  log,
  get current() {
    return current;
  },
};
