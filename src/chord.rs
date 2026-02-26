/// Recognize MIDI note numbers and return a human-readable chord/note description.
///
/// # Examples
/// - Single note: `recognize_notes(&[60])` -> "C4"
/// - Interval: `recognize_notes(&[60, 67])` -> "C4, G4"
/// - Triad: `recognize_notes(&[60, 64, 67])` -> "C major"
/// - 7th: `recognize_notes(&[60, 64, 67, 70])` -> "C7"
/// - Inversion: `recognize_notes(&[64, 67, 72])` -> "C major (1st inv)"
pub fn recognize_notes(_notes: &[u8]) -> String {
    // TODO: implement
    "not implemented".to_string()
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
        // E-G-C (E in bass, root C is on top)
        assert_eq!(recognize_notes(&[64, 67, 72]), "C major (1st inv)");
    }

    #[test]
    fn test_c_major_second_inversion() {
        // G-C-E (G in bass)
        assert_eq!(recognize_notes(&[67, 72, 76]), "C major (2nd inv)");
    }

    #[test]
    fn test_c7_first_inversion() {
        // E-G-Bb-C (E in bass)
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
        // F#-A#-C# (all in octave 4): 66, 70, 73
        assert_eq!(recognize_notes(&[66, 70, 73]), "F# major");
    }
}
