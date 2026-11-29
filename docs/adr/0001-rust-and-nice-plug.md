---
status: accepted (built)
---

# Rust and nice-plug for the plugin

The key detector ships as VST3 and CLAP plugins for Windows, macOS and Linux, plus an Audio Unit on macOS. It uses the same stack as the rest of the family: Rust with [nice-plug](https://codeberg.org/RustAudio/nice-plug), the RustAudio fork of nih-plug, and an egui editor through nice-plug-egui. One crate builds both formats and a standalone app, and the build, release and installer setup is shared with the other plugins.

## Considered Options

- **JUCE (C++):** the industry standard, with AU and AAX built in, but a heavy framework for one analysis plugin, and a different stack from the family.
- **An offline tool that reads audio files:** simpler, but users want the key of what's playing in their session, without exporting it first.

## Consequences

- nice-plug is pinned to a git commit on Codeberg in `Cargo.toml`, the same commit as the other plugins, with egui 0.37 as a direct dependency.
- No native AU or AAX. The Audio Unit is the CLAP wrapped by clap-wrapper ([ADR 0010](0010-audio-unit-through-clap-wrapper.md)).
