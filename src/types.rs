use serde::{Serialize, Deserialize};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MusicalEvent {
    Notes { notes: Vec<u8>, duration_ms: u64 },
    Rest { duration_ms: u64 },
}

#[derive(Debug)]
pub struct ActiveNotes {
    pub notes: HashMap<u8, Instant>,
}
