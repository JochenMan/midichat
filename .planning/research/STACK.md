# Technology Stack

**Project:** MidiChat
**Domain:** Real-time MIDI-AI music teaching
**Researched:** 2026-02-11
**Confidence:** HIGH

## Recommended Stack

### Core Framework
| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| tokio | 1.46+ | Async runtime | Already in use. Multi-threaded runtime for concurrent MIDI monitoring, AI streaming, and terminal rendering. Industry standard for async Rust with excellent ecosystem support. |
| ratatui | 0.30+ | Terminal UI | Successor to tui-rs (archived 2023). Sub-millisecond rendering, immediate-mode UI, async-compatible. 18.2k stars, 16.9M downloads. Modern TUI standard. |
| crossterm | 0.29+ | Terminal backend | Default backend for ratatui. Cross-platform terminal manipulation (UNIX + Windows 7+). Async event streams for non-blocking keyboard input. |

### Claude API Client
| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| claudius | 0.16+ | Claude API client | Most comprehensive Rust SDK for Anthropic API. Native streaming support, agent framework, async-first design, strongly typed APIs. Active maintenance, complete API coverage. |
| reqwest | 0.13+ | HTTP client (dependency) | High-level HTTP client used by most Rust API SDKs. Built on hyper, offers both sync/async, retry logic, streaming response bodies. Industry standard. |

**Alternative considered:** anthropic_rust (modern, type-safe, async-first). Chose claudius for more complete feature set (agent framework, built-in tools, budget system). Both are viable; anthropic_rust is lighter-weight if agent features not needed.

### Concurrency & Communication
| Technology | Version | Purpose | Why |
|------------|---------|---------|-----|
| tokio::sync::mpsc | (tokio 1.46+) | Inter-task messaging | Native tokio channels for passing MIDI events, AI responses, UI updates between concurrent tasks. Bounded channels prevent memory issues. Standard pattern for tokio apps. |
| tokio::select! | (tokio 1.46+) | Concurrent task coordination | Race multiple async operations (MIDI timeout, user input, AI stream). Core tokio macro for event-driven apps. |
| tokio-util | 0.7+ | Utility functions | DelayQueue for pause detection, codec utilities if needed. Official tokio companion crate. |

### Supporting Libraries
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| serde | 1.0+ | Serialization | Already in use. For config files, JSON API payloads, event serialization. |
| serde_json | 1.0+ | JSON handling | Already in use. Adequate performance for API payloads. (simd-json if performance critical later) |
| anyhow | 1.0+ | Error handling | Already in use. Convenient error propagation for application-level errors. |
| dotenvy | 0.15+ | Environment variables | Load API keys from .env files. Well-maintained fork of dotenv (unmaintained since 2020). RUSTSEC-2021-0141 recommends this. |
| tracing | 0.1+ | Instrumentation/logging | Modern structured logging with span support. Standard for async apps, better than log crate for tracing async flows. |
| tracing-subscriber | 0.3+ | Log output | Companion to tracing. Formats and outputs logs. OpenTelemetry integration if needed later. |

### Development Tools
| Tool | Purpose | Notes |
|------|---------|-------|
| cargo-watch | Development iteration | Auto-rebuild on file changes during development |
| rust-analyzer | IDE support | LSP for VS Code, Neovim, etc. |

## Installation

```toml
[dependencies]
# Core async runtime (already present)
tokio = { version = "1.46", features = ["full"] }

# Terminal UI
ratatui = "0.30"
crossterm = { version = "0.29", features = ["event-stream"] }

# Claude API
claudius = "0.16"
reqwest = { version = "0.13", features = ["json", "stream"] }

# Concurrency utilities
tokio-util = "0.7"

# Config and environment
dotenvy = "0.15"

# Logging
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }

# Already in use
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
anyhow = "1.0"
midir = "0.10.3"
```

## Alternatives Considered

| Category | Recommended | Alternative | When to Use Alternative |
|----------|-------------|-------------|-------------------------|
| Claude API | claudius | anthropic_rust | If you don't need agent framework or built-in tools. anthropic_rust is lighter, equally modern and type-safe. |
| TUI Library | ratatui | cursive | If you need widgets-based event-driven UI (similar to GUI frameworks). Ratatui is better for immediate-mode rendering. |
| Terminal Backend | crossterm | termion | If Linux/Unix only. termion is lighter but doesn't support Windows. Crossterm is cross-platform. |
| HTTP Client | reqwest | hyper | If you need low-level control or building a library. Reqwest is higher-level, more convenient for applications. |
| Async Runtime | tokio | async-std | If you want a more "std-like" API. Tokio has better ecosystem, more libraries, better maintained. |
| JSON | serde_json | simd-json | If JSON parsing is a bottleneck (450 MB/s vs 330 MB/s on large payloads). Adds complexity with unsafe code. Start with serde_json. |
| Logging | tracing | log | If you want minimal dependencies. Tracing is better for async apps, structured logs, span tracking. Standard for tokio apps. |
| Env vars | dotenvy | dotenv | Never use dotenv (unmaintained since 2020, security advisory). Always use dotenvy. |

## What NOT to Use

| Avoid | Why | Use Instead |
|-------|-----|-------------|
| tui-rs | Archived August 2023, read-only repository | ratatui (official maintained fork) |
| dotenv | Unmaintained since June 2020, RUSTSEC-2021-0141 security advisory | dotenvy |
| termion (if Windows needed) | Unix-only, doesn't support Windows | crossterm |
| log crate alone | Limited context in async apps, no span tracking | tracing + tracing-subscriber |
| Blocking I/O libraries | Will block tokio runtime, degrade performance | Async alternatives with tokio compatibility |

## Stack Patterns by Architecture

**For concurrent MIDI + AI + UI rendering:**

```rust
// Pattern: Multiple concurrent tasks communicating via channels
use tokio::sync::mpsc;
use tokio::select;

// Create channels
let (midi_tx, midi_rx) = mpsc::channel(100);  // MIDI events
let (ai_tx, ai_rx) = mpsc::channel(100);      // AI responses
let (ui_tx, ui_rx) = mpsc::channel(100);      // UI updates

// Task 1: MIDI listener (always running)
tokio::spawn(async move {
    loop {
        // Listen for MIDI, detect pauses
        midi_tx.send(event).await;
    }
});

// Task 2: AI conversation (streaming responses)
tokio::spawn(async move {
    let stream = claudius_client.stream_message().await;
    // Stream AI response chunks
    ai_tx.send(chunk).await;
});

// Task 3: Terminal UI (render loop)
tokio::spawn(async move {
    loop {
        select! {
            Some(midi) = midi_rx.recv() => { /* update UI */ },
            Some(ai) = ai_rx.recv() => { /* update UI */ },
            _ = tick_interval.tick() => { /* re-render */ },
        }
    }
});
```

**For MIDI pause detection:**

```rust
use tokio::time::{timeout, Duration};

// Pattern: Timeout-based pause detection
match timeout(Duration::from_millis(500), midi_rx.recv()).await {
    Ok(Some(event)) => { /* got MIDI event */ },
    Err(_) => { /* timeout = pause detected, trigger AI */ },
}
```

**For ratatui async event handling:**

```rust
use crossterm::event::{EventStream, Event, KeyCode};
use tokio_stream::StreamExt;

// Pattern: Async crossterm events with ratatui
let mut reader = EventStream::new();

loop {
    select! {
        Some(Ok(Event::Key(key))) = reader.next() => {
            if key.code == KeyCode::Char('q') { break; }
        },
        _ = tick_interval.tick() => {
            terminal.draw(|f| ui(f, &state))?;
        },
    }
}
```

## Runtime Configuration

**Tokio runtime:** Use multi-threaded runtime (default with `features = ["full"]`). Current-thread runtime may perform better in some benchmarks but multi-threaded handles concurrent I/O (MIDI, network, terminal) more naturally. Ensure main task spawns work to worker threads via `tokio::spawn` to avoid global queue overhead.

**Crossterm event-stream:** Requires `features = ["event-stream"]` in Cargo.toml. Also requires `futures` crate for stream traits.

**Ratatui backend:** Use `CrosstermBackend` (default). No special setup needed, works with async tokio out of the box.

## Version Compatibility

| Package A | Compatible With | Notes |
|-----------|-----------------|-------|
| ratatui 0.30+ | crossterm 0.27+ | Ratatui 0.30 reorganized into modular workspace, no_std compatible |
| tokio 1.46+ | tokio-util 0.7+ | Same major version, official companion crate |
| tracing 0.1+ | tracing-subscriber 0.3+ | Standard pairing for structured logging |
| claudius 0.16+ | reqwest 0.13+ | Uses reqwest internally for HTTP |

## Sources

**HIGH confidence (official docs, crates.io, GitHub):**
- [Ratatui documentation](https://ratatui.rs/) - v0.30.0, TUI library features
- [Ratatui GitHub](https://github.com/ratatui/ratatui) - Active development, 18.2k stars
- [tui-rs archived notice](https://github.com/fdehau/tui-rs) - Project archived August 2023, points to ratatui
- [Ratatui async tutorial](https://ratatui.rs/tutorials/counter-async-app/) - Async patterns with tokio
- [Ratatui async template](https://github.com/ratatui-org/ratatui-async-template) - Component-based template using crossterm + tokio
- [Crossterm documentation](https://docs.rs/crossterm/) - Terminal manipulation library
- [Tokio select! macro](https://tokio.rs/tokio/tutorial/select) - Concurrent async patterns
- [Tokio channels](https://tokio.rs/tokio/tutorial/channels) - mpsc patterns
- [Tokio runtime docs](https://docs.rs/tokio/latest/tokio/runtime/index.html) - Multi-thread vs current-thread
- [dotenvy GitHub](https://github.com/allan2/dotenvy) - Well-maintained dotenv fork, v0.15.7
- [dotenv crates.io](https://crates.io/crates/dotenv) - Unmaintained since June 2020
- [Comparing logging and tracing in Rust](https://blog.logrocket.com/comparing-logging-tracing-rust/) - LogRocket 2025 analysis
- [tracing documentation](https://docs.rs/tracing) - Structured logging for async apps
- [How to choose the right Rust HTTP client](https://blog.logrocket.com/best-rust-http-client/) - LogRocket analysis
- [Selecting the Best Rust HTTP Client](https://www.somethingsblog.com/2024/10/20/selecting-the-best-rust-http-client-for-your-needs/) - 2024 comparison

**MEDIUM confidence (lib.rs, GitHub repos, verified web search):**
- [Claudius lib.rs](https://lib.rs/crates/claudius) - SDK features, streaming support
- [Claudius crates.io](https://crates.io/crates/claudius) - v0.16.0 latest
- [anthropic_rust crates.io](https://crates.io/crates/anthropic_rust) - Alternative SDK
- [reqwest releases](https://github.com/seanmonstar/reqwest/releases) - v0.13.2 latest (2026-02-06)
- [tokio-util docs](https://docs.rs/tokio-util/latest/tokio_util/) - DelayQueue and utilities
- [crossterm changelog](https://github.com/crossterm-rs/crossterm/blob/master/CHANGELOG.md) - Version history
- [Rust JSON parsing benchmarks](https://github.com/AnnikaCodes/rust-json-parsing-benchmarks) - Performance comparisons
- [Tokio performance discussions](https://github.com/tokio-rs/tokio/discussions/7091) - Multi-thread vs current-thread

---
*Stack research for: MidiChat real-time MIDI-AI conversation*
*Researched: 2026-02-11*
*Confidence: HIGH - All recommendations verified with official docs, active GitHub repos, and current crates.io versions*
