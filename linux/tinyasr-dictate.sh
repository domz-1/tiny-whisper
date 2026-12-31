#!/usr/bin/env bash
set -euo pipefail

STATE_DIR="/tmp/tinyasr-dictate"
PID_FILE="$STATE_DIR/rec.pid"
TS_FILE="$STATE_DIR/last_toggle.ms"
WAV_FILE="$STATE_DIR/audio.wav"
LOG_FILE="$STATE_DIR/debug.log"
MODEL_DIR="$HOME/.local/share/tinyasr/models"
BIN="$HOME/.local/bin/tinyasr"
VAD="$MODEL_DIR/silero_vad.onnx"
LANG_CODE="${1:-ar}"

if [[ "$LANG_CODE" == "en" ]]; then
  MODEL="$MODEL_DIR/en-es-it-pt.tzf"
else
  MODEL="$MODEL_DIR/ar.tzf"
fi

mkdir -p "$STATE_DIR"

# Debounce key-repeat (ignore triggers within 400ms of the previous toggle)
NOW_MS="$(date +%s%3N)"
if [[ -f "$TS_FILE" ]]; then
  LAST_MS="$(cat "$TS_FILE" 2>/dev/null || echo 0)"
  if (( NOW_MS - LAST_MS < 400 )); then
    exit 0
  fi
fi
echo "$NOW_MS" > "$TS_FILE"

if [[ -f "$PID_FILE" ]] && kill -0 "$(cat "$PID_FILE")" 2>/dev/null; then
  PID="$(cat "$PID_FILE")"
  kill -INT "$PID" 2>/dev/null || true
  wait "$PID" 2>/dev/null || true
  rm -f "$PID_FILE"

  WAV_BYTES="$(stat -c%s "$WAV_FILE" 2>/dev/null || echo 0)"
  echo "[$(date)] STOPPED pid=$PID wav_bytes=$WAV_BYTES" >> "$LOG_FILE"
  if (( WAV_BYTES < 2000 )); then
    notify-send -t 1500 "TinyASR" "Recording too short." || true
    exit 0
  fi

  notify-send -t 1500 "TinyASR" "Transcribing ($LANG_CODE)..." || true
  TEXT="$("$BIN" "$MODEL" "$VAD" "$LANG_CODE" "$WAV_FILE" 2>>"$LOG_FILE" || true)"
  TEXT="$(printf '%s' "$TEXT" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')"
  echo "[$(date)] TEXT='$TEXT'" >> "$LOG_FILE"

  if [[ -n "$TEXT" ]]; then
    printf '%s' "$TEXT" | xclip -selection clipboard
    sleep 0.1
    xdotool key --clearmodifiers ctrl+v
    notify-send -t 2500 "TinyASR ($LANG_CODE)" "$TEXT" || true
  else
    notify-send -t 2000 "TinyASR" "No speech detected." || true
  fi
else
  rm -f "$WAV_FILE" "$PID_FILE"
  pw-record --rate=16000 --channels=1 --format=s16 "$WAV_FILE" </dev/null >/dev/null 2>>"$LOG_FILE" &
  echo $! > "$PID_FILE"
  echo "[$(date)] STARTED pid=$! lang=$LANG_CODE" >> "$LOG_FILE"
  notify-send -t 2000 "TinyASR ($LANG_CODE)" "Listening... tap Page Down again to stop" || true
fi
