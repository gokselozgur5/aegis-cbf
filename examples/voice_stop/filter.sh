#!/bin/sh
# POSIX line filter bridging std speech-to-text stdout to aegis-guard JSON frames.
# Strips terminal escapes and Whisper non-speech tags, emitting a canonical frame
# only when a standalone "stop" token is heard.
set -eu

STEP_MS="${AEGIS_VOICE_STEP_MS:-100}"

exec awk -v step_ms="$STEP_MS" '
BEGIN {
    if (step_ms + 0 <= 0) {
        step_ms = 100
    }
    t_ms = 0
}
{
    line = $0
    gsub(/\r/, " ", line)
    gsub(/\033\[[0-9;?]*[A-Za-z]/, " ", line)
    gsub(/\[[^][]*\]/, " ", line)
    gsub(/\([^()]*\)/, " ", line)
    gsub(/\*[^*]*\*/, " ", line)
    line = tolower(line)
    gsub(/[^a-z]+/, " ", line)
    n = split(line, words, " ")
    matched = 0
    for (i = 1; i <= n; i++) {
        if (words[i] == "stop") {
            matched = 1
            break
        }
    }
    if (matched) {
        t_ms += step_ms
        printf "{\"t_ms\":%d,\"planned_action\":{\"type\":\"beep\"},\"sensors\":{\"voice_transcript\":\"stop\"}}\n", t_ms
        fflush()
    }
}
'
