<div align="center">
  <img src="assets/logo.svg" alt="Tiny Whisper Logo" width="128" height="128" />
  <h1>Tiny Whisper</h1>
  <p><strong>Offline, CPU-only, Arabic & English push-to-talk dictation desktop app powered by Telegram's TinyASR (~30 MB per model).</strong></p>
</div>

---

## Features

- **Native Dark Minimalist GUI (`Rust + egui/eframe`)** — electric teal/cyan theme, tiny footprint, runs on **Linux, macOS, and Windows**.
- **Language Model Manager** — browse, download, and delete TinyASR quantized INT4 models (~30 MB each) right inside the app.
- **Visual Hotkey Picker** — customize toggle keys for **Arabic** (`Page_Down` default) and **English** (`<Shift>Page_Down` default) and apply directly to GNOME.
- **Floating Recording Pill** — minimal animated wave overlay (`tiny-whisper --pill`) shown only while listening.
- **Transcription History** — searchable log of recent dictations with one-click copy.
- **100% Offline & CPU-only** — zero GPU, zero API keys, zero cloud round trips.
- **Unicode-safe pasting** — copies output to clipboard and triggers `Ctrl+V` / `Cmd+V` so Arabic and mixed text work everywhere.
- **Built-in key-repeat debounce** — prevents rapid start/stop loops if you hold down the shortcut key.

---

## Quick Start: Linux (Ubuntu / PipeWire / X11)

### 1. Prerequisites

```bash
sudo apt install -y pipewire-bin xclip xdotool libnotify-bin curl gzip
```

Install Rust if you don't have it:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### 2. Install CLI & Models + Shortcuts

```bash
git clone https://github.com/domz-1/tiny-whisper.git
cd tiny-whisper
chmod +x linux/install.sh linux/tinyasr-dictate.sh
./linux/install.sh
```

### 3. Build & Launch the GUI App

```bash
cargo build --release
./target/release/tiny-whisper
```

---

## Project Structure

```text
.
├── app/          # Rust + egui desktop application (Cargo.toml, Cargo.lock, src/)
├── extension/    # GNOME Shell 45/46/47 live captions & translation extension
├── cli/          # Standalone tinyasr CLI wrapper source (main.rs)
├── linux/        # Installer and push-to-talk dictation scripts
├── assets/       # Logo, cover art, and .desktop entry
└── README.md
```

### Run the Desktop App from `app/`

```bash
cd app
cargo build --release
./target/release/tiny-whisper
```

### Install the Live Captions Extension from `extension/`

Requires GNOME Shell 45/46/47 and the TinyASR CLI/models from `linux/install.sh` above.

```bash
chmod +x extension/install.sh extension/captions-worker.sh
./extension/install.sh
gnome-extensions enable tiny-whisper-captions@domz-1.github.io
```

See [`extension/README.md`](extension/README.md) for usage, preferences, and troubleshooting.

---

## macOS & Windows

- **macOS:** Install `sox` + `rust`, build `tinyasr` with `cli/main.rs`, record 16 kHz mono WAV with `sox -d`, paste via `pbcopy` + `osascript`, and bind a hotkey in Raycast / Alfred / Hammerspoon.
- **Windows:** Install `rustup` + `ffmpeg` + AutoHotkey v2, build `tinyasr.exe`, record with `ffmpeg -f dshow`, set `A_Clipboard` and `Send("^v")`.

---

## Troubleshooting

- **Empty 44-byte WAV / no speech detected on Ubuntu:** Use `pw-record` (native PipeWire), not bare `arecord`.
- **Mic icon stuck on / rapid loops:** Key-repeat triggers ~30 events/sec when holding `Page Down`. `linux/tinyasr-dictate.sh` includes a 400 ms debounce—just tap once to start and tap once to stop.
- **Clean up stuck recorders:** `killall -q pw-record arecord aplay`
- **Debug log:** `/tmp/tinyasr-dictate/debug.log`

---

## License

- **Tiny Whisper** (app, logo, scripts, installer): **MIT**
- [TinyASR models](https://huggingface.co/TelegramMessenger/TinyASR) & [`dkaraush/tinyasr`](https://github.com/dkaraush/tinyasr): **Apache 2.0**
