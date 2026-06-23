use crate::types::MusicalEvent;

/// Events flowing between actors in the system.
/// All inter-actor communication uses this enum via mpsc channels.
#[derive(Debug, Clone)]
pub enum SystemEvent {
    // === From MIDI Monitor Actor (Phase 2) ===
    /// User finished playing -- pause detected, collected events ready for Claude
    UserFinishedPlaying { events: Vec<MusicalEvent> },

    /// MIDI monitor is actively receiving notes (for UI status)
    UserPlaying,

    // === From Claude Client Actor (Phase 3) ===
    /// Streaming text delta from Claude response
    ClaudeStreamDelta { delta: String },

    /// Claude finished responding (full response complete)
    ClaudeResponseComplete,

    /// Error from Claude API
    ClaudeError { error: String },

    /// Claude played a chord on the user's MIDI keyboard (visual indicator, PLAY-04)
    ClaudePlayedChord { name: String, notes: Vec<u8> },

    // === System Events ===
    /// Request graceful shutdown
    Shutdown,

    /// Informational message for display in terminal
    Info { message: String },

    /// Error from any actor
    Error { source: String, message: String },
}
