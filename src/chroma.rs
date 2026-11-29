//! Turns a stream of samples into a pitch-class profile, on the audio thread.
//!
//! Each analysis finds the peaks of a spectrum between [`MIN_HZ`] and [`MAX_HZ`] and adds their
//! amplitudes to [`BINS`] bins around the octave, ten per semitone. The fine bins let
//! [`crate::key`] work out how far the music is tuned from A = 440 Hz before it folds them into
//! twelve pitch classes, so a track tuned a little sharp or flat still lands on the right notes.

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use std::f32::consts::TAU;
use std::sync::Arc;

/// How often the spectrum is measured.
pub const ANALYSES_PER_SECOND: f32 = 10.0;
/// Bins per semitone, so each bin is 10 cents wide.
pub const BINS_PER_SEMITONE: usize = 10;
/// Bins around one octave.
pub const BINS: usize = 12 * BINS_PER_SEMITONE;
/// The lowest and highest frequencies counted. Below about A1 the FFT can't tell neighbouring
/// notes apart, and above about 5 kHz there's little but harmonics and cymbals.
pub const MIN_HZ: f32 = 55.0;
pub const MAX_HZ: f32 = 5000.0;
/// Peaks quieter than this, in dB below a full-scale sine, are ignored.
const PEAK_FLOOR_DB: f32 = -75.0;
/// Peaks this far below the loudest one in the same analysis are ignored.
const PEAK_RANGE_DB: f32 = 50.0;
/// An analysis whose loudest peak is at this level counts fully. Quieter ones count less, down
/// to nothing at [`PEAK_FLOOR_DB`], so fades and reverb tails don't outweigh the music.
const FULL_WEIGHT_DB: f32 = -40.0;
/// C0 in Hz, the bottom of bin 0, with A4 at 440 Hz.
const C0_HZ: f32 = 16.351_597;

/// The FFT size for a sample rate: about 300 ms of audio, so 16384 at 44.1 and 48 kHz. That
/// gives bins about 3 Hz wide, enough to separate the semitones down to the bass.
pub fn fft_size_for(sample_rate: f32) -> usize {
    ((sample_rate * 0.3) as usize).next_power_of_two().clamp(4096, 65536)
}

/// Where a frequency falls around the octave, in bins from C, from 0 up to [`BINS`].
pub fn bin_position(freq: f32) -> f32 {
    let semitones = 12.0 * (freq / C0_HZ).log2();
    (semitones * BINS_PER_SEMITONE as f32).rem_euclid(BINS as f32)
}

/// Keeps the most recent input, measures it at a fixed rate and adds up what it hears.
/// Allocates only in [`new()`][Self::new()], so [`push()`][Self::push()] is safe on the audio
/// thread.
pub struct ChromaAnalyzer {
    sample_rate: f32,
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    /// Scales an FFT magnitude so a full-scale sine reads 1.0.
    norm: f32,
    input: Vec<f32>,
    output: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    /// Amplitude per FFT bin.
    magnitudes: Vec<f32>,
    /// The last `fft.len()` samples, as a circular buffer; `ring_pos` is the oldest.
    ring: Vec<f32>,
    ring_pos: usize,
    hop: usize,
    since_analysis: usize,

    /// The latest analysis, summing to 1 unless it was silent.
    frame: [f32; BINS],
    /// Every analysis so far, each summing to its weight, faded by the window.
    profile: [f32; BINS],
    /// Seconds of music heard since the last reset, counting quiet analyses partly.
    heard: f32,
}

impl ChromaAnalyzer {
    pub fn new(sample_rate: f32) -> Self {
        let size = fft_size_for(sample_rate);
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(size);
        // Hann.
        let window: Vec<f32> = (0..size)
            .map(|i| 0.5 - 0.5 * (TAU * i as f32 / size as f32).cos())
            .collect();
        let norm = 2.0 / window.iter().sum::<f32>();
        Self {
            sample_rate,
            input: fft.make_input_vec(),
            output: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            magnitudes: vec![0.0; size / 2 + 1],
            fft,
            window,
            norm,
            ring: vec![0.0; size],
            ring_pos: 0,
            hop: (sample_rate / ANALYSES_PER_SECOND).round().max(1.0) as usize,
            since_analysis: 0,
            frame: [0.0; BINS],
            profile: [0.0; BINS],
            heard: 0.0,
        }
    }

    /// Forgets everything heard so far.
    pub fn reset(&mut self) {
        self.ring.fill(0.0);
        self.ring_pos = 0;
        self.since_analysis = 0;
        self.frame = [0.0; BINS];
        self.profile = [0.0; BINS];
        self.heard = 0.0;
    }

    pub fn fft_size(&self) -> usize {
        self.ring.len()
    }

    /// The latest analysis.
    pub fn frame(&self) -> &[f32; BINS] {
        &self.frame
    }

    /// Everything heard since the last reset, faded by the window.
    pub fn profile(&self) -> &[f32; BINS] {
        &self.profile
    }

    /// Seconds of music heard since the last reset.
    pub fn heard(&self) -> f32 {
        self.heard
    }

    /// Adds one sample. `window` is how many seconds the profile remembers, or infinity to
    /// keep everything since the last reset. Returns true when this sample triggered a new
    /// analysis.
    pub fn push(&mut self, sample: f32, window: f32) -> bool {
        self.ring[self.ring_pos] = sample;
        self.ring_pos = (self.ring_pos + 1) % self.ring.len();
        self.since_analysis += 1;
        if self.since_analysis < self.hop {
            return false;
        }
        self.since_analysis = 0;
        self.analyse(window);
        true
    }

    fn analyse(&mut self, window: f32) {
        // The ring holds exactly one FFT's worth, oldest sample at `ring_pos`.
        let (newer, older) = self.ring.split_at(self.ring_pos);
        for ((x, s), w) in self.input.iter_mut().zip(older.iter().chain(newer)).zip(&self.window) {
            *x = s * w;
        }
        // Only fails when the buffers have the wrong length, which `new()` rules out.
        let _ = self
            .fft
            .process_with_scratch(&mut self.input, &mut self.output, &mut self.scratch);
        for (m, c) in self.magnitudes.iter_mut().zip(&self.output) {
            *m = c.norm() * self.norm;
        }

        let bin_hz = self.sample_rate / self.fft_size() as f32;
        let first = ((MIN_HZ / bin_hz).floor() as usize).max(1);
        let last = ((MAX_HZ / bin_hz).ceil() as usize).min(self.magnitudes.len() - 2);
        let loudest = self.magnitudes[first..=last]
            .iter()
            .fold(0.0_f32, |a, &b| a.max(b));
        let loudest_db = 20.0 * loudest.max(1e-12).log10();
        let threshold = loudest.max(1e-12) * 10f32.powf(-PEAK_RANGE_DB / 20.0);
        let floor = 10f32.powf(PEAK_FLOOR_DB / 20.0);

        self.frame = [0.0; BINS];
        let mut total = 0.0;
        for k in first..=last {
            let (a, b, c) = (self.magnitudes[k - 1], self.magnitudes[k], self.magnitudes[k + 1]);
            if b <= a || b < c || b < threshold || b < floor {
                continue;
            }
            // Parabolic interpolation on the log magnitudes finds the peak between bins.
            let (la, lb, lc) = (a.max(1e-12).ln(), b.ln(), c.max(1e-12).ln());
            let denominator = la - 2.0 * lb + lc;
            let offset = if denominator < 0.0 {
                (0.5 * (la - lc) / denominator).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let freq = (k as f32 + offset) * bin_hz;
            if !(MIN_HZ..=MAX_HZ).contains(&freq) {
                continue;
            }
            // Split between the two nearest 10-cent bins.
            let position = bin_position(freq);
            let below = position.floor();
            let fraction = position - below;
            let below = below as usize % BINS;
            self.frame[below] += b * (1.0 - fraction);
            self.frame[(below + 1) % BINS] += b * fraction;
            total += b;
        }

        let weight = ((loudest_db - PEAK_FLOOR_DB) / (FULL_WEIGHT_DB - PEAK_FLOOR_DB)).clamp(0.0, 1.0);
        if total > 0.0 {
            for x in &mut self.frame {
                *x /= total;
            }
        }
        let keep = if window.is_finite() && window > 0.0 {
            (-1.0 / (window * ANALYSES_PER_SECOND)).exp()
        } else {
            1.0
        };
        for (p, f) in self.profile.iter_mut().zip(&self.frame) {
            *p = keep * *p + weight * f;
        }
        if total > 0.0 {
            self.heard += weight / ANALYSES_PER_SECOND;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SR: f32 = 22_050.0;

    fn feed(analyzer: &mut ChromaAnalyzer, freq: f32, amplitude: f32, seconds: f32) {
        let step = TAU * freq / SR;
        let mut phase = 0.0_f32;
        for _ in 0..(seconds * SR) as usize {
            analyzer.push(amplitude * phase.sin(), f32::INFINITY);
            phase = (phase + step) % TAU;
        }
    }

    fn loudest_bin(values: &[f32; BINS]) -> usize {
        values
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0
    }

    #[test]
    fn picks_a_size_for_each_sample_rate() {
        assert_eq!(fft_size_for(44_100.0), 16384);
        assert_eq!(fft_size_for(48_000.0), 16384);
        assert_eq!(fft_size_for(96_000.0), 32768);
    }

    #[test]
    fn places_notes_around_the_octave() {
        assert!((bin_position(440.0) - 90.0).abs() < 1e-2);
        assert!((bin_position(261.6256) - 0.0).abs() < 1e-2 || (bin_position(261.6256) - 120.0).abs() < 1e-2);
        // 30 cents sharp of A is three bins up.
        assert!((bin_position(440.0 * 2f32.powf(0.3 / 12.0)) - 93.0).abs() < 1e-2);
    }

    #[test]
    fn a_sine_lands_on_its_pitch_class() {
        let mut analyzer = ChromaAnalyzer::new(SR);
        feed(&mut analyzer, 440.0, 0.5, 1.0);
        assert_eq!(loudest_bin(analyzer.frame()), 90);
        assert!((analyzer.frame().iter().sum::<f32>() - 1.0).abs() < 1e-3);
        assert_eq!(loudest_bin(analyzer.profile()), 90);
    }

    #[test]
    fn a_low_note_still_lands_on_its_pitch_class() {
        let mut analyzer = ChromaAnalyzer::new(SR);
        // E2, the guitar's lowest string.
        feed(&mut analyzer, 82.407, 0.5, 1.0);
        assert_eq!(loudest_bin(analyzer.frame()), 40);
    }

    #[test]
    fn silence_adds_nothing() {
        let mut analyzer = ChromaAnalyzer::new(SR);
        feed(&mut analyzer, 440.0, 0.0, 1.0);
        assert!(analyzer.profile().iter().all(|&x| x == 0.0));
        assert_eq!(analyzer.heard(), 0.0);
    }

    #[test]
    fn counts_the_music_it_hears() {
        let mut analyzer = ChromaAnalyzer::new(SR);
        feed(&mut analyzer, 440.0, 0.5, 2.0);
        assert!((analyzer.heard() - 2.0).abs() < 0.15, "heard {}", analyzer.heard());
        analyzer.reset();
        assert_eq!(analyzer.heard(), 0.0);
        assert!(analyzer.profile().iter().all(|&x| x == 0.0));
    }

    #[test]
    fn a_short_window_forgets_old_notes() {
        let mut analyzer = ChromaAnalyzer::new(SR);
        let mut phase = 0.0_f32;
        for (freq, seconds) in [(440.0, 4.0), (329.63, 4.0)] {
            let step = TAU * freq / SR;
            for _ in 0..(seconds * SR) as usize {
                analyzer.push(0.5 * phase.sin(), 1.0);
                phase = (phase + step) % TAU;
            }
        }
        let profile = analyzer.profile();
        assert!(profile[40] > 20.0 * profile[90], "E {} A {}", profile[40], profile[90]);
    }
}
