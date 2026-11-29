//! Works out the key from a pitch-class profile.
//!
//! The profile from [`crate::chroma`] has ten bins per semitone. [`tuning_cents()`] finds where
//! the notes sit within those bins, [`fold()`] sums them into twelve pitch classes around that
//! tuning, and [`rank()`] correlates the result with a major and a minor key profile rotated to
//! each of the twelve tonics.

use crate::chroma::{BINS, BINS_PER_SEMITONE};
use nice_plug::prelude::Enum;
use std::f32::consts::{PI, TAU};

/// Sharps and flats as most key signatures spell them.
const MAJOR_NAMES: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
const MINOR_NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B"];
/// The pitch classes for a chroma display, spelled with sharps.
pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

const MAJOR_SCALE: [usize; 7] = [0, 2, 4, 5, 7, 9, 11];
/// Natural minor, with the raised seventh of the harmonic minor, as both are common.
const MINOR_SCALE: [usize; 7] = [0, 2, 3, 5, 7, 8, 10];

#[derive(Enum, Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    /// Weights from a corpus of pop, rock and electronic music, as used by many DJ tools.
    #[id = "shaath"]
    #[name = "Pop and electronic"]
    Shaath,
    /// Weights from listening tests on how well each note fits a key.
    #[id = "krumhansl"]
    #[name = "Classical (Krumhansl)"]
    Krumhansl,
    /// Weights from how often each note appears in common-practice classical scores.
    #[id = "temperley"]
    #[name = "Scores (Temperley)"]
    Temperley,
}

impl Profile {
    /// How strongly each scale degree from the tonic belongs to a major and a minor key.
    fn weights(self) -> (&'static [f32; 12], &'static [f32; 12]) {
        match self {
            // S. Shaath, "Estimation of key in digital music recordings", 2011.
            Profile::Shaath => (
                &[6.6, 2.0, 3.5, 2.3, 4.6, 4.0, 2.5, 5.2, 2.4, 3.7, 2.3, 3.4],
                &[6.5, 2.7, 3.5, 5.4, 2.6, 3.5, 2.5, 5.2, 4.0, 2.7, 4.3, 3.2],
            ),
            // C. Krumhansl and E. Kessler, 1982.
            Profile::Krumhansl => (
                &[6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88],
                &[6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17],
            ),
            // D. Temperley, from the Kostka and Payne harmony textbook, 2007.
            Profile::Temperley => (
                &[0.748, 0.060, 0.488, 0.082, 0.670, 0.460, 0.096, 0.715, 0.104, 0.366, 0.057, 0.400],
                &[0.712, 0.084, 0.474, 0.618, 0.049, 0.460, 0.105, 0.747, 0.404, 0.067, 0.133, 0.330],
            ),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// The tonic's pitch class, with C at 0.
    pub tonic: usize,
    pub mode: Mode,
}

impl Key {
    pub const fn new(tonic: usize, mode: Mode) -> Self {
        Self { tonic: tonic % 12, mode }
    }

    /// The tonic as most key signatures spell it.
    pub fn tonic_name(self) -> &'static str {
        match self.mode {
            Mode::Major => MAJOR_NAMES[self.tonic],
            Mode::Minor => MINOR_NAMES[self.tonic],
        }
    }

    /// "A minor".
    pub fn name(self) -> String {
        let mode = match self.mode {
            Mode::Major => "major",
            Mode::Minor => "minor",
        };
        format!("{} {mode}", self.tonic_name())
    }

    /// "Am", as on a chord chart.
    pub fn short_name(self) -> String {
        match self.mode {
            Mode::Major => self.tonic_name().to_owned(),
            Mode::Minor => format!("{}m", self.tonic_name()),
        }
    }

    /// The key with the same notes and the other mode: A minor for C major and back.
    pub fn relative(self) -> Self {
        match self.mode {
            Mode::Major => Key::new(self.tonic + 9, Mode::Minor),
            Mode::Minor => Key::new(self.tonic + 3, Mode::Major),
        }
    }

    /// The key's place on the wheel DJs use for harmonic mixing: 8B for C major, 8A for A
    /// minor. Neighbouring numbers are a fifth apart, and A and B of one number are relatives.
    pub fn wheel_code(self) -> String {
        let major = match self.mode {
            Mode::Major => self.tonic,
            Mode::Minor => self.relative().tonic,
        };
        let number = (major * 7 + 7) % 12 + 1;
        let letter = match self.mode {
            Mode::Major => 'B',
            Mode::Minor => 'A',
        };
        format!("{number}{letter}")
    }

    /// Which pitch classes belong to the key's scale.
    pub fn scale(self) -> [bool; 12] {
        let degrees = match self.mode {
            Mode::Major => &MAJOR_SCALE,
            Mode::Minor => &MINOR_SCALE,
        };
        let mut notes = [false; 12];
        for degree in degrees {
            notes[(self.tonic + degree) % 12] = true;
        }
        notes
    }
}

/// How far the notes in a profile are tuned from A = 440 Hz, in cents from -50 up to 50.
/// Each bin votes with its weight for where in the semitone it sits, as an angle, so notes
/// either side of a semitone's edge pull the same way.
pub fn tuning_cents(profile: &[f32; BINS]) -> f32 {
    let (mut x, mut y) = (0.0_f32, 0.0_f32);
    for (bin, &weight) in profile.iter().enumerate() {
        let angle = TAU * (bin % BINS_PER_SEMITONE) as f32 / BINS_PER_SEMITONE as f32;
        x += weight * angle.cos();
        y += weight * angle.sin();
    }
    if x * x + y * y < 1e-20 {
        return 0.0;
    }
    y.atan2(x) / TAU * 100.0
}

/// The frequency of A4 that a tuning in cents means.
pub fn reference_hz(cents: f32) -> f32 {
    440.0 * 2f32.powf(cents / 1200.0)
}

/// Sums the fine bins into twelve pitch classes centred `cents` away from equal temperament
/// at A = 440 Hz. A bin counts fully at a semitone's centre and fades to nothing at its edges.
pub fn fold(profile: &[f32; BINS], cents: f32) -> [f32; 12] {
    let mut chroma = [0.0; 12];
    let shift = cents / 100.0;
    for (bin, &weight) in profile.iter().enumerate() {
        let semitone = bin as f32 / BINS_PER_SEMITONE as f32 - shift;
        let nearest = semitone.round();
        let distance = semitone - nearest;
        let share = (PI * distance).cos().powi(2);
        chroma[(nearest as i32).rem_euclid(12) as usize] += weight * share;
    }
    chroma
}

/// All 24 keys and how well the chroma matches each, best first. The score is the Pearson
/// correlation with the key's profile, from -1 to 1.
pub fn rank(chroma: &[f32; 12], profile: Profile) -> [(Key, f32); 24] {
    let (major, minor) = profile.weights();
    let mut ranking = [(Key::new(0, Mode::Major), 0.0); 24];
    for tonic in 0..12 {
        for (i, (mode, weights)) in [(Mode::Major, major), (Mode::Minor, minor)].into_iter().enumerate() {
            let mut rotated = [0.0; 12];
            for (degree, &w) in weights.iter().enumerate() {
                rotated[(tonic + degree) % 12] = w;
            }
            ranking[tonic * 2 + i] = (Key::new(tonic, mode), correlation(chroma, &rotated));
        }
    }
    ranking.sort_by(|a, b| b.1.total_cmp(&a.1));
    ranking
}

fn correlation(a: &[f32; 12], b: &[f32; 12]) -> f32 {
    let mean_a = a.iter().sum::<f32>() / 12.0;
    let mean_b = b.iter().sum::<f32>() / 12.0;
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (x - mean_a, y - mean_b);
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    if aa * bb <= 1e-20 {
        return 0.0;
    }
    ab / (aa * bb).sqrt()
}

/// How clearly the best key stands out from the next one, from 0 to 1. Relative keys share
/// their notes, so a low value often just means the music sits between them.
pub fn clarity(ranking: &[(Key, f32); 24]) -> f32 {
    ((ranking[0].1 - ranking[1].1) / 0.15).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chroma::ChromaAnalyzer;

    const SR: f32 = 22_050.0;

    #[test]
    fn names_keys_as_key_signatures_do() {
        assert_eq!(Key::new(10, Mode::Major).name(), "Bb major");
        assert_eq!(Key::new(6, Mode::Minor).name(), "F# minor");
        assert_eq!(Key::new(8, Mode::Minor).short_name(), "G#m");
        assert_eq!(Key::new(1, Mode::Major).short_name(), "Db");
    }

    #[test]
    fn relatives_share_their_notes() {
        for tonic in 0..12 {
            for mode in [Mode::Major, Mode::Minor] {
                let key = Key::new(tonic, mode);
                assert_ne!(key.relative().mode, key.mode);
                assert_eq!(key.relative().relative(), key);
            }
        }
        assert_eq!(Key::new(0, Mode::Major).relative(), Key::new(9, Mode::Minor));
    }

    #[test]
    fn places_keys_on_the_wheel() {
        assert_eq!(Key::new(0, Mode::Major).wheel_code(), "8B");
        assert_eq!(Key::new(9, Mode::Minor).wheel_code(), "8A");
        assert_eq!(Key::new(7, Mode::Major).wheel_code(), "9B");
        assert_eq!(Key::new(5, Mode::Major).wheel_code(), "7B");
        assert_eq!(Key::new(11, Mode::Major).wheel_code(), "1B");
        assert_eq!(Key::new(8, Mode::Minor).wheel_code(), "1A");
        assert_eq!(Key::new(4, Mode::Minor).wheel_code(), "9A");
    }

    #[test]
    fn scales_have_seven_notes_from_the_tonic() {
        let c = Key::new(0, Mode::Major).scale();
        assert_eq!(c.iter().filter(|&&x| x).count(), 7);
        assert!(c[0] && c[4] && c[7] && !c[1]);
        assert_eq!(Key::new(9, Mode::Minor).scale(), c);
    }

    #[test]
    fn finds_the_tuning_of_detuned_notes() {
        for cents in [-40.0, -20.0, 0.0, 15.0, 33.0] {
            let mut profile = [0.0; BINS];
            for semitone in [0, 4, 7] {
                let position = semitone as f32 * 10.0 + cents / 10.0;
                let below = position.floor();
                let f = position - below;
                profile[(below as i32).rem_euclid(BINS as i32) as usize] += 1.0 - f;
                profile[((below as i32 + 1).rem_euclid(BINS as i32)) as usize] += f;
            }
            let found = tuning_cents(&profile);
            assert!((found - cents).abs() < 1.0, "{cents} cents read as {found}");
            let chroma = fold(&profile, found);
            for semitone in [0, 4, 7] {
                assert!(chroma[semitone] > 0.95, "{cents} cents: {chroma:?}");
            }
        }
    }

    /// A chord of tones with a few harmonics each, like a pad or an organ.
    fn play(analyzer: &mut ChromaAnalyzer, phases: &mut [f32; 16], midi: &[i32], cents: f32, seconds: f32) {
        let steps: Vec<f32> = midi
            .iter()
            .flat_map(|&note| {
                let freq = 440.0 * 2f32.powf((note as f32 - 69.0 + cents / 100.0) / 12.0);
                (1..=4).map(move |h| TAU * freq * h as f32 / SR)
            })
            .collect();
        for _ in 0..(seconds * SR) as usize {
            let mut sample = 0.0;
            for (i, (phase, step)) in phases.iter_mut().zip(&steps).enumerate() {
                sample += 0.08 * phase.sin() / (i % 4 + 1) as f32;
                *phase = (*phase + step) % TAU;
            }
            analyzer.push(sample, f32::INFINITY);
        }
    }

    /// Plays a progression in a key, with the root in the bass, and returns what it hears.
    fn detect(tonic: i32, mode: Mode, cents: f32, profile: Profile) -> Key {
        let mut analyzer = ChromaAnalyzer::new(SR);
        let mut phases = [0.0; 16];
        // I IV V I in major and i iv V i in minor, with the raised seventh in V.
        let (third, sixth) = match mode {
            Mode::Major => (4, 9),
            Mode::Minor => (3, 8),
        };
        let chords: [[i32; 4]; 4] = [
            [0 - 12, 0, third, 7],
            [5 - 12, 5, sixth, 12],
            [7 - 12, 7, 11, 14],
            [0 - 12, 0, third, 7],
        ];
        for chord in chords {
            let notes: Vec<i32> = chord.iter().map(|n| 48 + tonic + n).collect();
            play(&mut analyzer, &mut phases, &notes, cents, 1.0);
        }
        let cents = tuning_cents(analyzer.profile());
        rank(&fold(analyzer.profile(), cents), profile)[0].0
    }

    #[test]
    fn finds_every_major_and_minor_key() {
        for profile in [Profile::Shaath, Profile::Krumhansl, Profile::Temperley] {
            for tonic in 0..12 {
                for mode in [Mode::Major, Mode::Minor] {
                    let found = detect(tonic, mode, 0.0, profile);
                    assert_eq!(found, Key::new(tonic as usize, mode), "{profile:?}");
                }
            }
        }
    }

    #[test]
    fn finds_the_key_of_music_tuned_off_440() {
        for cents in [-35.0, 25.0, 45.0] {
            assert_eq!(detect(2, Mode::Major, cents, Profile::Shaath), Key::new(2, Mode::Major));
            assert_eq!(detect(4, Mode::Minor, cents, Profile::Shaath), Key::new(4, Mode::Minor));
        }
    }

    #[test]
    fn hears_the_tuning_of_real_notes() {
        let mut analyzer = ChromaAnalyzer::new(SR);
        let mut phases = [0.0; 16];
        play(&mut analyzer, &mut phases, &[57, 60, 64], 20.0, 2.0);
        let cents = tuning_cents(analyzer.profile());
        assert!((cents - 20.0).abs() < 3.0, "read {cents} cents");
        assert!((reference_hz(cents) - 445.1).abs() < 1.5);
    }

    #[test]
    fn silence_has_no_clear_key() {
        let ranking = rank(&[0.0; 12], Profile::Shaath);
        assert_eq!(clarity(&ranking), 0.0);
        assert!(ranking.iter().all(|&(_, score)| score == 0.0));
    }
}
