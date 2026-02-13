# Milestones: MidiChat

## v1.0 — Always-Listening Conversation Loop

**Completed:** 2026-02-12
**Phases:** 1-3 (3 phases, 5 plans)
**Requirements:** LOOP-01 through LOOP-07 (7/7 complete)

**What shipped:**
- Actor-based architecture (MIDI Monitor, Conversation Manager, Terminal UI, Orchestrator)
- Always-listening MIDI monitoring with 1500ms pause detection
- Claude streaming API integration with conversation history
- Terminal UI with ratatui (auto-scroll, streaming text display)
- Jazz theory teacher system prompt
- Dual-channel message passing topology
- Graceful shutdown with CancellationToken

**Key decisions:**
- Tokio actor model with bounded mpsc channels
- Reused existing midi.rs MIDI I/O layer unchanged
- claudius crate for Claude API (Model::Custom for Sonnet 4.5)
- Event forwarding pattern: conversation manager as intermediary
- 100ms polling with Arc<Mutex<MidiCollector>> (v1 acceptable, lock-free deferred)
