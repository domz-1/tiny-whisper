# TinyASR Dictate

Offline, CPU-only, push-to-talk / toggle voice dictation powered by Telegram's [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) (~30 MB per quantized INT4 language model, zero GPU required).

Tap a key (`Page Down` for **Arabic**, `Shift + Page Down` for **English**), speak, tap again, and the transcribed text is automatically pasted into whatever input you're focused on.

---

## Features

- **100% Offline & CPU-only** — uses ~30–38 MB INT4 Zipformer models (`ar.tzf`, `en-es-it-pt.tzf`, plus `silero_vad.onnx`).
- **Tiny 1.4 MB Rust CLI** — zero external crate dependencies; no need to clone huge model directories.
- **Unicode-safe pasting** — copies output to the clipboard and triggers `Ctrl+V` / `Cmd+V`, so Arabic, mixed text, and punctuation work reliably in every app.
- **Built-in key-repeat debounce** — prevents rapid start/stop loops if you hold down the shortcut key.
- **Works across reboots** — no background daemon required; the OS shortcut runs the script on demand.

---

## Quick Start: Linux (Ubuntu / PipeWire / X11)

### 1. Prerequisites

```bash
sudo apt install -y pipewire-bin xclip xdotool libnotify-bin curl gzip
```

Make sure Rust (`cargo`) is installed:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### 2. Run the Installer

```bash
git clone https://github.com/domz-1/tinyasr-dictate.git
cd tinyasr-dictate
chmod +x linux/install.sh linux/tinyasr-dictate.sh
./linux/install.sh
```

What `linux/install.sh` does:
1. Downloads only the lightweight models from Hugging Face into `~/.local/share/tinyasr/models/`:
   - `ar.tzf` (Arabic, ~29.8 MB compressed)
   - `en-es-it-pt.tzf` (English, ~30.7 MB compressed)
   - `silero_vad.onnx` (Voice Activity Detection, ~1.8 MB compressed)
2. Downloads only the Rust source files from `dkaraush/tinyasr` (no heavy bundled assets), compiles the `tinyasr` CLI with `cli/main.rs`, and installs it to `~/.local/bin/tinyasr`.
3. Installs `linux/tinyasr-dictate.sh` to `~/.local/bin/tinyasr-dictate.sh`.
4. Registers GNOME custom keyboard shortcuts:
   - **`Page Down`** → Arabic dictation
   - **`Shift + Page Down`** → English dictation

### 3. Usage

- **Tap `Page Down` once** → starts listening (notification appears).
- **Speak** your Arabic sentence.
- **Tap `Page Down` again** → transcribes offline and pastes directly into your active window (also stays in clipboard).
- Use **`Shift + Page Down`** for English.

---

## Changing Languages or Hotkeys

### Switch / add any of TinyASR's 75 languages

Browse the available `.tzf.gz` models in [TelegramMessenger/TinyASR/models](https://huggingface.co/TelegramMessenger/TinyASR/tree/main/models), download the one you want, decompress it into `~/.local/share/tinyasr/models/`, and pass its language code to `tinyasr-dictate.sh`:

```bash
curl -fSL "https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models/fr-de.tzf.gz" -o ~/.local/share/tinyasr/models/fr-de.tzf.gz
gunzip -f ~/.local/share/tinyasr/models/fr-de.tzf.gz
```

Then update the model mapping inside `~/.local/bin/tinyasr-dictate.sh`.

### Change the hotkey (GNOME)

Open **Settings → Keyboard → View and Customize Shortcuts → Custom Shortcuts**, and edit:
- **TinyASR Arabic Dictation** (default: `Page_Down`)
- **TinyASR English Dictation** (default: `<Shift>Page_Down`)

Or via terminal:

```bash
gsettings set org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/tinyasr-ar/ binding 'F9'
```

---

## macOS Setup

1. Install dependencies:
   ```bash
   brew install sox rust
   ```
2. Build `tinyasr` using the same `cli/main.rs` and download the models into `~/.local/share/tinyasr/models/`.
3. Record with `sox -d -r 16000 -c 1 -b 16 /tmp/tinyasr.wav` (toggle via PID file).
4. Copy & paste via:
   ```bash
   printf '%s' "$TEXT" | pbcopy
   osascript -e 'tell application "System Events" to keystroke "v" using command down'
   ```
5. Bind the script to a global hotkey using **Raycast**, **Alfred**, **Hammerspoon**, or **Shortcuts** (macOS will ask for Microphone and Accessibility permissions once).

---

## Windows Setup

1. Install **Rust** (`rustup`), **ffmpeg**, and **AutoHotkey v2**.
2. Build `tinyasr.exe` using `cli/main.rs` and download `ar.tzf`, `en-es-it-pt.tzf`, and `silero_vad.onnx` into `%LOCALAPPDATA%\tinyasr\models\`.
3. Use a small **AutoHotkey v2** script bound to `PgDn` (`Page Down`) to:
   - Start/stop recording 16kHz mono PCM WAV with `ffmpeg -f dshow -i audio="YOUR_MIC" -ar 16000 -ac 1 %TEMP%\tinyasr.wav`
   - Run `tinyasr.exe` on the WAV file
   - Set `A_Clipboard := result` and send `Send("^v")`.

---

## Troubleshooting (Real Lessons Learned)

- **Empty 44-byte WAV / no speech detected on Ubuntu:** `arecord` without `-D pulse` can fail to capture from PipeWire's default source, and `arecord -D pulse` may terminate early when launched from a GNOME shortcut. This repo uses **`pw-record`** (native PipeWire), which captures reliably.
- **Mic icon stuck on / rapid start-stop loops:** Holding down `Page Down` triggers X11 key-repeat (~30 events/sec), spawning dozens of `pw-record` processes. The script includes a **400ms debounce** (`last_toggle.ms`) so rapid repeats are ignored. Just **tap once** to start and **tap once** to stop.
- **Clean up stuck recorders if needed:**
  ```bash
  killall -q pw-record arecord aplay
  ```
- **Inspect logs:** Every start, stop, WAV byte size, and transcript is logged to `/tmp/tinyasr-dictate/debug.log`.

---

## License

- This repository (scripts, installer, CLI wrapper, docs): **MIT**
- [TinyASR models](https://huggingface.co/TelegramMessenger/TinyASR) & [`dkaraush/tinyasr`](https://github.com/dkaraush/tinyasr): **Apache 2.0**
