# Live Voice-Stop Bridge (`voice_stop`)

Zero-Python POSIX bridge connecting live speech-to-text (`whisper-stream` or any line-based STT stdout) to `aegis-guard`.

## Layered Architecture (`std` STT -> POSIX Filter -> `no_std` Safety Core)

1. **Upper STT Layer (`std`, macOS / Linux / Raspberry Pi / Jetson):** `whisper-stream` runs on the host CPU or GPU, captures microphone audio, and writes raw transcript lines to `stdout`.
2. **Hallucination Filter & Bridge (`examples/voice_stop/filter.sh`):** Pure POSIX `sh` and `awk` (zero Python) strips ANSI terminal escapes and Whisper non-speech tags (`[BLANK_AUDIO]`, `[Music]`, `(coughs)`, `*starts*`), discards near-miss hallucinations (`Star.`, `top.`), and emits a canonical JSON frame with monotonic `t_ms` and `sensors.voice_transcript = "stop"` only when a standalone `stop` word is detected. Filtering here prevents ambient STT noise from tripping `unknown_reading` on an active machine (see `docs/adr/0008-a-heard-stop.md`).
3. **Deterministic Safety Core (`crates/aegis-guard`):** The guard core remains `#![no_std]` (`--no-default-features`, `thumbv7em-none-eabihf`) with `#![forbid(unsafe_code)]` and zero audio or ML dependencies. Its thin CLI wrapper reads the JSON frame on `stdin`, emits `{"decision":"stop","reason":"voice_stop"}`, and holds the machine until a physical operator approval arrives.

## Verification

Run the offline filter unit tests (using real Apple M2 `whisper-stream` lines) and live prebuilt `aegis-guard` binary integration check:

```sh
./examples/voice_stop/test_filter.sh
```

## Live Microphone Quick Start (Apple Silicon Mac M2)

With `whisper-cpp` (`brew install whisper-cpp`) and `ggml-base.en.bin` downloaded:

```sh
whisper-stream -m "$HOME/.local/share/whisper/ggml-base.en.bin" --step 1000 --length 2000 2>/dev/null \
  | ./examples/voice_stop/filter.sh \
  | ./examples/mower_challenge/bin/aegis-guard-darwin-aarch64
```

Say `"Stop!"` into the microphone to observe `{"decision":"stop","reason":"voice_stop"}` while silence, coughs, and background noise stay quiet.

## Linux, Raspberry Pi, and Jetson Note

Swap the prebuilt guard binary for `./examples/mower_challenge/bin/aegis-guard-linux-aarch64` (Raspberry Pi / Jetson) or `aegis-guard-linux-x86_64` (or build from source with `cargo build --release -p aegis-guard`), pass `-c <capture_id>` to select the ALSA/SDL microphone in `whisper-stream`, and wrap custom buffered STT producers with `stdbuf -oL`.
