// Run with: node --test web/core.test.js
import test from 'node:test';
import assert from 'node:assert/strict';
import {
  SCALE, START_LEVEL, SOLID_AT, SOLID_TO_ADVANCE,
  newState, seededRng, makePhrase, matchesTarget, pickItem, pickDoor, record, isSolid,
} from './core.js';

test('matchesTarget: exact phrase matches', () => {
  assert.equal(matchesTarget([60, 62, 64], [60, 62, 64]), true);
});

test('matchesTarget: a whole-phrase octave shift counts by ear', () => {
  assert.equal(matchesTarget([72, 74, 76], [60, 62, 64]), true);
  assert.equal(matchesTarget([48, 50, 52], [60, 62, 64]), true);
});

test('matchesTarget: octave shift does not count when reading', () => {
  assert.equal(matchesTarget([72, 74, 76], [60, 62, 64], { octaveFree: false }), false);
  assert.equal(matchesTarget([60, 62, 64], [60, 62, 64], { octaveFree: false }), true);
});

test('matchesTarget: only the last notes are judged', () => {
  assert.equal(matchesTarget([65, 67, 60, 60, 62, 64], [60, 62, 64]), true);
});

test('matchesTarget: wrong shape, mixed octaves and short answers miss', () => {
  assert.equal(matchesTarget([60, 62, 65], [60, 62, 64]), false);
  assert.equal(matchesTarget([60, 74, 64], [60, 62, 64]), false);
  assert.equal(matchesTarget([62, 64, 66], [60, 62, 64]), false); // transposed, not an octave
  assert.equal(matchesTarget([60, 62], [60, 62, 64]), false);
  assert.equal(matchesTarget([], []), false);
});

test('makePhrase: right length, inside the scale, small steps, never repeats a note', () => {
  const rng = seededRng(7);
  for (let level = 2; level <= 5; level++) {
    for (let i = 0; i < 200; i++) {
      const p = makePhrase(rng, level);
      assert.equal(p.length, level);
      for (let n = 0; n < p.length; n++) {
        assert.ok(SCALE.includes(p[n]));
        if (n > 0) {
          const jump = Math.abs(SCALE.indexOf(p[n]) - SCALE.indexOf(p[n - 1]));
          assert.ok(jump >= 1 && jump <= 2, `jump ${jump} in ${p}`);
        }
      }
    }
  }
});

test('pickItem: the same item never comes twice in a row', () => {
  const rng = seededRng(42);
  const state = newState();
  let last = null;
  for (let i = 0; i < 500; i++) {
    const item = pickItem(state, rng);
    assert.notEqual(item.key, last);
    last = item.key;
    record(state, item, pickDoor(item, rng), rng() < 0.6);
  }
});

test('pickItem: no duplicate items are stored', () => {
  const rng = seededRng(3);
  const state = newState();
  for (let i = 0; i < 300; i++) record(state, pickItem(state, rng), 'hear', false);
  const keys = state.items.map((i) => i.key);
  assert.equal(new Set(keys).size, keys.length);
});

test('pickDoor: the weaker door is chosen', () => {
  const rng = seededRng(1);
  assert.equal(pickDoor({ strength: { hear: 0, read: 2 } }, rng), 'hear');
  assert.equal(pickDoor({ strength: { hear: 3, read: 1 } }, rng), 'read');
});

test('record: a hit strengthens one door, a miss resets it', () => {
  const state = newState();
  const item = pickItem(state, seededRng(5));
  record(state, item, 'hear', true);
  record(state, item, 'hear', true);
  assert.deepEqual(item.strength, { hear: 2, read: 0 });
  assert.equal(isSolid(item), false); // reading is still shaky
  record(state, item, 'hear', false);
  assert.deepEqual(item.strength, { hear: 0, read: 0 });
  assert.equal(item.seen, 3);
});

test('record: phrases grow once enough items are solid through both doors', () => {
  const rng = seededRng(11);
  const state = newState();
  let grew = false;
  const solidify = (item) => {
    for (const door of ['hear', 'read']) {
      for (let i = 0; i < SOLID_AT; i++) grew = record(state, item, door, true) || grew;
    }
  };
  const seen = new Set();
  while (seen.size < SOLID_TO_ADVANCE) {
    const item = pickItem(state, rng);
    if (seen.has(item.key)) continue;
    seen.add(item.key);
    assert.equal(state.level, START_LEVEL);
    solidify(item);
  }
  assert.equal(grew, true);
  assert.equal(state.level, START_LEVEL + 1);
});

test('state survives a JSON round trip', () => {
  const rng = seededRng(9);
  const state = newState();
  for (let i = 0; i < 20; i++) record(state, pickItem(state, rng), pickDoor({ strength: { hear: 0, read: 0 } }, rng), true);
  const copy = JSON.parse(JSON.stringify(state));
  assert.deepEqual(copy, state);
  assert.ok(pickItem(copy, rng).notes.length >= START_LEVEL);
});
