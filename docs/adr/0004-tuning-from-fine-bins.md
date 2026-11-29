---
status: accepted (built)
---

# The tuning is found from the fine bins before they're folded into notes

Recordings aren't always tuned to A = 440 Hz: older records, varispeed and some orchestras sit up to a quarter-tone away. If the notes went straight into twelve semitone bins, a track 40 cents sharp would leak into the wrong notes. So the profile keeps ten bins per semitone, and `key::tuning_cents()` finds where the notes sit within the semitone: each bin votes for its position as an angle around a circle, weighted by its level, and the average angle is the offset from 440 Hz. `key::fold()` then sums the fine bins into twelve pitch classes centred on that offset, each bin counting fully at a semitone's centre and fading to nothing at its edge.

The editor shows the result as the Tuning readout, for example "A = 442.5 Hz (+10 cents)".

## Considered Options

- **Estimate the tuning per analysis and shift as it goes:** early analyses would be folded with a tuning that later turns out wrong. Folding at the end uses all the evidence.
- **Assume 440 Hz:** simplest, and right for most modern productions, but wrong on exactly the material where a detector helps most.

## Consequences

- A track exactly a quarter-tone off is ambiguous by nature and can fall either way.
- The profile handed from the audio thread to the editor is 120 numbers, not 12.
