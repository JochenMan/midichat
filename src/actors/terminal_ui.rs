use anyhow::Result;
use crossterm::event::{Event, EventStream, KeyCode};
use futures::StreamExt;
use ratatui::{
    backend::CrosstermBackend,
    Terminal, Frame,
    layout::Rect,
    style::{Color, Style},
    text::{Line, Span},
    widgets::{Paragraph, Wrap},
};
use std::io;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

use crate::chord::recognize_notes;
use crate::events::SystemEvent;
use crate::types::MusicalEvent;

/// Terminal guard that ensures terminal state is restored on drop (even on panic).
struct TerminalGuard;

impl TerminalGuard {
    fn setup() -> Result<(Self, Terminal<CrosstermBackend<io::Stdout>>)> {
        crossterm::terminal::enable_raw_mode()?;
        crossterm::execute!(
            io::stdout(),
            crossterm::terminal::EnterAlternateScreen
        )?;
        let backend = CrosstermBackend::new(io::stdout());
        let terminal = Terminal::new(backend)?;
        Ok((Self, terminal))
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(
            io::stdout(),
            crossterm::terminal::LeaveAlternateScreen
        );
    }
}

/// Terminal state tracking displayed content.
struct TerminalState {
    lines: Vec<Line<'static>>,
    scroll_offset: u16,
    in_claude_response: bool,
}

impl TerminalState {
    fn new() -> Self {
        Self {
            lines: Vec::new(),
            scroll_offset: 0,
            in_claude_response: false,
        }
    }

    /// Append a styled line to the display buffer.
    fn append_line(&mut self, text: String, style: Style) {
        let line = Line::from(vec![Span::styled(text, style)]);
        self.lines.push(line);
    }

    /// Handle incoming SystemEvent and update display state.
    fn handle_event(&mut self, event: SystemEvent) {
        match event {
            SystemEvent::Info { message } => {
                self.append_line(message, Style::default().fg(Color::White));
            }
            SystemEvent::UserFinishedPlaying { events } => {
                let summary = format_musical_events(&events);
                self.append_line(
                    format!("User played: {}", summary),
                    Style::default().fg(Color::Cyan),
                );
                // Reset Claude response flag (we're now showing user input)
                self.in_claude_response = false;
            }
            SystemEvent::UserPlaying => {
                self.append_line(
                    "User is playing...".to_string(),
                    Style::default().fg(Color::Gray),
                );
                self.in_claude_response = false;
            }
            SystemEvent::ClaudeStreamDelta { delta } => {
                // If starting a new Claude response, add prefix
                if !self.in_claude_response {
                    self.append_line(
                        format!("Claude: {}", delta),
                        Style::default().fg(Color::Green),
                    );
                    self.in_claude_response = true;
                } else {
                    // Append to last line
                    if !self.lines.is_empty() {
                        let last_idx = self.lines.len() - 1;
                        let existing = &self.lines[last_idx];
                        let mut text = String::new();
                        for span in &existing.spans {
                            text.push_str(&span.content);
                        }
                        text.push_str(&delta);
                        self.lines[last_idx] = Line::from(vec![
                            Span::styled(text, Style::default().fg(Color::Green))
                        ]);
                    } else {
                        // Shouldn't happen, but handle gracefully
                        self.append_line(delta, Style::default().fg(Color::Green));
                    }
                }
            }
            SystemEvent::ClaudePlayedChord { name, notes } => {
                // PLAY-04 indicator: name is already computed by the emitter via
                // recognize_notes, so render it directly (do NOT re-call recognize_notes).
                self.append_line(
                    format!("♪ Claude played: {} {:?}", name, notes),
                    Style::default().fg(Color::Magenta),
                );
                // Reset so a subsequent Claude text stream starts a fresh "Claude: " line
                // rather than appending onto this indicator.
                self.in_claude_response = false;
            }
            SystemEvent::ClaudeResponseComplete => {
                // Finalize streaming - add blank line separator for visual breathing room
                self.append_line("".to_string(), Style::default());
                self.in_claude_response = false;
            }
            SystemEvent::ClaudeError { error } => {
                self.append_line(
                    format!("Claude error: {}", error),
                    Style::default().fg(Color::Red),
                );
            }
            SystemEvent::Error { source, message } => {
                self.append_line(
                    format!("[{}] {}", source, message),
                    Style::default().fg(Color::Red),
                );
            }
            SystemEvent::Shutdown => {
                self.append_line(
                    "Shutting down...".to_string(),
                    Style::default().fg(Color::Yellow),
                );
            }
        }
    }

    /// Render terminal state to frame.
    fn render(&mut self, frame: &mut Frame, area: Rect) {
        let viewport_height = area.height as usize;
        let area_width = area.width as usize;

        // Count wrapped lines (each logical line may wrap to multiple visual lines)
        let total_visual_lines: usize = self.lines.iter().map(|line| {
            let line_width: usize = line.spans.iter().map(|s| s.content.len()).sum();
            if area_width == 0 {
                1
            } else {
                (line_width / area_width) + 1
            }
        }).sum();

        // Auto-scroll to bottom using visual line count
        if total_visual_lines > viewport_height {
            self.scroll_offset = (total_visual_lines - viewport_height) as u16;
        } else {
            self.scroll_offset = 0;
        }

        let paragraph = Paragraph::new(self.lines.clone())
            .wrap(Wrap { trim: false })
            .scroll((self.scroll_offset, 0));

        frame.render_widget(paragraph, area);
    }
}

/// Format MusicalEvent vec into human-readable summary.
/// Filters out short rests (< 500ms) that are artifacts of the 100ms polling interval.
fn format_musical_events(events: &[MusicalEvent]) -> String {
    if events.is_empty() {
        return "nothing".to_string();
    }

    let mut parts: Vec<String> = Vec::new();
    for event in events {
        match event {
            MusicalEvent::Notes { notes, duration_ms } => {
                let name = recognize_notes(notes);
                parts.push(format!("{} ({}ms)", name, duration_ms));
            }
            MusicalEvent::Rest { duration_ms } => {
                // Only show rests >= 500ms — shorter ones are polling artifacts
                if *duration_ms >= 500 {
                    parts.push(format!("rest ({}ms)", duration_ms));
                }
            }
        }
    }
    if parts.is_empty() {
        "some notes".to_string()
    } else {
        parts.join(", ")
    }
}

/// Terminal UI actor main loop.
pub async fn run(
    mut events: mpsc::Receiver<SystemEvent>,
    shutdown: CancellationToken,
) -> Result<()> {
    let (_guard, mut terminal) = TerminalGuard::setup()?;
    let mut state = TerminalState::new();
    let mut crossterm_events = EventStream::new();
    let mut tick_interval = tokio::time::interval(Duration::from_millis(100));

    loop {
        tokio::select! {
            // System events from other actors
            maybe_event = events.recv() => {
                match maybe_event {
                    Some(event) => state.handle_event(event),
                    None => break, // All senders dropped, exit
                }
            }

            // Terminal keyboard/resize events
            maybe_term = crossterm_events.next() => {
                if let Some(Ok(Event::Key(key))) = maybe_term {
                    match key.code {
                        KeyCode::Char('q') => {
                            shutdown.cancel();
                            break;
                        }
                        _ => {}
                    }
                }
            }

            // Render tick (100ms = ~10fps, sufficient for text)
            _ = tick_interval.tick() => {
                terminal.draw(|frame| {
                    state.render(frame, frame.area());
                })?;
            }

            // Shutdown signal from orchestrator
            _ = shutdown.cancelled() => {
                break;
            }
        }
    }

    Ok(())
    // TerminalGuard drops here, restoring terminal
}
