//! DEV HARNESS: a robot player that sits at the keyboard so a human doesn't have to.
//!
//! It subscribes to what midichat PLAYS (the `midichat-out` client) and answers by
//! sending notes back into what midichat LISTENS to (the `midichat-in` client). That
//! closes the drill loop with no hardware and no person, so the loop can be exercised
//! and tuned over many rounds.
//!
//! Usage: cargo run --bin robot -- [correct|wrong|mixed]   (default: correct)

use midir::{Ignore, MidiInput, MidiOutput};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Quiet time after the app's last note that means "the phrase is over, your turn".
/// MUST exceed the drill's slowest note spacing (REPLAY_NOTE_MS), or the robot chops
/// the phrase after note one and answers wrong forever.
const PHRASE_END_MS: u128 = 1000;
/// How long the robot "thinks" before answering, like a person would.
const THINK_MS: u64 = 700;
const NOTE_MS: u64 = 300;

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Correct,
    Wrong,
    Mixed,
    /// Hunts around the keyboard first, THEN plays the right answer. Proves the drill
    /// judges only the last N notes, so fumbling costs nothing.
    Noodle,
}

fn main() {
    let mode = match std::env::args().nth(1).as_deref() {
        Some("wrong") => Mode::Wrong,
        Some("mixed") => Mode::Mixed,
        Some("noodle") => Mode::Noodle,
        _ => Mode::Correct,
    };

    // --- Listen to what the app plays.
    let mut m_in = MidiInput::new("robot-ears").unwrap();
    m_in.ignore(Ignore::All);
    let in_ports = m_in.ports();
    let heard_port = in_ports
        .iter()
        .find(|p| m_in.port_name(p).unwrap().contains("midichat-out"))
        .expect("midichat-out not found — is the app running?")
        .clone();

    // --- Speak into what the app listens to.
    let m_out = MidiOutput::new("robot-hands").unwrap();
    let out_ports = m_out.ports();
    let speak_port = out_ports
        .iter()
        .find(|p| m_out.port_name(p).unwrap().contains("midichat-in"))
        .expect("midichat-in not found — is the app running?")
        .clone();

    println!("robot: hearing '{}'", m_in.port_name(&heard_port).unwrap());
    println!("robot: playing into '{}'", m_out.port_name(&speak_port).unwrap());
    println!("robot: mode = {}\n", match mode {
        Mode::Correct => "correct (always answers right)",
        Mode::Wrong => "wrong (always answers wrong)",
        Mode::Mixed => "mixed (alternates)",
        Mode::Noodle => "noodle (fumbles first, then answers right)",
    });

    let mut conn_out = m_out.connect(&speak_port, "robot-hands").unwrap();

    // Notes the app has played, plus when the last one landed.
    let heard: Arc<Mutex<(Vec<u8>, Option<Instant>)>> = Arc::new(Mutex::new((Vec::new(), None)));
    let cb_heard = Arc::clone(&heard);
    let speaking = Arc::new(AtomicBool::new(false));
    let cb_speaking = Arc::clone(&speaking);

    let _conn_in = m_in
        .connect(
            &heard_port,
            "robot-ears",
            move |_t, msg, _| {
                // Don't listen to our own answer echoing around.
                if cb_speaking.load(Ordering::Relaxed) || msg.len() < 3 {
                    return;
                }
                if msg[0] & 0xF0 == 0x90 && msg[2] > 0 {
                    let mut g = cb_heard.lock().unwrap();
                    g.0.push(msg[1]);
                    g.1 = Some(Instant::now());
                }
            },
            (),
        )
        .unwrap();

    let mut round = 0u32;
    loop {
        thread::sleep(Duration::from_millis(50));

        // Has the app finished playing a phrase?
        let phrase: Option<Vec<u8>> = {
            let mut g = heard.lock().unwrap();
            match g.1 {
                Some(last) if last.elapsed().as_millis() >= PHRASE_END_MS && !g.0.is_empty() => {
                    let p = std::mem::take(&mut g.0);
                    g.1 = None;
                    Some(p)
                }
                _ => None,
            }
        };

        let Some(mut phrase) = phrase else { continue };

        // The C-major triad is the app RESOLVING (praise), never a question. Strip it
        // wherever it lands so it is not mistaken for material to play back.
        while phrase.len() >= 3 && phrase[0] == 60 && phrase[1] == 64 && phrase[2] == 67 {
            phrase.drain(0..3);
            println!("robot: <resolved — it liked that>");
        }
        if phrase.is_empty() {
            println!();
            continue;
        }

        round += 1;
        let answer_right = match mode {
            Mode::Correct | Mode::Noodle => true,
            Mode::Wrong => false,
            Mode::Mixed => round % 2 == 1,
        };

        let mut answer: Vec<u8> = if answer_right {
            phrase.clone()
        } else {
            // Plausibly wrong: same length, one note off by a step.
            let mut a = phrase.clone();
            if let Some(f) = a.first_mut() {
                *f = f.saturating_add(1);
            }
            a
        };

        if mode == Mode::Noodle {
            // Hunt around before committing, like a person finding the notes.
            let mut hunted = vec![65, 71, 63];
            hunted.extend(answer);
            answer = hunted;
        }

        println!(
            "robot: heard {:?} -> answering {:?} ({})",
            phrase,
            answer,
            if answer_right { "correct" } else { "wrong" }
        );

        thread::sleep(Duration::from_millis(THINK_MS));

        speaking.store(true, Ordering::Relaxed);
        for &n in &answer {
            conn_out.send(&[0x90, n, 100]).unwrap();
            thread::sleep(Duration::from_millis(NOTE_MS));
            conn_out.send(&[0x80, n, 0]).unwrap();
            thread::sleep(Duration::from_millis(90));
        }
        speaking.store(false, Ordering::Relaxed);

        // Let the app's collector settle so our echo isn't re-read as a new phrase.
        thread::sleep(Duration::from_millis(150));
        heard.lock().unwrap().0.clear();
    }
}
