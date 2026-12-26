[![Build and Release](https://github.com/CodingTee/brainworkshop/actions/workflows/zip.yml/badge.svg?branch=main)](https://github.com/CodingTee/brainworkshop/actions/workflows/zip.yml)

# Brain Workshop (Native Rust Edition)

Brain Workshop is a free, open-source dual N-back brain training program. This is a native Rust rewrite of the classic Python/Pyglet version, built with [iced](https://github.com/iced-rs/iced) for the GUI and [rodio](https://github.com/RustAudio/rodio) / [symphonia](https://github.com/pdeljanov/Symphonia) for audio.

It keeps full compatibility with the original 220 training modes, `config.ini` settings, and `stats.txt` history, while adding a modern interface, native audio decoding without external codecs, and deeper training analytics.

If you find this useful, please star the repository.

## Features

- **220 training modes**: position, color, image, audio, and arithmetic N-back, including multi-stimulus, combination, and Jaeggi-style protocols.
- **Adaptive difficulty**: standard and Jaeggi scoring, configurable advance and fallback thresholds, plus Variable N-Back.
- **Native audio**: plays WAV, MP3, OGG, FLAC, and M4A directly through symphonia, with no AVBin or FFmpeg runtime dependency. Left and right channels are hard-panned for dual-audio modes.
- **Progress and analytics**: session history in `sessions.jsonl`, one-way import of legacy `stats.txt`, level curves, reaction-time distribution, 3x3 error hotspots, lure resistance, and per-trial replay.
- **Saccadic eye exercise**: a separate eye-movement drill accessible from the dashboard.
- **Five themes**, mouse or keyboard input, Zen mode, and a focus lead-in halo.
- **Cross-platform**: Windows, macOS (Apple Silicon and Intel), and Linux.

## Downloads

Prebuilt archives for all four platforms are published on the [Releases](https://github.com/CodingTee/brainworkshop/releases) page. Each archive bundles the executable and the `res/` resource folder, so you can unzip and run it directly.

## Building from source

You need a stable Rust toolchain (Edition 2021). On Linux, install the audio and window system development libraries first:

```bash
sudo apt-get install libasound2-dev libxkbcommon-dev libwayland-dev libvulkan-dev
```

Then build and test:

```bash
cargo build --release
cargo test
```

The release binary is `target/release/brainworkshop` (or `brainworkshop.exe` on Windows). Make sure the `res/` folder sits next to the executable, or pass `--resdir` to point to it.

## Command-line options

| Option | Description |
|---|---|
| `--datadir <DIR>` | Directory for `config.ini` and session data |
| `--resdir <DIR>` | Directory containing the `res/` resources |
| `--profile <NAME>` / `--user <NAME>` | User profile to load (default: `default`) |
| `--nosound` | Disable audio output |

## Where data is stored

The data directory follows the original Python version's layout:

| Platform | Path |
|---|---|
| Windows | `%APPDATA%/Brain Workshop/data` |
| macOS | `~/Library/Application Support/Brain Workshop/data` |
| Linux | `~/.brainworkshop/data` |

Each profile gets its own `config.ini` (named `<profile>-config.ini`, or `config.ini` for `default`) and `sessions.jsonl`. Legacy `stats.txt` files are imported once on startup, read-only, so your existing history carries over without being modified.

## Controls

Default match keys can be remapped in Settings. The main defaults are:

| Key | Action |
|---|---|
| `A` / `L` / `;` | Position / Audio 1 / Audio 2 match |
| `F` / `J` | Color / Image match |
| `Space` | Start a session (or advance in self-paced mode) |
| `M` | Toggle manual mode |
| `F1` / `F2` | Decrease / increase N-back level (manual mode) |
| `F3` / `F4` | Decrease / increase trials per session (manual mode) |
| `F5` / `F6` | Adjust time per trial (manual mode) |
| `P` | Pause / resume |
| `F8` | Toggle Zen HUD |
| `Esc` / `X` | Exit the current session |

For a step-by-step introduction to dual N-back training, see [Readme-instructions.txt](Readme-instructions.txt). To add your own sound sets, image sets, or music, see [Readme-resources.txt](Readme-resources.txt).

## Project layout

- `src/main.rs`: application entry point, screens, and event handling
- `src/engine.rs`: trial generation, stimulus scheduling, and scoring
- `src/modes.rs`: the 220-mode registry
- `src/config.rs`: `config.ini` parsing and effective settings
- `src/audio.rs`: background audio engine and native codecs
- `src/stats.rs`: session logging, analytics, and legacy import
- `src/ui/`: widgets, canvas rendering, themes, and charts

## Branches

- `main`: the native Rust edition (this version)
- `python-latest`, `python-upstream`, `python-legacy`: archived Python/Pyglet versions kept for reference

## License

GPL-2.0-or-later. See [LICENSE.md](LICENSE.md).
