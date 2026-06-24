//! Voice Monitor actor — captures the microphone, detects sung pitch, and turns
//! singing into the SAME `UserFinishedPlaying` note stream the MIDI keyboard produces.
//! This lets the player *sing* into the Trade Fours loop (hear → sing → play): the AI
//! reacts to a sung phrase exactly like a played one. (Flow Mode — voice slice.)
//!
//! Design note: cpal's `Stream` is `!Send`, so ALL audio work (capture, pitch
//! detection, note segmentation, event emission) runs on a dedicated OS thread. The
//! async `run` just keeps that thread alive and stops it on shutdown. Sung phrases are
//! emitted via `mpsc::Sender::blocking_send` (safe from a non-runtime thread).
//!
//! These constants are first-cut defaults and WILL need calibration against a real mic
//! (debug readout shows what's detected). See `.planning/specs/flow-mode-slice-1-SPEC.md`.

use anyhow::{anyhow, Result};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::SampleFormat;
use pitch_detection::detector::mcleod::McLeodDetector;
use pitch_detection::detector::PitchDetector;

use crate::chord::recognize_notes;
use crate::events::SystemEvent;
use crate::midi::PlaybackGate;
use crate::types::MusicalEvent;

/// Samples per pitch-analysis window.
const WINDOW: usize = 2048;
/// How often the audio thread analyzes the latest window.
const POLL_MS: u64 = 60;
/// Minimum signal power before attempting detection (rejects near-silence).
const POWER_THRESHOLD: f32 = 0.15;
/// Minimum McLeod clarity (0..1) to trust a pitch estimate.
const CLARITY_THRESHOLD: f32 = 0.6;
/// Vocal pitch range to accept (Hz) — rejects rumble and harmonics out of range.
const MIN_HZ: f32 = 70.0;
const MAX_HZ: f32 = 1200.0;
/// Silence after the last sung note before the phrase is considered "done"
/// (matches the keyboard's fast Trade Fours turns).
const VOICE_PAUSE_MS: u64 = 600;
/// Cap the shared sample buffer so it can't grow without bound.
const MAX_BUFFER: usize = WINDOW * 8;

/// Spawn the voice capture thread and keep it alive until shutdown.
pub async fn run(
    event_tx: mpsc::Sender<SystemEvent>,
    shutdown: CancellationToken,
    gate: PlaybackGate,
    input_device: Option<String>,
    debug: bool,
) -> Result<()> {
    let stop = Arc::new(AtomicBool::new(false));
    let thread_stop = Arc::clone(&stop);
    let thread_tx = event_tx.clone();

    let handle = std::thread::Builder::new()
        .name("voice-monitor".to_string())
        .spawn(move || voice_thread(thread_tx, gate, input_device, debug, thread_stop))?;

    // Wait for shutdown, then stop the audio thread and let it drop the cpal stream.
    shutdown.cancelled().await;
    stop.store(true, Ordering::Relaxed);
    let _ = tokio::task::spawn_blocking(move || handle.join()).await;
    Ok(())
}

/// Everything audio-related runs here, on its own OS thread.
fn voice_thread(
    event_tx: mpsc::Sender<SystemEvent>,
    gate: PlaybackGate,
    input_device: Option<String>,
    debug: bool,
    stop: Arc<AtomicBool>,
) {
    let buffer: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));

    let (stream, sample_rate) = match setup_stream(&buffer, input_device.as_deref()) {
        Ok(x) => x,
        Err(e) => {
            let _ = event_tx.blocking_send(SystemEvent::Error {
                source: "voice".to_string(),
                message: format!("voice input unavailable: {} (running without voice)", e),
            });
            return;
        }
    };
    if let Err(e) = stream.play() {
        let _ = event_tx.blocking_send(SystemEvent::Error {
            source: "voice".to_string(),
            message: format!("could not start voice input: {}", e),
        });
        return;
    }
    let _ = event_tx.blocking_send(SystemEvent::Info {
        message: format!("Voice input listening (mic @ {} Hz) — sing!", sample_rate),
    });

    let mut detector = McLeodDetector::<f32>::new(WINDOW, WINDOW / 2);

    // Segmentation state (monophonic singing → a sequence of note events).
    let mut current_note: Option<u8> = None;
    let mut note_start: Option<Instant> = None;
    let mut events: Vec<MusicalEvent> = Vec::new();
    let mut last_voice_time: Option<Instant> = None;

    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(POLL_MS));

        // While Claude is playing through the keyboard, the mic hears it — drop audio
        // so playback never feeds back as "sung" input (mirrors the MIDI gate, PLAY-02).
        if gate.load(Ordering::Relaxed) {
            if let Ok(mut g) = buffer.lock() {
                g.clear();
            }
            continue;
        }

        // Take the most recent WINDOW samples, then clear the buffer.
        let signal: Vec<f32> = {
            let mut g = match buffer.lock() {
                Ok(g) => g,
                Err(_) => continue,
            };
            if g.len() < WINDOW {
                continue;
            }
            let start = g.len() - WINDOW;
            let s = g[start..].to_vec();
            g.clear();
            s
        };

        let detected: Option<u8> = detector
            .get_pitch(&signal, sample_rate, POWER_THRESHOLD, CLARITY_THRESHOLD)
            .filter(|p| p.frequency >= MIN_HZ && p.frequency <= MAX_HZ)
            .map(|p| freq_to_midi(p.frequency));

        let now = Instant::now();

        match detected {
            Some(note) => {
                last_voice_time = Some(now);
                if current_note != Some(note) {
                    // Close the previous note (if any), then open the new one.
                    close_note(&mut current_note, &mut note_start, &mut events, now);
                    current_note = Some(note);
                    note_start = Some(now);
                    if debug {
                        let _ = event_tx.blocking_send(SystemEvent::Info {
                            message: format!("♪ hearing {}", recognize_notes(&[note])),
                        });
                    }
                }
            }
            None => {
                // Silence: close any open note.
                close_note(&mut current_note, &mut note_start, &mut events, now);
                // If we have a phrase and the player has been quiet long enough, emit it.
                if !events.is_empty() {
                    let quiet_for = last_voice_time
                        .map(|t| now.duration_since(t))
                        .unwrap_or_default();
                    if quiet_for >= Duration::from_millis(VOICE_PAUSE_MS) {
                        let phrase = std::mem::take(&mut events);
                        if event_tx
                            .blocking_send(SystemEvent::UserFinishedPlaying { events: phrase })
                            .is_err()
                        {
                            break; // channel closed
                        }
                        last_voice_time = None;
                    }
                }
            }
        }
    }
    // `stream` drops here, closing the input device.
    drop(stream);
}

/// Close the currently-sustained note into a `MusicalEvent::Notes` with its duration.
fn close_note(
    current_note: &mut Option<u8>,
    note_start: &mut Option<Instant>,
    events: &mut Vec<MusicalEvent>,
    now: Instant,
) {
    if let (Some(note), Some(start)) = (current_note.take(), note_start.take()) {
        let duration_ms = now.duration_since(start).as_millis() as u64;
        events.push(MusicalEvent::Notes {
            notes: vec![note],
            duration_ms,
        });
    }
}

/// Convert a frequency (Hz) to the nearest MIDI note number, clamped to 0..=127.
fn freq_to_midi(freq: f32) -> u8 {
    let n = (69.0 + 12.0 * (freq / 440.0).log2()).round();
    n.clamp(0.0, 127.0) as u8
}

/// Build the cpal input stream that pushes mono f32 samples into `buffer`.
/// Returns the live stream (kept alive by the caller) and the sample rate.
fn setup_stream(
    buffer: &Arc<Mutex<Vec<f32>>>,
    device_name: Option<&str>,
) -> Result<(cpal::Stream, usize)> {
    let host = cpal::default_host();

    let device = match device_name {
        Some(name) => host
            .input_devices()?
            .find(|d| d.name().map(|n| n.contains(name)).unwrap_or(false))
            .ok_or_else(|| anyhow!("input device matching '{}' not found", name))?,
        None => host
            .default_input_device()
            .ok_or_else(|| anyhow!("no default input device"))?,
    };

    let supported = device.default_input_config()?;
    let sample_rate = supported.sample_rate().0 as usize;
    let channels = supported.channels() as usize;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let err_fn = |e| eprintln!("voice input stream error: {}", e);

    let stream = match sample_format {
        SampleFormat::F32 => {
            let buf = Arc::clone(buffer);
            device.build_input_stream(
                &config,
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    push_mono(&buf, data, channels, |s| s);
                },
                err_fn,
                None,
            )?
        }
        SampleFormat::I16 => {
            let buf = Arc::clone(buffer);
            device.build_input_stream(
                &config,
                move |data: &[i16], _: &cpal::InputCallbackInfo| {
                    push_mono(&buf, data, channels, |s| s as f32 / 32768.0);
                },
                err_fn,
                None,
            )?
        }
        SampleFormat::U16 => {
            let buf = Arc::clone(buffer);
            device.build_input_stream(
                &config,
                move |data: &[u16], _: &cpal::InputCallbackInfo| {
                    push_mono(&buf, data, channels, |s| (s as f32 - 32768.0) / 32768.0);
                },
                err_fn,
                None,
            )?
        }
        other => return Err(anyhow!("unsupported input sample format: {:?}", other)),
    };

    Ok((stream, sample_rate))
}

/// Downmix an interleaved frame buffer to mono (channel 0) and append to `buffer`,
/// converting each sample to f32 via `conv`. Trims the buffer to `MAX_BUFFER`.
fn push_mono<T: Copy>(
    buffer: &Arc<Mutex<Vec<f32>>>,
    data: &[T],
    channels: usize,
    conv: impl Fn(T) -> f32,
) {
    if channels == 0 {
        return;
    }
    if let Ok(mut g) = buffer.lock() {
        for frame in data.chunks(channels) {
            g.push(conv(frame[0]));
        }
        if g.len() > MAX_BUFFER {
            let drop = g.len() - MAX_BUFFER;
            g.drain(0..drop);
        }
    }
}
