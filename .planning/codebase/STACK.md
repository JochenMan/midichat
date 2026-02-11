# Technology Stack

**Analysis Date:** 2026-02-11

## Languages

**Primary:**
- Rust (Edition 2024) - Entire application, CLI tool for MIDI bridging

## Runtime

**Environment:**
- Tokio async runtime (version 1.46) with full features enabled

**Build Tool:**
- Cargo (Rust package manager)
- Lockfile: `Cargo.lock` present

## Frameworks

**Core:**
- rmcp (version 0.3) - Model Context Protocol server implementation with server, macros, and transport-io features. Handles tool server for LLM integration.

**Async Runtime:**
- tokio (version 1.46) - Async runtime with full feature set for concurrent operations

**Testing:**
- Not detected

**Build/Dev:**
- Standard Rust build system via Cargo

## Key Dependencies

**Critical:**
- rmcp (0.3) - Provides MCP ServerHandler and tool server infrastructure for LLM interaction
- tokio (1.46) - Enables async task handling for concurrent MIDI operations and stdio communication
- midir (0.10.3) - MIDI device abstraction layer for input/output port management and MIDI message handling
- serde (1.0) + serde_json (1.0) - Serialization framework for JSON tool parameters and MIDI event structures
- schemars (1.2.0) - JSON Schema generation for tool parameter validation

**Infrastructure:**
- anyhow (1.0) - Error handling and context wrapper
- toml (0.9.11) - Configuration file parsing for MIDI port settings
- thread (0.0.1) - Thread utilities (used alongside tokio for blocking operations)
- fs (0.0.5) - Filesystem utilities for config file reading

## Configuration

**Environment:**
- Configuration via `config.toml` file in same directory as binary
- Configuration structure:
  ```toml
  [midi]
  output_port = "Your MIDI Output Port Name"
  input_port = "Your MIDI Input Port Name"
  ```
- Configuration is mandatory: application panics if ports not found in config

**Build:**
- Cargo manifest: `Cargo.toml`
- Build profile: `--release` recommended for performance
- Entry point: `src/main.rs`

## Platform Requirements

**Development:**
- Rust toolchain (Edition 2024)
- Local MIDI device ports available during testing
- MIDI hardware or virtual MIDI ports configured

**Production:**
- Standalone CLI binary that runs independently
- Integration via Gemini CLI: binary path configured in `~/.gemini/settings.json`
- Requires connected MIDI input and output devices matching `config.toml` port names

**External Integration:**
- Exposes stdio-based MCP (Model Context Protocol) server
- LLMs connect via MCP protocol on stdin/stdout
- No direct cloud dependencies or external API calls

---

*Stack analysis: 2026-02-11*
