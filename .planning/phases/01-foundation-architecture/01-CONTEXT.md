# Phase 1: Foundation & Architecture - Context

**Gathered:** 2026-02-11
**Status:** Ready for planning

<domain>
## Phase Boundary

Establish actor-based architecture with message passing infrastructure. Define message types, set up Tokio runtime with concurrent actor tasks, create basic terminal UI, and integrate new dependencies. This is the skeleton that MIDI monitoring (Phase 2) and Claude integration (Phase 3) plug into.

</domain>

<decisions>
## Implementation Decisions

### Existing code handling
- Not attached to MCP — replace with direct Claude API integration
- MCP is request/response; always-listening needs the app to drive conversation, not the LLM
- Preserve the existing MIDI I/O layer (midir-based input/output works well)
- Preserve the existing MusicalEvent types and chord collapsing logic
- Remove MCP server infrastructure (rmcp dependency, ServerHandler, tool definitions)

### Terminal layout
- Minimal scrolling text — like a chat log in the terminal
- No split panes, status bars, or complex TUI regions for v1
- Simple: user's playing appears as text, AI responses scroll below

### Configuration
- Claude API key goes in config.toml alongside existing MIDI port settings
- Keep existing `[midi]` section, add `[claude]` section with api_key
- Single config file for all settings

### App invocation
- Just run it — `cargo run` or `./midichat` starts listening immediately
- No subcommands, no modes, no interactive prompts at startup
- Connects to MIDI, starts listening, ready to go

### Claude's Discretion
- Actor architecture pattern (channel types, buffer sizes, error propagation)
- SystemEvent enum design (variants, payloads)
- Dependency versions and specific crate choices
- Terminal rendering approach (raw crossterm vs ratatui)
- How to handle graceful shutdown

</decisions>

<specifics>
## Specific Ideas

- Should feel like launching a chat app — run it and you're in
- Existing MIDI layer is proven; build the new architecture around it, don't rewrite it

</specifics>

<deferred>
## Deferred Ideas

None — discussion stayed within phase scope

</deferred>

---

*Phase: 01-foundation-architecture*
*Context gathered: 2026-02-11*
