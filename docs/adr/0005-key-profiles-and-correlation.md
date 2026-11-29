---
status: accepted (built)
---

# The key is the best correlation with a rotated key profile

`key::rank()` correlates the twelve pitch classes with a major and a minor key profile rotated to each of the twelve tonics, and sorts the 24 keys by Pearson correlation. The best is the key; the next three are shown as alternatives, and the gap between the first two as Clear, Fairly clear or Ambiguous. Relative keys (C major and A minor) share all their notes, so a small gap between them is a real ambiguity in the music, not a fault.

A Profile menu picks the weights:

- **Pop and electronic** (default): Shaath's weights, used by many DJ tools and tuned on modern recordings.
- **Classical (Krumhansl):** Krumhansl and Kessler's listening tests.
- **Scores (Temperley):** how often each note appears in common-practice scores.

The tests play I-IV-V-I and i-iv-V-i in all 24 keys, and detuned by up to 45 cents, and every profile names each key correctly.

The editor names a key after 2 seconds of music, dims it as a first guess until 10 seconds, and calls it settled once the best key has held for 5 seconds of music. It spells keys as key signatures do (Bb major, F# minor), adds the relative key and the code on the wheel DJs use for harmonic mixing (8A for A minor), and draws the 24 keys on a circle of fifths, lit by how well each matches.

## Considered Options

- **Only one profile:** simpler, but no profile suits every style, and a second opinion helps check a doubtful result.
- **Sending the key to other plugins**, as some commercial detectors do with their own tuners: there's no standard way to share it between plugins from different makers. A Copy button puts the key on the clipboard instead.

## Consequences

- The `Profile` variants' `#[id]`s are saved in sessions and must never change.
- Modes other than major and minor (Dorian, Mixolydian) come out as their nearest major or minor key.
