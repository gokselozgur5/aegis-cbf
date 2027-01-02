# Virtual Runtime Launcher (`virtual_runtime`)

Single POSIX `sh` launcher (`run_virtual.sh`) that starts the live mower sandbox server, the real Rust `aegis-guard` binary, and an optional live voice-stop pipeline as one local system with zero extra Python dependencies.

## Quick Start

Start the live web sandbox and stateful Rust guard on the default address (`http://127.0.0.1:8080`):

```sh
./examples/virtual_runtime/run_virtual.sh
```

Override the bind address or port with flags or environment variables (`AEGIS_HOST`, `AEGIS_PORT`, `AEGIS_GUARD`):

```sh
./examples/virtual_runtime/run_virtual.sh --host 127.0.0.1 --port 9000
```

## Optional Live Voice-Stop Pipeline

Pass `--with-voice` to run `whisper-stream -> examples/voice_stop/filter.sh -> aegis-guard mower` alongside the sandbox server:

```sh
./examples/virtual_runtime/run_virtual.sh --with-voice
```

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `AEGIS_GUARD` | Prebuilt `examples/mower_challenge/bin/aegis-guard-<os>-<arch>` | Path to the Rust `aegis-guard` executable |
| `WHISPER_STREAM` | `whisper-stream` | Line-based speech-to-text binary |
| `WHISPER_MODEL` | `$HOME/.local/share/whisper/ggml-base.en.bin` | Whisper GGML model file |

Press `Ctrl+C` (`SIGINT`) or send `SIGTERM` to terminate the sandbox server, FIFO voice pipeline, and guard child processes cleanly without leaving orphan processes.

## CI and Offline Verification

Use `--dry-run` (or `--check`) to validate paths and binary resolution without binding a port or requiring a microphone:

```sh
./examples/virtual_runtime/run_virtual.sh --with-voice --dry-run
./examples/virtual_runtime/test_launcher.sh
```
