# Open Key Detector

A plugin that listens to a sample, a track or a whole mix and tells you its key and scale, in
VST3 and CLAP formats (plus Audio Unit on macOS), written in Rust with
[nice-plug](https://codeberg.org/RustAudio/nice-plug) and egui.

<img src="docs/screenshots/plugin.png" alt="The key detector showing A minor, its relative key, three alternatives, the notes heard and a circle of fifths" width="720">

- Play the music through it and it names the **key and scale** within a couple of seconds,
  then keeps refining. A first guess shows dimmed until 10 seconds of music, and the status
  turns to **Settled** once the key has held steady.
- The **relative key** and each key's code on the **wheel DJs use** for harmonic mixing (8A for
  A minor, 8B for C major).
- Three **alternatives** with how close each came, and whether the result is Clear, Fairly clear
  or Ambiguous.
- **Notes heard:** how much of each of the twelve notes the music has, with the key's scale lit
  up and a marker for what's playing now.
- A **circle of fifths** with all 24 keys, lit by how well each matches.
- **Tuning:** finds how far the music is tuned from A = 440 Hz, up to a quarter-tone either way,
  and folds the notes around that, so sharp or flat recordings still get the right key.
- **Window** from 5 seconds, to follow key changes, up to the whole track.
- **Profile:** Pop and electronic (the default), Classical (Krumhansl) or Scores (Temperley).
- **Hold** keeps the result while you play something else, **Reset** starts over for the next
  song, and **Copy** puts the key on the clipboard.
- Listens even with its window closed, so the key is ready when you open it.
- Drag the corner to resize the window. Drag the knob up or down to turn it, hold Shift for fine
  steps, and double-click to reset it.
- Passes audio through untouched.

## How it works

`src/chroma.rs` runs on the audio thread. Ten times a second it takes a Hann-windowed FFT of
the last ~300 ms of audio (16384 samples at 48 kHz), finds the spectral peaks between 55 Hz and
5 kHz, and adds their amplitudes to 120 bins around the octave, ten per semitone. Each analysis
counts equally, faded by the Window, and quiet ones count less. Every buffer is allocated
before playback starts, so the audio thread never allocates.

`src/key.rs` runs in the editor. It finds the tuning from where the peaks sit within the
semitone, folds the fine bins into twelve pitch classes around it, and correlates those with a
major and a minor key profile rotated to each of the twelve tonics. The best of the 24 is the
key. `src/editor.rs` draws the result.

Decisions behind the design, and the alternatives that were turned down, are recorded in
[`docs/adr/`](docs/adr). Check there before changing how something works. An ADR marked
`proposed` isn't built on `main` yet.

## Building

```sh
cargo xtask bundle key_detector --release
```

This writes `target/bundled/KeyDetector.vst3` and `KeyDetector.clap`. On Windows, copy them to
`C:\Program Files\Common Files\VST3` and `C:\Program Files\Common Files\CLAP`, or use the
installer below.

Every push to `main` and every pull request is built for Windows, Linux and macOS (universal:
Apple Silicon and Intel) by `.github/workflows/build.yml`. The bundles are attached to each run
as artifacts. A pull request that only changes the website or documentation (`site/`, `docs/`,
`.claude/`, `.github/workflows/pages.yml` or any `.md` file) skips the build steps, so its
required checks pass at once.

The macOS build also has `KeyDetector.component`, an Audio Unit for Logic,
GarageBand and other hosts that only load Audio Units. It's the CLAP wrapped with
[clap-wrapper](https://github.com/free-audio/clap-wrapper), with the CLAP inside it, so it works
on its own. To build it on a Mac, run `./au/build.sh` after
`cargo xtask bundle-universal key_detector --release`. CI checks it with Apple's `auval`.

The macOS builds aren't signed, so macOS blocks them at first. After copying them to
`~/Library/Audio/Plug-Ins/VST3`, `~/Library/Audio/Plug-Ins/CLAP` and
`~/Library/Audio/Plug-Ins/Components`, clear the quarantine flag with
`xattr -dr com.apple.quarantine` on each bundle.

There's also a standalone app:

```sh
cargo run --release --bin key-detector-standalone -- --input-device ""
```

An empty `--input-device` lists the available inputs. Pass one of the names to listen to it. If
WASAPI complains about the buffer size, pass `--sample-rate` and `--period-size` to match the
interface, such as `--sample-rate 44100 --period-size 1024`.

### Installing on Windows with the wizard

Download `open-key-detector-<version>-windows-setup.exe` from the
[latest release](https://github.com/hamelatoire-plugins/open-key-detector/releases/latest) and run
it. It asks for administrator rights, then has a checkbox for each format: VST3 goes to
`C:\Program Files\Common Files\VST3` and CLAP to `C:\Program Files\Common Files\CLAP`. Run it
again to update. The installer isn't signed, so SmartScreen may warn about it. Choose
"More info", then "Run anyway".

To build the installer yourself, install [Inno Setup](https://jrsoftware.org/isinfo.php) 6,
bundle the plugin, then run `installer/windows/build.ps1`:

```powershell
cargo xtask bundle key_detector --release
./installer/windows/build.ps1
```

It writes the installer to `target/installer/`.

### Installing on macOS with the installer

Download `open-key-detector-<version>-macos.pkg` from the
[latest release](https://github.com/hamelatoire-plugins/open-key-detector/releases/latest) and open it.
Choose **Customize** to untick formats. The plugin (universal: Apple Silicon and Intel) goes to
`/Library/Audio/Plug-Ins/VST3`, `.../CLAP` and `.../Components` (the Audio Unit),
so the installer asks for an administrator password. Open a newer one to update.

The package isn't signed or notarized yet, so macOS refuses to open it at first:

- **macOS 15 Sequoia and later:** click **Done**, open **System Settings → Privacy & Security**,
  scroll down to the message about the package and click **Open Anyway**, then confirm with your
  password.
- **macOS 14 and earlier:** Control-click (or right-click) the package in Finder, choose
  **Open**, then **Open** again in the dialog.

Plugins installed by the package aren't quarantined, so they load without the `xattr` step the
zip needs. If you copied the plugin to `~/Library/Audio/Plug-Ins` before, delete that copy so
your host doesn't list it twice. macOS has no uninstaller for packages: to remove the plugin,
delete its bundles from the folders above, then forget its receipts:

```sh
pkgutil --pkgs | grep com.hamelatoire.open-key-detector
sudo pkgutil --forget com.hamelatoire.open-key-detector.vst3   # and .clap, .au
```

To build the package yourself on a Mac, bundle the plugin and the Audio Unit as above, then run
`./installer/macos/build.sh`. It writes the package to `target/installer/`. See
[ADR 0011](docs/adr/0011-macos-installer-with-pkgbuild.md).

### Installing on Linux with a package

Each release has a package for each distribution family, from the
[latest release](https://github.com/hamelatoire-plugins/open-key-detector/releases/latest):

- Debian and Ubuntu: `open-key-detector-<version>-linux-amd64.deb`, with `sudo apt install ./<file>`
- Fedora: `open-key-detector-<version>-linux-x86_64.rpm`, with `sudo dnf install ./<file>`
- Arch: `open-key-detector-<version>-linux-x86_64.pkg.tar.zst`, with `sudo pacman -U ./<file>`

The plugins go to `/usr/lib/vst3/KeyDetector.vst3` and `/usr/lib/clap/KeyDetector.clap`, where hosts
look by default. Installing needs root. Remove the plugin with the same package manager:
`sudo apt remove open-key-detector`, `sudo dnf remove open-key-detector` or
`sudo pacman -R open-key-detector`.

Without root, copy the bundles into `~/.vst3` and `~/.clap` from the zip instead. Then your host
may list the plugin twice if the package is installed too.

To build the packages yourself, bundle the plugin, then run `./installer/linux/build.sh`. It
builds whichever of `dpkg-deb`, `rpmbuild` and `makepkg` is installed, and writes to
`target/installer/`. Run `makepkg` as a normal user. See
[ADR 0012](docs/adr/0012-linux-packages.md).

## Tests

```sh
cargo test --lib
```

The tests play chord progressions of tones with harmonics in all 24 keys and check that every
profile names each one, also when the whole thing is tuned up to 45 cents away from 440 Hz.
They also check where single notes land, the tuning estimate, the window, silence, key names,
relative keys and wheel codes.

## Releases

To publish a [release](https://github.com/hamelatoire-plugins/open-key-detector/releases), add a
label to the pull request before merging it (or before turning on auto-merge):

| Label           | Example         |
| --------------- | --------------- |
| `release:patch` | 0.1.4 → 0.1.5   |
| `release:minor` | 0.1.4 → 0.2.0   |
| `release:major` | 0.1.4 → 1.0.0   |

A merge without one of these labels publishes nothing. The release has the VST3 and CLAP
bundles for Windows, Linux and macOS attached, the Audio Unit in the macOS zip, the Windows and macOS
installers, and the Linux packages (.deb, .rpm and Arch). To publish a specific version, push a tag such as `v0.2.0`. See
[ADR 0008](docs/adr/0008-release-label-on-the-pull-request.md).

After a release, run `/update-website` in Claude Code. The skill in
`.claude/skills/update-website/` compares the site in `site/` with what the release contains,
then opens a pull request for whatever is out of date.

## Licence

GPL-3.0-or-later; see `COPYING`.
