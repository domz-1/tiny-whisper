# Tiny Whisper Live Captions & Translation — GNOME Shell Extension

Free, local live captions for GNOME Shell 45/46/47, powered by TinyASR. Captions appear in a sleek translucent pill at the bottom center of your primary monitor. Optional translation uses the free `translate.googleapis.com` endpoint and falls back to the original text when offline.

## Requirements

- GNOME Shell 45, 46, or 47 (Wayland or X11)
- PipeWire (`pw-record` from `pipewire-bin`)
- `python3` (only needed for translation)
- TinyASR CLI and models installed via the repository's `linux/install.sh` (`~/.local/bin/tinyasr`, `~/.local/share/tinyasr/models/`)

## Install

From the repository root:

```bash
chmod +x extension/install.sh extension/captions-worker.sh
./extension/install.sh
```

Then enable it:

```bash
gnome-extensions enable tiny-whisper-captions@domz-1.github.io
```

On Wayland you may need to log out and back in after installing or updating the extension. On X11 press `Alt+F2`, type `r`, and press Enter.

## Usage

Click **Tiny Whisper Captions** in the top bar. The menu provides:

- **Toggle Live Captions** — start/stop the background worker and caption pill
- **Toggle Translation** — translate captions from the source language to the target language
- **Capture Source** — **Microphone** (default mic) or **System Audio** (default sink monitor)
- **Open Preferences** — source/target language, capture mode, font size

You can also open preferences directly:

```bash
gnome-extensions prefs tiny-whisper-captions@domz-1.github.io
```

## How it works

- `captions-worker.sh` records 3-second 16 kHz mono WAV chunks with `pw-record`.
- Each chunk is transcribed offline with `~/.local/bin/tinyasr` using the matching `.tzf` model and `silero_vad.onnx`.
- If translation is enabled, the text is translated via `translate.googleapis.com/translate_a/single?client=gtx` with safe URL encoding.
- The latest caption is written atomically to `/tmp/tinyasr-captions/current.txt`; the extension polls it every 350 ms.

## Troubleshooting

- **No captions:** verify `~/.local/bin/tinyasr` and the models exist (`./linux/install.sh`), and check `/tmp/tinyasr-captions/worker.log`.
- **System audio silent:** ensure PipeWire PulseAudio compatibility tools (`pactl`) or `wpctl` are available so the default sink monitor can be resolved.
- **Stuck recorder:** `pkill -f 'pw-record.*tinyasr-captions'`
- **Extension not listed:** confirm the schema compiled: `glib-compile-schemas ~/.local/share/gnome-shell/extensions/tiny-whisper-captions@domz-1.github.io/schemas`, then restart the shell.
