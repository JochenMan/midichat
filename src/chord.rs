use music_note::midi::MidiNote;

/// Convert a MIDI note number to a human-readable note name (e.g., 60 -> "C4").
fn note_name(midi: u8) -> String {
    let note = MidiNote::from_byte(midi);
    format!("{}{}", note.pitch(), note.octave())
}

/// Get the pitch class name (0-11) using sharps (e.g., 0 -> "C", 1 -> "C#").
/// Uses MIDI note 60+pc (octave 4) to derive the pitch display name.
fn pitch_class_name(pc: u8) -> String {
    let note = MidiNote::from_byte(60 + (pc % 12));
    format!("{}", note.pitch())
}

/// Chord quality interval patterns: (sorted_intervals_from_root, display_suffix).
///
/// Intervals include 0 (the root) and are in semitones. The algorithm tries each
/// note in the chord as the potential root and checks whether the resulting interval
/// set matches any known pattern.
const CHORD_PATTERNS: &[(&[u8], &str)] = &[
    // Triads
    (&[0, 4, 7], "major"),
    (&[0, 3, 7], "minor"),
    (&[0, 3, 6], "diminished"),
    (&[0, 4, 8], "augmented"),
    (&[0, 5, 7], "sus4"),
    (&[0, 2, 7], "sus2"),
    // 7th chords
    (&[0, 4, 7, 10], "dom7"),
    (&[0, 4, 7, 11], "maj7"),
    (&[0, 3, 7, 10], "min7"),
    (&[0, 3, 6, 9], "dim7"),
    (&[0, 3, 6, 10], "halfdim7"),
    (&[0, 3, 7, 11], "minmaj7"),
];

/// Try to match a sorted interval set against known chord patterns.
/// Returns the internal quality identifier if matched.
fn match_quality(intervals: &[u8]) -> Option<&'static str> {
    for (pattern, quality) in CHORD_PATTERNS {
        if intervals == *pattern {
            return Some(quality);
        }
    }
    None
}

/// Determine inversion based on which chord tone is in the bass.
///
/// `bass_pc` is the pitch class of the lowest note.
/// `root_pc` is the pitch class of the identified chord root.
/// `intervals` is the sorted interval set including 0 (root).
///
/// Returns None for root position, Some("Nth inv") for inversions.
fn inversion_label(bass_pc: u8, root_pc: u8, intervals: &[u8]) -> Option<&'static str> {
    if bass_pc == root_pc {
        return None; // Root position
    }
    let bass_interval = (bass_pc + 12 - root_pc) % 12;
    match intervals.iter().position(|&i| i == bass_interval) {
        Some(1) => Some("1st inv"), // 3rd in bass (for triads or 7th chords)
        Some(2) => Some("2nd inv"), // 5th in bass (triads) or 3rd in bass (7th chords)
        Some(3) => Some("3rd inv"), // 7th in bass (7th chords only)
        _ => None,
    }
}

/// Format chord name from root name and quality identifier.
fn format_chord(root: &str, quality: &str) -> String {
    match quality {
        "major" => format!("{} major", root),
        "minor" => format!("{}m", root),
        "diminished" => format!("{}dim", root),
        "augmented" => format!("{}aug", root),
        "sus4" => format!("{}sus4", root),
        "sus2" => format!("{}sus2", root),
        "dom7" => format!("{}7", root),
        "maj7" => format!("{}maj7", root),
        "min7" => format!("{}m7", root),
        "dim7" => format!("{}dim7", root),
        "halfdim7" => format!("{}m7b5", root),
        "minmaj7" => format!("{}mMaj7", root),
        _ => format!("{} {}", root, quality),
    }
}

/// Recognize MIDI note numbers and return a human-readable chord/note description.
///
/// # Behavior
/// - Empty: returns "nothing"
/// - Single note: returns note name with octave (e.g., "C4")
/// - Two notes: returns both note names sorted low to high (e.g., "C4, G4")
/// - Three or four notes: attempts chord recognition with inversion detection
/// - Five+ notes or no match: returns all note names sorted low to high
///
/// # Examples
/// ```
/// // Single note
/// assert_eq!(recognize_notes(&[60]), "C4");
/// // Triad
/// assert_eq!(recognize_notes(&[60, 64, 67]), "C major");
/// // 7th chord
/// assert_eq!(recognize_notes(&[60, 64, 67, 70]), "C7");
/// // Inversion
/// assert_eq!(recognize_notes(&[64, 67, 72]), "C major (1st inv)");
/// ```
pub fn recognize_notes(notes: &[u8]) -> String {
    if notes.is_empty() {
        return "nothing".to_string();
    }

    if notes.len() == 1 {
        return note_name(notes[0]);
    }

    if notes.len() == 2 {
        let mut sorted = notes.to_vec();
        sorted.sort();
        return format!("{}, {}", note_name(sorted[0]), note_name(sorted[1]));
    }

    // Get unique pitch classes, sorted ascending
    let pitch_classes: Vec<u8> = {
        let mut set = std::collections::BTreeSet::new();
        for &n in notes {
            set.insert(n % 12);
        }
        set.into_iter().collect()
    };

    // Find the lowest (bass) note's pitch class
    let bass_pc = notes.iter().min().unwrap() % 12;

    // Try each pitch class as the potential root
    for &root_pc in &pitch_classes {
        // Calculate intervals from this root (all become 0-11, sorted)
        let mut intervals: Vec<u8> = pitch_classes
            .iter()
            .map(|&pc| (pc + 12 - root_pc) % 12)
            .collect();
        intervals.sort();

        if let Some(quality) = match_quality(&intervals) {
            let root_name = pitch_class_name(root_pc);
            let chord_name = format_chord(&root_name, quality);

            let inv = inversion_label(bass_pc, root_pc, &intervals);
            return match inv {
                Some(label) => format!("{} ({label})", chord_name),
                None => chord_name,
            };
        }
    }

    // No chord match — list all note names sorted low to high
    let mut sorted = notes.to_vec();
    sorted.sort();
    sorted.iter().map(|&n| note_name(n)).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    // --- Single notes ---

    #[test]
    fn test_single_note_c4() {
        assert_eq!(recognize_notes(&[60]), "C4");
    }

    #[test]
    fn test_single_note_c_sharp_4() {
        assert_eq!(recognize_notes(&[61]), "C#4");
    }

    #[test]
    fn test_single_note_a4() {
        assert_eq!(recognize_notes(&[69]), "A4");
    }

    #[test]
    fn test_empty_returns_nothing() {
        assert_eq!(recognize_notes(&[]), "nothing");
    }

    // --- Intervals (2 notes) ---

    #[test]
    fn test_interval_c4_g4() {
        assert_eq!(recognize_notes(&[60, 67]), "C4, G4");
    }

    #[test]
    fn test_interval_reversed_order() {
        // Should sort lowest first
        assert_eq!(recognize_notes(&[67, 60]), "C4, G4");
    }

    // --- Triads root position ---

    #[test]
    fn test_c_major_triad() {
        assert_eq!(recognize_notes(&[60, 64, 67]), "C major");
    }

    #[test]
    fn test_c_minor_triad() {
        assert_eq!(recognize_notes(&[60, 63, 67]), "Cm");
    }

    #[test]
    fn test_c_diminished_triad() {
        assert_eq!(recognize_notes(&[60, 63, 66]), "Cdim");
    }

    #[test]
    fn test_c_augmented_triad() {
        assert_eq!(recognize_notes(&[60, 64, 68]), "Caug");
    }

    #[test]
    fn test_c_sus4() {
        assert_eq!(recognize_notes(&[60, 65, 67]), "Csus4");
    }

    #[test]
    fn test_c_sus2() {
        assert_eq!(recognize_notes(&[60, 62, 67]), "Csus2");
    }

    // --- 7th chords root position ---

    #[test]
    fn test_c_dominant_7th() {
        assert_eq!(recognize_notes(&[60, 64, 67, 70]), "C7");
    }

    #[test]
    fn test_c_major_7th() {
        assert_eq!(recognize_notes(&[60, 64, 67, 71]), "Cmaj7");
    }

    #[test]
    fn test_c_minor_7th() {
        assert_eq!(recognize_notes(&[60, 63, 67, 70]), "Cm7");
    }

    #[test]
    fn test_c_diminished_7th() {
        assert_eq!(recognize_notes(&[60, 63, 66, 69]), "Cdim7");
    }

    #[test]
    fn test_c_half_diminished_7th() {
        assert_eq!(recognize_notes(&[60, 63, 66, 70]), "Cm7b5");
    }

    #[test]
    fn test_c_minor_major_7th() {
        assert_eq!(recognize_notes(&[60, 63, 67, 71]), "CmMaj7");
    }

    // --- Inversions ---

    #[test]
    fn test_c_major_first_inversion() {
        // E-G-C (E is bass note at midi 64, root C is at midi 72)
        assert_eq!(recognize_notes(&[64, 67, 72]), "C major (1st inv)");
    }

    #[test]
    fn test_c_major_second_inversion() {
        // G-C-E (G is bass note at midi 67)
        assert_eq!(recognize_notes(&[67, 72, 76]), "C major (2nd inv)");
    }

    #[test]
    fn test_c7_first_inversion() {
        // E-G-Bb-C (E is bass at midi 64)
        assert_eq!(recognize_notes(&[64, 67, 70, 72]), "C7 (1st inv)");
    }

    // --- Unrecognized clusters ---

    #[test]
    fn test_cluster_three_semitones() {
        // C, C#, D -- not a known chord
        assert_eq!(recognize_notes(&[60, 61, 62]), "C4, C#4, D4");
    }

    #[test]
    fn test_cluster_five_notes() {
        // Five note chromatic cluster
        assert_eq!(recognize_notes(&[60, 61, 62, 63, 64]), "C4, C#4, D4, D#4, E4");
    }

    // --- Non-C root chords ---

    #[test]
    fn test_g_major_triad() {
        // G3-B3-D4: G=55, B=59, D=62
        assert_eq!(recognize_notes(&[55, 59, 62]), "G major");
    }

    #[test]
    fn test_d_minor_triad() {
        // D4-F4-A4: D=62, F=65, A=69
        assert_eq!(recognize_notes(&[62, 65, 69]), "Dm");
    }

    #[test]
    fn test_f_sharp_major_triad() {
        // F#-A#-C#: midi 66, 70, 73
        assert_eq!(recognize_notes(&[66, 70, 73]), "F# major");
    }
}
