//! Drill Mode — "Play What You Hear" (drill-mode-slice-1-SPEC.md).
//!
//! A deterministic director. It plays a phrase, listens for the answer, and responds
//! SONICALLY: a correct answer resolves, a wrong one just gets replayed slower. No
//! score, no buzzer, no evaluative text — the reward is the sound (NORTH-STAR.md).
//!
//! The LLM is not called here at all. That is the point: no round-trip latency, no
//! drift, and it can run in the background indefinitely.

use anyhow::Result;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::events::SystemEvent;
use crate::midi::{self, PlaybackGate, SharedCollector};
use crate::types::MusicalEvent;

/// The can't-fail safe zone: C major pentatonic, across two octaves so the drill has
/// somewhere to go. No note in this set can sound wrong against another, so a miss is
/// never punished by an ugly noise.
const SAFE_SET: [u8; 10] = [60, 62, 64, 67, 69, 72, 74, 76, 79, 81]; // C D E G A, x2

/// The chord a correct answer resolves into.
const TONIC_TRIAD: [u8; 3] = [60, 64, 67]; // C major

const START_LEVEL: usize = 2;
const MAX_LEVEL: usize = 5;

/// Strength at which an item counts as "solid".
const SOLID_AT: u8 = 2;
/// Solid items needed at the current level before the phrases get longer.
const SOLID_TO_ADVANCE: usize = 3;

const NOTE_MS: u64 = 420;
/// A replay after a miss is slower — the only "hint" the drill ever gives.
const REPLAY_NOTE_MS: u64 = 620;
/// Silence before the drill nudges with a replay instead of waiting forever.
const ANSWER_TIMEOUT_SECS: u64 = 20;
/// How long the player may hesitate BETWEEN notes before the answer counts as finished.
/// The MIDI monitor cuts a phrase after a short gap (tuned for fast trading), but a
/// player hunting for a note by ear pauses far longer than that -- so the drill stitches
/// those fragments back together instead of judging each note as its own answer.
const SETTLE_MS: u64 = 1600;
/// Beat between the phrase ending and the player's turn, so it doesn't feel rushed.
const TURNAROUND_MS: u64 = 350;
/// Silence after a resolution, before the next question. The chord needs to ring, and
/// the player needs to hear where one round ends and the next begins.
const BREATH_MS: u64 = 1300;
/// Attempts at one phrase before the drill moves on. It does NOT grind you against a
/// shape you can't hear yet -- it lets it go and resurfaces it later, which is what
/// keeps the session varied and stops it replaying one phrase forever.
const MAX_ATTEMPTS: u8 = 2;

struct Item {
    notes: Vec<u8>,
    strength: u8,
}

/// xorshift64* — a tiny PRNG so the drill doesn't need the `rand` crate.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

pub async fn run(
    mut event_rx: mpsc::Receiver<SystemEvent>,
    event_tx: mpsc::Sender<SystemEvent>,
    shutdown: CancellationToken,
    output: Arc<Mutex<midir::MidiOutputConnection>>,
    gate: PlaybackGate,
    collector: Option<SharedCollector>,
) -> Result<()> {
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    let mut rng = Rng::new(seed);

    event_tx
        .send(SystemEvent::Info {
            message: "Drill: Play What You Hear. Listen, then copy.".to_string(),
        })
        .await?;

    let mut items: Vec<Item> = Vec::new();
    let mut level = START_LEVEL;
    let mut last_idx: Option<usize> = None;

    loop {
        if shutdown.is_cancelled() {
            break;
        }

        // A visible break, so one round never reads as a continuation of the last.
        event_tx
            .send(SystemEvent::Info {
                message: "──────────".to_string(),
            })
            .await?;

        // --- 1. Pick: resurface a shaky item, or mint a fresh phrase at this level.
        let idx = pick_item(&mut items, &mut rng, level, last_idx);
        last_idx = Some(idx);
        let target = items[idx].notes.clone();

        // --- 2. Play it, and 3. listen for the answer. A miss replays slower and
        // does NOT advance -- the drill waits for you to get it.
        let mut note_ms = NOTE_MS;
        let mut attempts = 0u8;
        loop {
            if shutdown.is_cancelled() {
                return Ok(());
            }

            play_phrase(&target, note_ms, &output, &gate, collector.as_ref(), &event_tx).await?;
            tokio::time::sleep(Duration::from_millis(TURNAROUND_MS)).await;

            event_tx
                .send(SystemEvent::Info {
                    message: "→ your turn — play it back".to_string(),
                })
                .await?;

            match await_answer(&mut event_rx, &event_tx, &shutdown).await? {
                Some(answer) => {
                    if matches_target(&answer, &target) {
                        // Sonic confirmation: it resolves. That is the whole reward --
                        // the cue just says WHICH thing the sound means.
                        event_tx.send(SystemEvent::Info {
                            message: "✓ that's it".to_string(),
                        }).await?;
                        resolve(&output, &gate, collector.as_ref(), &event_tx).await?;
                        items[idx].strength = items[idx].strength.saturating_add(1);
                        break;
                    }
                    // Miss: no buzzer, no scolding. Play it again, slower -- but only
                    // so many times. Then let it go and move to something else.
                    items[idx].strength = 0;
                    attempts += 1;
                    if attempts >= MAX_ATTEMPTS {
                        event_tx.send(SystemEvent::Info {
                            message: "— leaving that one for now".to_string(),
                        }).await?;
                        break;
                    }
                    event_tx.send(SystemEvent::Info {
                        message: "↺ again, slower".to_string(),
                    }).await?;
                    note_ms = REPLAY_NOTE_MS;
                }
                // Silence: nudge by replaying, and keep waiting. This is what lets the
                // drill run in the background while the player is doing something else.
                None => note_ms = REPLAY_NOTE_MS,
            }
        }

        // --- 4. Grow the phrases once enough shapes at this level are solid.
        let solid = items
            .iter()
            .filter(|i| i.notes.len() == level && i.strength >= SOLID_AT)
            .count();
        if solid >= SOLID_TO_ADVANCE && level < MAX_LEVEL {
            level += 1;
        }
    }

    Ok(())
}

/// Prefer a shaky item (that's the spaced-repetition engine); otherwise mint a new one.
///
/// `avoid` is the item we just walked away from. It must NOT come straight back: a
/// phrase you just failed is by definition the shakiest one there, so without this the
/// drill hands you the same phrase again immediately and grinds forever. Let it go —
/// it will resurface later, which is the whole point of spaced repetition.
fn pick_item(items: &mut Vec<Item>, rng: &mut Rng, level: usize, avoid: Option<usize>) -> usize {
    let shaky: Vec<usize> = items
        .iter()
        .enumerate()
        .filter(|(n, i)| i.strength < SOLID_AT && Some(*n) != avoid)
        .map(|(n, _)| n)
        .collect();

    // Resurface a shaky shape often, but keep introducing new material so the session
    // never narrows down onto one phrase.
    if !shaky.is_empty() && rng.below(10) < 5 {
        return shaky[rng.below(shaky.len())];
    }

    items.push(Item {
        notes: make_phrase(rng, level),
        strength: 0,
    });
    items.len() - 1
}

/// Build a phrase from the safe set using small steps — singable, no wild leaps.
fn make_phrase(rng: &mut Rng, level: usize) -> Vec<u8> {
    let mut pos = rng.below(SAFE_SET.len());
    let mut notes = vec![SAFE_SET[pos]];

    while notes.len() < level {
        // Step by -2..=2 within the set, never standing still.
        let step = rng.below(4) as i32 - 2;
        let step = if step >= 0 { step + 1 } else { step };
        let next = (pos as i32 + step).clamp(0, SAFE_SET.len() as i32 - 1) as usize;
        if next == pos {
            continue;
        }
        pos = next;
        notes.push(SAFE_SET[pos]);
    }
    notes
}

/// Judge only the LAST `target.len()` notes the player produced before they stopped.
///
/// This is what makes the drill usable: you can hunt for the key, fumble, false-start,
/// noodle around — none of it counts against you. Only how you *finish* is the answer,
/// which is how a person listening to you would judge it. Requiring a clean isolated
/// take was re-introducing the "I can't find a key" frustration the whole product exists
/// to kill.
///
/// A constant octave displacement still counts: playing the right shape in the wrong
/// octave is a RIGHT answer, judged by ear, not by keyboard geography.
fn matches_target(answer: &[u8], target: &[u8]) -> bool {
    if target.is_empty() || answer.len() < target.len() {
        return false;
    }
    let tail = &answer[answer.len() - target.len()..];

    let offset = tail[0] as i32 - target[0] as i32;
    if offset % 12 != 0 {
        return false;
    }
    tail.iter()
        .zip(target)
        .all(|(a, t)| *a as i32 - *t as i32 == offset)
}

/// Reduce what the player produced to a melody line. Works identically for a phrase
/// that was SUNG, since voice input emits the same events.
fn melody_of(events: &[MusicalEvent]) -> Vec<u8> {
    events
        .iter()
        .filter_map(|e| match e {
            MusicalEvent::Notes { notes, .. } => notes.first().copied(),
            MusicalEvent::Rest { .. } => None,
        })
        .collect()
}

/// Wait for the player's answer, forwarding everything else to the UI. `None` means
/// they stayed silent long enough that the drill should nudge.
///
/// Notes are ACCUMULATED across however many fragments the monitor emits: once the
/// player starts, the drill gives them `SETTLE_MS` of quiet after each note before it
/// decides the answer is complete. Hesitating mid-phrase is not a wrong answer.
async fn await_answer(
    event_rx: &mut mpsc::Receiver<SystemEvent>,
    event_tx: &mpsc::Sender<SystemEvent>,
    shutdown: &CancellationToken,
) -> Result<Option<Vec<u8>>> {
    let mut answer: Vec<u8> = Vec::new();

    let deadline = tokio::time::sleep(Duration::from_secs(ANSWER_TIMEOUT_SECS));
    tokio::pin!(deadline);

    loop {
        tokio::select! {
            _ = shutdown.cancelled() => return Ok(Some(Vec::new())),

            // Fired either because the player never started (nudge) or because they
            // have now been quiet long enough that the phrase is done.
            _ = &mut deadline => {
                return Ok(if answer.is_empty() { None } else { Some(answer) });
            }

            maybe = event_rx.recv() => {
                match maybe {
                    None => return Ok(None),
                    Some(SystemEvent::UserFinishedPlaying { events }) => {
                        let melody = melody_of(&events);
                        event_tx.send(SystemEvent::UserFinishedPlaying { events }).await?;
                        if !melody.is_empty() {
                            answer.extend(melody);
                            // They're mid-phrase — give them room for the next note.
                            deadline.as_mut().reset(
                                tokio::time::Instant::now() + Duration::from_millis(SETTLE_MS),
                            );
                        }
                    }
                    Some(other) => {
                        let _ = event_tx.send(other).await;
                    }
                }
            }
        }
    }
}

/// Play notes one after another, gated so the app never hears its own echo.
async fn play_phrase(
    notes: &[u8],
    note_ms: u64,
    output: &Arc<Mutex<midir::MidiOutputConnection>>,
    gate: &PlaybackGate,
    collector: Option<&SharedCollector>,
    event_tx: &mpsc::Sender<SystemEvent>,
) -> Result<()> {
    event_tx
        .send(SystemEvent::Info {
            message: format!("♪ listen ({} notes)", notes.len()),
        })
        .await?;

    let conn = Arc::clone(output);
    let seq = notes.to_vec();
    gate.store(true, Ordering::Relaxed);
    let handle = tokio::task::spawn_blocking(move || {
        let mut c = conn.lock().unwrap();
        for &n in &seq {
            midi::play_simultaneous_notes_for_duration(&mut c, &[n], note_ms);
        }
    });
    let result = handle.await;

    tokio::time::sleep(Duration::from_millis(250)).await;
    if let Some(c) = collector {
        midi::clear_collector(c);
    }
    gate.store(false, Ordering::Relaxed);
    result?;
    Ok(())
}

/// The sonic reward: the phrase resolves into its tonic.
async fn resolve(
    output: &Arc<Mutex<midir::MidiOutputConnection>>,
    gate: &PlaybackGate,
    collector: Option<&SharedCollector>,
    event_tx: &mpsc::Sender<SystemEvent>,
) -> Result<()> {
    let conn = Arc::clone(output);
    gate.store(true, Ordering::Relaxed);
    let handle = tokio::task::spawn_blocking(move || {
        let mut c = conn.lock().unwrap();
        midi::play_simultaneous_notes_for_duration(&mut c, &TONIC_TRIAD, 700);
    });
    let result = handle.await;

    tokio::time::sleep(Duration::from_millis(250)).await;
    if let Some(c) = collector {
        midi::clear_collector(c);
    }
    gate.store(false, Ordering::Relaxed);
    result?;

    // No line for the chord itself -- you can HEAR it resolve, and "✓ that's it" already
    // said what it means. Naming it too was just noise.

    // Let the resolution ring before the next question starts. Without this breath the
    // chord and the next phrase run together and you can't hear where the question begins.
    tokio::time::sleep(Duration::from_millis(BREATH_MS)).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_answer_matches() {
        assert!(matches_target(&[60, 62, 64], &[60, 62, 64]));
    }

    #[test]
    fn octave_displaced_answer_still_matches() {
        // Right shape, wrong octave -- judged by ear, so it counts.
        assert!(matches_target(&[72, 74, 76], &[60, 62, 64]));
        assert!(matches_target(&[48, 50, 52], &[60, 62, 64]));
    }

    #[test]
    fn transposed_but_not_by_an_octave_does_not_match() {
        // A perfect fifth up is a different phrase, not the same one relocated.
        assert!(!matches_target(&[67, 69, 71], &[60, 62, 64]));
    }

    #[test]
    fn wrong_notes_and_too_few_notes_do_not_match() {
        assert!(!matches_target(&[60, 64, 62], &[60, 62, 64]));
        assert!(!matches_target(&[60, 62], &[60, 62, 64]));
        assert!(!matches_target(&[], &[60, 62, 64]));
    }

    #[test]
    fn noodling_before_the_answer_is_ignored() {
        // Hunt for the key, fumble, false-start -- then play it. Only the finish counts.
        assert!(matches_target(&[64, 69, 67, 62, 60, 62, 64], &[60, 62, 64]));
        // ...and that still holds an octave up.
        assert!(matches_target(&[60, 67, 62, 72, 74, 76], &[60, 62, 64]));
    }

    #[test]
    fn a_wrong_finish_is_wrong_however_good_the_noodling_was() {
        // The target appears mid-stream but the player ended on something else.
        assert!(!matches_target(&[60, 62, 64, 69, 67, 69], &[60, 62, 64]));
    }

    #[test]
    fn phrases_stay_inside_the_safe_set_and_have_the_right_length() {
        let mut rng = Rng::new(12345);
        for level in START_LEVEL..=MAX_LEVEL {
            for _ in 0..50 {
                let p = make_phrase(&mut rng, level);
                assert_eq!(p.len(), level);
                assert!(p.iter().all(|n| SAFE_SET.contains(n)));
            }
        }
    }

    #[test]
    fn melody_takes_one_note_per_event_and_ignores_rests() {
        let events = vec![
            MusicalEvent::Notes { notes: vec![60], duration_ms: 100 },
            MusicalEvent::Rest { duration_ms: 300 },
            MusicalEvent::Notes { notes: vec![64], duration_ms: 100 },
        ];
        assert_eq!(melody_of(&events), vec![60, 64]);
    }
}
