# MidiChat

## What This Is

A terminal-based AI music teacher that listens to your MIDI keyboard in real-time and responds with text feedback and MIDI demonstrations. You play, it hears automatically, and a fluid conversation flows — no manual steps between playing and getting a response. Powered by Claude.

## Core Value

Seamless, always-listening MIDI conversation with an AI — play something on your keyboard and get instant feedback and demonstrations without any manual triggering.

## Requirements

### Validated

- ✓ MIDI output: Can send notes/chords to a MIDI device — existing
- ✓ MIDI input: Can capture MIDI events from a connected keyboard — existing
- ✓ Event processing: Collapses raw MIDI into musical events (chords grouped, rests detected) — existing
- ✓ MCP tool server: Exposes play_events and fetch_collapsed_events via MCP protocol — existing
- ✓ Configuration: MIDI port selection via config.toml — existing

### Active

- [ ] Always-listening mode: App continuously monitors MIDI input and auto-detects when user finishes playing (pause detection)
- [ ] Claude integration: Direct conversation with Claude API, app drives the interaction loop
- [ ] Terminal chat interface: Fluid text conversation displayed in terminal alongside MIDI activity
- [ ] AI MIDI playback: Claude can demonstrate musical ideas by playing MIDI back through the keyboard
- [ ] Conversational loop: Full cycle of prompt → play → evaluate → demonstrate → repeat without manual intervention
- [ ] Musical context: AI understands what was played in musical terms (notes, chords, progressions, keys)

### Out of Scope

- Voice/audio output — text is the interface for now
- Web UI or graphical interface — terminal-first
- Multi-user / networked sessions — single player, local
- Structured curriculum or lesson plans — the AI handles pedagogy via system prompts
- Recording/playback of full sessions — live interaction only

## Context

The project started as an MCP tool server connecting MIDI hardware to LLMs. The existing Rust codebase handles MIDI I/O, event collection, and chord collapsing. It was tested with Gemini CLI as a passive tool server (LLM pulls events on demand).

The next evolution flips the architecture: instead of being a passive tool server that waits for an LLM to call it, midichat becomes the driver — always listening to MIDI input, pushing events to Claude when it detects the user has stopped playing, and rendering Claude's text responses and MIDI demonstrations in the terminal.

The user plays pentatonic scales, minor 9th chords through the circle of fifths, and wants to learn connections between patterns (ii-V-I progressions with different qualities). The AI teacher should be able to respond to free play with coaching, suggestions, and demonstrations.

## Constraints

- **Tech stack**: Rust — existing codebase, keep building in Rust
- **LLM**: Claude (Anthropic API) — user's choice for the AI backend
- **Interface**: Terminal — no GUI frameworks, CLI-based interaction
- **Hardware**: Requires physical MIDI keyboard + configured MIDI ports
- **Architecture**: Shift from passive MCP server to active conversation driver while preserving existing MIDI I/O layer

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| Claude over Gemini | User preference, switching from Gemini CLI testing | — Pending |
| App-driven architecture | MCP is request/response; always-listening requires the app to drive the loop | — Pending |
| Terminal interface | Fast to build, musician is already in terminal, focus on the MIDI interaction | — Pending |
| Keep existing MIDI layer | midir-based I/O works well, no reason to replace | — Pending |

---
*Last updated: 2026-02-11 after initialization*
