#!/usr/bin/env bash
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MODEL_DIR="$HOME/.local/share/tinyasr/models"
BIN_DIR="$HOME/.local/bin"
BUILD_DIR="$HOME/.cache/tinyasr-build"
HF_BASE="https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models"

mkdir -p "$MODEL_DIR" "$BIN_DIR" "$BUILD_DIR/src" "$BUILD_DIR/include"

echo "[1/4] Downloading TinyASR models (Arabic, English, Silero VAD)..."
for file in ar.tzf.gz en-es-it-pt.tzf.gz silero_vad.onnx.gz; do
  target="$MODEL_DIR/${file%.gz}"
  if [[ ! -f "$target" ]]; then
    echo "  -> $file"
    curl -fSL "$HF_BASE/$file" -o "$MODEL_DIR/$file"
    gunzip -f "$MODEL_DIR/$file"
  else
    echo "  -> $target already exists, skipping"
  fi
done

echo "[2/4] Fetching pure-Rust source from dkaraush/tinyasr (without bundled models)..."
curl -fsSL "https://raw.githubusercontent.com/dkaraush/tinyasr/main/Cargo.toml" -o "$BUILD_DIR/Cargo.toml"
python3 - "$BUILD_DIR" <<'PY'
import json, pathlib, sys, urllib.request

base_api = "https://api.github.com/repos/dkaraush/tinyasr/contents"
dest = pathlib.Path(sys.argv[1])

def fetch_dir(rel):
    req = urllib.request.Request(f"{base_api}/{rel}", headers={"User-Agent": "tinyasr-dictate"})
    for it in json.loads(urllib.request.urlopen(req).read()):
        if it["type"] == "file":
            p = dest / it["path"]
            p.parent.mkdir(parents=True, exist_ok=True)
            urllib.request.urlretrieve(it["download_url"], p)
        elif it["type"] == "dir":
            fetch_dir(it["path"])

fetch_dir("src")
fetch_dir("include")
PY
cp "$REPO_DIR/cli/main.rs" "$BUILD_DIR/src/main.rs"

echo "[3/4] Building tinyasr CLI..."
(cd "$BUILD_DIR" && cargo build --release --bin tinyasr)
cp "$BUILD_DIR/target/release/tinyasr" "$BIN_DIR/tinyasr"
cp "$REPO_DIR/linux/tinyasr-dictate.sh" "$BIN_DIR/tinyasr-dictate.sh"
chmod +x "$BIN_DIR/tinyasr" "$BIN_DIR/tinyasr-dictate.sh"

echo "[4/4] Registering GNOME shortcuts (Page Down = AR, Shift+Page Down = EN)..."
if command -v gsettings >/dev/null 2>&1; then
  python3 - "$BIN_DIR/tinyasr-dictate.sh" <<'PY'
import ast, subprocess, sys

script = sys.argv[1]
base = "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings"
cur = ast.literal_eval(subprocess.check_output(
    ["gsettings", "get", "org.gnome.settings-daemon.plugins.media-keys", "custom-keybindings"],
    text=True
).strip())

entries = [
    (f"{base}/tinyasr-ar/", "TinyASR Arabic Dictation", f"{script} ar", "Page_Down"),
    (f"{base}/tinyasr-en/", "TinyASR English Dictation", f"{script} en", "<Shift>Page_Down"),
]
for path, name, cmd, binding in entries:
    if path not in cur:
        cur.append(path)
    schema = f"org.gnome.settings-daemon.plugins.media-keys.custom-keybinding:{path}"
    subprocess.check_call(["gsettings", "set", schema, "name", name])
    subprocess.check_call(["gsettings", "set", schema, "command", cmd])
    subprocess.check_call(["gsettings", "set", schema, "binding", binding])

subprocess.check_call(["gsettings", "set", "org.gnome.settings-daemon.plugins.media-keys", "custom-keybindings", str(cur)])
PY
fi

echo "Done! Tap Page Down to dictate Arabic, or Shift+Page Down for English."
