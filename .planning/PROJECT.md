# MidiChat

## What This Is

A terminal-based AI music teacher that listens to your MIDI keyboard in real-time and responds with text feedback and MIDI demonstrations. You play, it hears automatically, and a fluid conversation flows — no manual steps between playing and getting a response. Powered by Claude.

## Core Value

Seamless, always-listening MIDI conversation with an AI — play something on your keyboard and get instant feedback and demonstrations without any manual triggering.

## Current Milestone: v2.0 AI Playback & Chord Recognition

**Goal:** Claude can demonstrate musical ideas by playing chords on the user's keyboard, and the app displays recognized chord names instead of raw MIDI numbers.

**Target features:**
- AI MIDI playback: Claude plays chords through the keyboard when demonstrating (tool use)
- Claude decides when to play — natural part of conversation flow
- Chord recognition: App identifies and displays chord names (Dm7, G7, Cmaj7)
- Claude receives chord names in context for better musical understanding

## Requirements

### Validated

- ✓ MIDI output: Can send notes/chords to a MIDI device — v0/existing
- ✓ MIDI input: Can capture MIDI events from a connected keyboard — v0/existing
- ✓ Event processing: Collapses raw MIDI into musical events (chords grouped, rests detected) — v0/existing
- ✓ Configuration: MIDI port selection via config.toml — v0/existing
- ✓ Always-listening mode: Continuous MIDI monitoring with pause detection — v1.0
- ✓ Claude integration: Streaming Claude API with conversation history — v1.0
- ✓ Terminal chat interface: ratatui-based conversation display — v1.0
- ✓ Conversational loop: play → pause → Claude → display → repeat — v1.0

### Active

- [ ] AI MIDI playback: Claude can play chords on the keyboard via tool use
- [ ] Chord recognition: App identifies chord names from MIDI note groups
- [ ] Musical context in conversation: Claude receives chord names instead of raw MIDI numbers

### Out of Scope

- Voice/audio output — text is the interface for now
- Web UI or graphical interface — terminal-first
- Multi-user / networked sessions — single player, local
- Structured curriculum or lesson plans — AI handles pedagogy via system prompts
- Recording/playback of full sessions — live interaction only
- Multi-chord sequence playback — chords only for v2, sequences later
- Progression detection (ii-V-I tracking) — deferred to v3, chord recognition first

## Context

v1 shipped a working conversation loop: actor-based architecture with MIDI Monitor, Conversation Manager, Terminal UI, and Main Orchestrator communicating via bounded mpsc channels. Claude responds as a jazz theory teacher.

The user plays pentatonic scales, minor 9th chords through the circle of fifths, and wants to learn connections between patterns. Currently Claude suggests chords with MIDI note numbers in text — v2 adds the ability for Claude to actually play them.

Existing MIDI output infrastructure (midi.rs `play_events`) already sends notes to the keyboard. The key challenge is giving Claude access to this through tool use in the streaming API.

## Constraints

- **Tech stack**: Rust — existing codebase, keep building in Rust
- **LLM**: Claude (Anthropic API) via claudius crate v0.16.0
- **Interface**: Terminal — ratatui-based, no GUI frameworks
- **Hardware**: Requires physical MIDI keyboard + configured MIDI ports
- **Tool use**: Claude tool use for MIDI playback (must work within streaming API)

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| Claude over Gemini | User preference, switching from Gemini CLI testing | ✓ Good |
| App-driven architecture | MCP is request/response; always-listening requires the app to drive the loop | ✓ Good |
| Terminal interface | Fast to build, musician is already in terminal, focus on the MIDI interaction | ✓ Good |
| Keep existing MIDI layer | midir-based I/O works well, no reason to replace | ✓ Good |
| Actor model with Tokio | Standard pattern for concurrent MIDI + API + UI | ✓ Good |
| Dual-channel topology | Conversation manager forwards events to terminal UI | ✓ Good |
| Claude tool use for MIDI playback | Natural pattern — Claude decides when to demonstrate, calls tool | — Pending |
| Chords only (no sequences) | Keep v2 simple, add sequences in v3 | — Pending |

---
*Last updated: 2026-02-12 after v2.0 milestone start*
