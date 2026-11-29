---
status: accepted (built)
---

# The audio thread listens all the time, and only Reset forgets

The other plugins in the family only measure while their window is open. A key detector is different: users play the song, then look, so the plugin listens whenever audio passes through it and has a key ready when the window opens. Each analysis is one FFT of 16384 samples ten times a second, which costs little ([ADR 0003](0003-chroma-from-spectral-peaks.md)).

As in the other plugins, the analysis runs on the audio thread, allocates everything when the sample rate is set, and hands its result to the editor through a `Mutex` that the audio thread only ever `try_lock`s, skipping an update if the editor holds it. Reset and Hold are atomics the editor sets and the audio thread reads.

Hosts call `Plugin::reset()` whenever playback starts or jumps, so it doesn't clear what was heard: playing a song in sections still adds up. Only the Reset button starts over. A new sample rate (`activate()`) also starts over, since the bins change.

## Considered Options

- **Measure only while the window is open:** saves a little CPU, but users would have to replay the song with the window open.
- **Listen only while the host's transport plays:** the level gate already ignores silence, and the standalone and some hosts don't report a transport.

## Consequences

- What's heard isn't saved with the session; reopening a project means playing it again.
- Nothing on the audio thread may wait for the lock, allocate or block. Test with a debug build after touching `process` or `chroma.rs`.
