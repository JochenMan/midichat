// Reference tunes for intervals: the opening of a melody that starts with
// that interval. They only help if the player knows the tune, so this list is
// meant to be edited. All of these are old enough to be free to use.
//
// Key: the interval in semitones, positive is up and negative is down.
// steps: [semitones above the first note, length in beats].

export const SONGS = {
  2: { title: 'Alle meine Entchen', steps: [[0, 1], [2, 1], [4, 1], [5, 1], [7, 2], [7, 2]] },
  '-2': { title: 'Mary Had a Little Lamb', steps: [[0, 1], [-2, 1], [-4, 1], [-2, 1], [0, 1], [0, 1], [0, 2]] },
  '-1': { title: 'Für Elise', steps: [[0, 1], [-1, 1], [0, 1], [-1, 1], [0, 1], [-5, 1], [-2, 1], [-4, 1], [-7, 2]] },
  3: { title: 'Greensleeves', steps: [[0, 1], [3, 2], [5, 1], [7, 1.5], [9, 0.5], [7, 1]] },
  '-3': { title: 'Kuckuck, Kuckuck', steps: [[0, 1], [-3, 1.5], [0, 1], [-3, 1.5]] },
  4: { title: 'Oh, When the Saints', steps: [[0, 1], [4, 1], [5, 1], [7, 3]] },
  '-4': { title: 'Beethoven, Symphony No. 5', steps: [[0, 0.5], [0, 0.5], [0, 0.5], [-4, 3]] },
};

/** The tune for a two-note phrase, or null if there is none for its interval. */
export function songFor(notes) {
  if (notes.length !== 2) return null;
  return SONGS[String(notes[1] - notes[0])] ?? null;
}
