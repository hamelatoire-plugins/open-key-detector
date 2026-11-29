---
status: accepted (built)
---

# The music is summed into a pitch-class profile from spectral peaks

To name a key we need to know how much of each of the twelve notes the music contains, whatever the octave. Ten times a second, `src/chroma.rs` takes an FFT of the last 300 ms (16384 samples at 44.1 and 48 kHz, so bins about 3 Hz wide), finds its peaks between 55 Hz and 5 kHz, places each one by parabolic interpolation and adds its amplitude to 120 bins around the octave, ten per semitone.

- **Peaks rather than every bin:** a note's energy spreads over neighbouring bins, and noise and drums fill the gaps. Counting only peaks, and only those within 50 dB of the loudest, keeps the profile to the notes.
- **Each analysis sums to 1:** a quiet verse counts as much as a loud chorus. A soft weight still fades out analyses whose loudest peak is below -40 dBFS, down to nothing at -75 dBFS, so fades and reverb tails don't outweigh the music.
- **55 Hz to 5 kHz:** below about A1 the FFT can't separate neighbouring semitones; above 5 kHz there's little but harmonics, cymbals and noise.
- **The Window:** the profile fades with a time constant set by the Window knob, from 5 seconds, to follow key changes, up to "Whole track", which keeps everything since the last reset.

Harmonics land on other notes (the third harmonic on the fifth), but every key profile already expects the fifth to be strong, so they're left in.

## Considered Options

- **A constant-Q transform:** resolves low notes better, but costs more and needs its own kernels; the 300 ms FFT is close enough for a key, which is judged over many seconds.
- **A neural network, as some commercial detectors use:** can be more accurate on hard material, but needs a trained model we could ship under the GPL and an inference runtime inside the plugin.

## Consequences

- An FFT of 16384 samples ten times a second is cheap enough to run on the audio thread all the time ([ADR 0006](0006-listen-on-the-audio-thread-even-when-closed.md)).
- Very low bass lines count less precisely than chords and melody.
