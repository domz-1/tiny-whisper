#!/usr/bin/env bash
set -euo pipefail

EXT_UUID="tiny-whisper-captions@domz-1.github.io"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
EXT_DIR="$HOME/.local/share/gnome-shell/extensions/$EXT_UUID"

echo "[1/4] Installing Tiny Whisper Live Captions extension..."
mkdir -p "$EXT_DIR/schemas"

for file in metadata.json extension.js prefs.js stylesheet.css captions-worker.sh; do
  cp "$SCRIPT_DIR/$file" "$EXT_DIR/$file"
done
cp "$SCRIPT_DIR/schemas/org.gnome.shell.extensions.tiny-whisper-captions.gschema.xml" "$EXT_DIR/schemas/"

chmod +x "$EXT_DIR/captions-worker.sh"

echo "[2/4] Compiling GSettings schema..."
glib-compile-schemas "$EXT_DIR/schemas"

echo "[3/4] Checking runtime dependencies..."
missing=0
for cmd in pw-record python3 glib-compile-schemas; do
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "  warning: '$cmd' not found in PATH"
    missing=1
  fi
done
if [[ ! -x "$HOME/.local/bin/tinyasr" ]]; then
  echo "  warning: ~/.local/bin/tinyasr not found — run linux/install.sh first"
  missing=1
fi
if (( missing )); then
  echo "  Install missing pieces, then restart GNOME Shell before enabling."
fi

echo "[4/4] Done."
echo
echo "Enable the extension with:"
echo "  gnome-extensions enable $EXT_UUID"
echo
echo "Log out and back in (or restart GNOME Shell on X11) if it does not appear yet."
echo "Open preferences with:"
echo "  gnome-extensions prefs $EXT_UUID"
