# Open Key Detector

A plugin that listens to a track or a mix and names its key and scale (VST3 and CLAP, plus an Audio Unit on macOS), in Rust, built with nice-plug and egui. `README.md` covers the features, how to build it and the release process. `docs/adr/` records why things are the way they are: read the ADR before changing what it covers. An ADR marked `proposed` isn't built on `main`.

## How it works

- `src/chroma.rs` runs on the audio thread: an FFT ten times a second, its peaks from 55 Hz to 5 kHz added up in 120 bins around the octave (10 cents each), faded by the Window (ADR 0003).
- `src/key.rs` runs in the editor: it finds the tuning from the fine bins, folds them into 12 pitch classes and correlates them with 24 rotated key profiles (ADR 0004, ADR 0005).
- `src/editor.rs` draws the key, the runners-up, the notes heard and a circle of fifths.
- `installer/`: the Windows wizard (`windows/`, ADR 0009) and the Linux packages (`linux/build.sh`: .deb, .rpm and Arch, system-wide, ADR 0012).

## Commands

```sh
cargo test --lib                      # chroma and key tests on synthetic chords in all 24 keys
cargo xtask bundle key_detector --release    # target/bundled/<name>.vst3 and .clap
cargo run --release --bin key-detector-standalone -- --input-device ""
```

Check changes to the editor in a host or the standalone, since the tests only cover the analysis and the key maths. The tests run at 22.05 kHz to stay quick in debug builds.

## Rules the code depends on

- **Real-time safe `process`:** the FFT runs on the audio thread and keeps running with the editor closed (ADR 0006). Allocate every buffer when the sample rate is set, and only ever `try_lock` the shared chroma there. `assert_process_allocs` fails debug builds that allocate in `process`, so test with a debug build after touching that path.
- **Only Reset forgets:** hosts call `Plugin::reset()` whenever playback restarts, so it must not clear what was heard (ADR 0006).
- **Saved identities are permanent:** hosts save the parameter `#[id]`s, the `Profile` variant `#[id]`s, `CLAP_ID`, `VST3_CLASS_ID`, the AU's manufacturer and subtype codes in `au/CMakeLists.txt` (ADR 0010), the installer's `AppId` (ADR 0009) and the macOS package identifiers (ADR 0011) and the Linux package names (ADR 0012). Renaming one breaks every saved session or install, so add new ones beside the old ones.
- **GPL-3.0-or-later:** the project's licence (ADR 0002). A new dependency needs a GPL-compatible licence.

## Pull requests

- `main` only accepts pull requests, and a ruleset requires the checks `Build windows`, `Build linux` and `Build macos-universal` by name. Renaming the build job in `.github/workflows/build.yml` means updating the ruleset. Auto-merge is allowed, so a pull request can be set to merge itself once the checks pass.
- A merged pull request publishes a release only when it has a `release:patch`, `release:minor` or `release:major` label (ADR 0008). Leave the label to the user unless they name one.
- Commit with the GitHub noreply address. The repository is public, so personal email addresses, local paths and credentials stay out of commits.
- Stage files by exact path.
- Show visible changes with screenshots in the pull request description. For changes with nothing visible, say so instead.
- After a release, `/update-website` brings `site/` up to date with it.
