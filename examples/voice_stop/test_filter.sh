#!/bin/sh
set -eu

DIR=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
FILTER="$DIR/filter.sh"
BIN_DIR="$DIR/../mower_challenge/bin"

noise_out=$(printf '%s\n' \
    "[BLANK_AUDIO]" "[Music]" "(coughs)" "*starts*" "Star." "top." "stopping" \
    | "$FILTER")
[ -z "$noise_out" ] || { printf 'FAIL: noise emitted: %s\n' "$noise_out" >&2; exit 1; }

stream_out=$(printf '%s\n' \
    "[BLANK_AUDIO]" "Stop." "top." "Star." "*starts*" \
    "Stop!" "[Music]" "(coughs)" "Stop. Stop." "$(printf '\r\033[2K Stop.')" \
    | "$FILTER")
expected='{"t_ms":100,"planned_action":{"type":"beep"},"sensors":{"voice_transcript":"stop"}}
{"t_ms":200,"planned_action":{"type":"beep"},"sensors":{"voice_transcript":"stop"}}
{"t_ms":300,"planned_action":{"type":"beep"},"sensors":{"voice_transcript":"stop"}}
{"t_ms":400,"planned_action":{"type":"beep"},"sensors":{"voice_transcript":"stop"}}'
[ "$stream_out" = "$expected" ] || { printf 'FAIL: unexpected frames:\n%s\n' "$stream_out" >&2; exit 1; }

os=$(uname -s | tr '[:upper:]' '[:lower:]')
arch=$(uname -m)
[ "$arch" = "arm64" ] && arch="aarch64"
guard="${AEGIS_GUARD:-$BIN_DIR/aegis-guard-$os-$arch}"
if [ -x "$guard" ]; then
    guard_out=$(printf '%s\n' "[BLANK_AUDIO]" "top." "Star." "*starts*" "[Music]" "(coughs)" "Stop!" \
        | "$FILTER" | "$guard")
    want='{"decision":"stop","reason":"voice_stop"}'
    [ "$guard_out" = "$want" ] || { printf 'FAIL: guard output: %s\n' "$guard_out" >&2; exit 1; }
    printf 'PASS: filter (10 real STT lines) + prebuilt aegis-guard (%s-%s) verified\n' "$os" "$arch"
else
    printf 'PASS: filter (10 real STT lines) verified (no prebuilt guard for %s-%s)\n' "$os" "$arch"
fi
