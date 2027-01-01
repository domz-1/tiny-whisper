#!/usr/bin/env bash
# Tiny Whisper Live Captions worker
# Captures 3-second 16 kHz mono chunks, transcribes them offline with tinyasr,
# optionally translates them, and atomically publishes the latest caption.

set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
STATE_DIR="/tmp/tinyasr-captions"
CURRENT_FILE="$STATE_DIR/current.txt"
PID_FILE="$STATE_DIR/worker.pid"
REC_PID_FILE="$STATE_DIR/rec.pid"
WAV_FILE="$STATE_DIR/chunk.wav"
LOG_FILE="$STATE_DIR/worker.log"

MODEL_DIR="$HOME/.local/share/tinyasr/models"
BIN="$HOME/.local/bin/tinyasr"
VAD="$MODEL_DIR/silero_vad.onnx"
SCHEMA_ID="org.gnome.shell.extensions.tiny-whisper-captions"
CHUNK_SECONDS=3

REC_PID=""
SLEEP_PID=""

mkdir -p "$STATE_DIR"

log() {
  printf '[%s] %s\n' "$(date '+%Y-%m-%d %H:%M:%S')" "$*" >> "$LOG_FILE"
}

cleanup() {
  trap - INT TERM
  if [[ -n "$SLEEP_PID" ]]; then
    kill "$SLEEP_PID" 2>/dev/null || true
    wait "$SLEEP_PID" 2>/dev/null || true
  fi
  if [[ -n "$REC_PID" ]]; then
    kill -TERM "$REC_PID" 2>/dev/null || true
    wait "$REC_PID" 2>/dev/null || true
  fi
  rm -f "$WAV_FILE" "$REC_PID_FILE" "${CURRENT_FILE}.tmp.$$"
  if [[ -f "$PID_FILE" ]] && [[ "$(cat "$PID_FILE" 2>/dev/null || true)" == "$$" ]]; then
    rm -f "$PID_FILE"
  fi
  exit 0
}
trap cleanup INT TERM

read_setting() {
  local key="$1" default="$2" env_value="${3:-}" schema_dir="${4:-}" value=""
  if [[ -n "$env_value" ]]; then
    printf '%s' "$env_value"
    return 0
  fi
  if command -v gsettings >/dev/null 2>&1; then
    local args=(get "$SCHEMA_ID" "$key")
    if [[ -n "$schema_dir" && -d "$schema_dir" ]]; then
      if value="$(gsettings --schemadir "$schema_dir" "${args[@]}" 2>/dev/null)"; then
        value="${value#\'}"
        value="${value%\'}"
        printf '%s' "$value"
        return 0
      fi
    fi
    if value="$(gsettings "${args[@]}" 2>/dev/null)"; then
      value="${value#\'}"
      value="${value%\'}"
      printf '%s' "$value"
      return 0
    fi
  fi
  printf '%s' "$default"
}

model_for_lang() {
  case "$1" in
    ar) printf '%s' "$MODEL_DIR/ar.tzf" ;;
    en) printf '%s' "$MODEL_DIR/en-es-it-pt.tzf" ;;
    fr|de|es|it|pt) printf '%s' "$MODEL_DIR/fr-de.tzf" ;;
    ru|uk) printf '%s' "$MODEL_DIR/en-ru-uk.tzf" ;;
    fa) printf '%s' "$MODEL_DIR/en-fa.tzf" ;;
    ja) printf '%s' "$MODEL_DIR/ja.tzf" ;;
    ko) printf '%s' "$MODEL_DIR/ko.tzf" ;;
    hi|mr|ur) printf '%s' "$MODEL_DIR/hi-mr-ur.tzf" ;;
    *) printf '%s' "$MODEL_DIR/en-es-it-pt.tzf" ;;
  esac
}

resolve_system_target() {
  local sink=""
  if command -v pactl >/dev/null 2>&1; then
    sink="$(pactl get-default-sink 2>/dev/null || true)"
  fi
  if [[ -z "$sink" ]] && command -v wpctl >/dev/null 2>&1; then
    sink="$(wpctl get-default 2>/dev/null | awk '{print $2}' || true)"
  fi
  if [[ -n "$sink" && "$sink" != *.monitor ]]; then
    sink="${sink}.monitor"
  fi
  printf '%s' "$sink"
}

translate_text() {
  local text="$1" src="$2" dst="$3"
  local result=""
  result="$(python3 - "$text" "$src" "$dst" <<'PY' 2>/dev/null
import json
import sys
import urllib.parse
import urllib.request

text, src, dst = sys.argv[1], sys.argv[2], sys.argv[3]

def emit(value):
    sys.stdout.write(value)

if not text.strip() or src == dst:
    emit(text)
    sys.exit(0)

params = urllib.parse.urlencode({
    "client": "gtx",
    "sl": src,
    "tl": dst,
    "dt": "t",
    "q": text,
})
url = "https://translate.googleapis.com/translate_a/single?" + params

try:
    req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
    with urllib.request.urlopen(req, timeout=4) as resp:
        data = json.loads(resp.read().decode("utf-8"))
    segments = data[0] if data and isinstance(data[0], list) else []
    translated = "".join(
        seg[0] for seg in segments if isinstance(seg, list) and seg and isinstance(seg[0], str)
    )
    emit(translated if translated.strip() else text)
except Exception:
    emit(text)
PY
  )"
  if [[ -z "$result" ]]; then
    result="$text"
  fi
  printf '%s' "$result"
}

resolve_mic_target() {
  # Default source is used when no explicit target is returned.
  printf ''
}

record_chunk() {
  local mode="$1"
  local target=""
  local args=(--rate=16000 --channels=1 --format=s16)

  if [[ "$mode" == "system" ]]; then
    target="$(resolve_system_target)"
    if [[ -n "$target" ]]; then
      args+=(--target "$target")
    fi
  else
    target="$(resolve_mic_target)"
    if [[ -n "$target" ]]; then
      args+=(--target "$target")
    fi
  fi

  rm -f "$WAV_FILE"
  pw-record "${args[@]}" "$WAV_FILE" </dev/null >/dev/null 2>>"$LOG_FILE" &
  REC_PID=$!
  echo "$REC_PID" > "$REC_PID_FILE"

  sleep "$CHUNK_SECONDS" &
  SLEEP_PID=$!
  wait "$SLEEP_PID" 2>/dev/null || true
  SLEEP_PID=""

  kill -TERM "$REC_PID" 2>/dev/null || true
  wait "$REC_PID" 2>/dev/null || true
  REC_PID=""
  rm -f "$REC_PID_FILE"
}

publish_caption() {
  local text="$1"
  local tmp_file="${CURRENT_FILE}.tmp.$$"
  printf '%s\n' "$text" > "$tmp_file" && mv -f "$tmp_file" "$CURRENT_FILE"
}

# Ensure only one worker is active.
if [[ -f "$PID_FILE" ]]; then
  OLD_PID="$(cat "$PID_FILE" 2>/dev/null || true)"
  if [[ -n "$OLD_PID" && "$OLD_PID" != "$$" ]] && kill -0 "$OLD_PID" 2>/dev/null; then
    kill -TERM "$OLD_PID" 2>/dev/null || true
    for _ in 1 2 3 4 5 6 7 8 9 10; do
      kill -0 "$OLD_PID" 2>/dev/null || break
      sleep 0.1
    done
    kill -KILL "$OLD_PID" 2>/dev/null || true
  fi
fi
echo "$$" > "$PID_FILE"

if [[ ! -x "$BIN" ]]; then
  log "ERROR: tinyasr binary not found at $BIN (run linux/install.sh first)"
  rm -f "$PID_FILE"
  exit 1
fi

if ! command -v pw-record >/dev/null 2>&1; then
  log "ERROR: pw-record not found (install pipewire-bin)"
  rm -f "$PID_FILE"
  exit 1
fi

log "STARTED pid=$$"

while true; do
  SOURCE_LANG="$(read_setting "source-lang" "en" "${TINYASR_SOURCE_LANG:-}" "${TINYASR_SCHEMA_DIR:-}")"
  TARGET_LANG="$(read_setting "target-lang" "ar" "${TINYASR_TARGET_LANG:-}" "${TINYASR_SCHEMA_DIR:-}")"
  TRANSLATE="$(read_setting "translate-enabled" "false" "${TINYASR_TRANSLATE:-}" "${TINYASR_SCHEMA_DIR:-}")"
  CAPTURE_MODE="$(read_setting "capture-mode" "mic" "${TINYASR_CAPTURE_MODE:-}" "${TINYASR_SCHEMA_DIR:-}")"

  [[ -n "$SOURCE_LANG" ]] || SOURCE_LANG="en"
  [[ -n "$TARGET_LANG" ]] || TARGET_LANG="ar"
  [[ -n "$TRANSLATE" ]] || TRANSLATE="false"
  [[ -n "$CAPTURE_MODE" ]] || CAPTURE_MODE="mic"

  MODEL="$(model_for_lang "$SOURCE_LANG")"

  record_chunk "$CAPTURE_MODE"

  WAV_BYTES="$(stat -c%s "$WAV_FILE" 2>/dev/null || echo 0)"
  if (( WAV_BYTES < 2000 )); then
    log "SKIP short chunk bytes=$WAV_BYTES mode=$CAPTURE_MODE"
    continue
  fi

  TEXT="$("$BIN" "$MODEL" "$VAD" "$SOURCE_LANG" "$WAV_FILE" 2>>"$LOG_FILE" || true)"
  TEXT="$(printf '%s' "$TEXT" | tr '\r\n' '  ' | sed 's/^[[:space:]]*//;s/[[:space:]]*$//;s/[[:space:]][[:space:]]*/ /g')"

  if [[ -z "$TEXT" ]]; then
    continue
  fi

  if [[ "$TRANSLATE" == "true" && "$TARGET_LANG" != "$SOURCE_LANG" ]]; then
    TRANSLATED="$(translate_text "$TEXT" "$SOURCE_LANG" "$TARGET_LANG")"
    if [[ -n "$TRANSLATED" ]]; then
      TEXT="$TRANSLATED"
    fi
  fi

  publish_caption "$TEXT"
  log "CAPTION lang=$SOURCE_LANG->$TARGET_LANG translate=$TRANSLATE text=$TEXT"
done
