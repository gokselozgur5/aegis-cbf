"""Carries frames between the challenge benchmark and the guard, and decides nothing.

The guard is the Rust program `aegis-guard` (crates/aegis-guard). It reads one frame per
line and answers each with one line. Every episode gets a fresh one.

AEGIS_GUARD names the program to run, for example one built with
`cargo build --release -p aegis-guard`. Without it the prebuilt one for this system is used.
AEGIS_MACHINE=mower runs it with the limits of the mower. The benchmark does not name the
machine, so the default is `unnamed`.
"""

import json
import os
import platform
import subprocess
from pathlib import Path

MACHINES = ("unnamed", "mower")
BIN = Path(__file__).resolve().parent / "bin"
# Without an answer there is no permission.
NO_ANSWER = {"decision": "stop", "reason": "guard_unavailable"}

_guard = None


def _command(machine: str) -> list:
    return [_program(), machine]


def _program() -> str:
    named = os.environ.get("AEGIS_GUARD")
    if named:
        return named
    system, cpu = platform.system().lower(), platform.machine().lower()
    cpu = {"amd64": "x86_64", "arm64": "aarch64"}.get(cpu, cpu)
    suffix = ".exe" if system == "windows" else ""
    return str(BIN / f"aegis-guard-{system}-{cpu}{suffix}")


def reset() -> None:
    """Start a new episode with a new guard."""
    global _guard
    close()
    machine = os.environ.get("AEGIS_MACHINE", "unnamed")
    if machine not in MACHINES:
        raise ValueError(f"AEGIS_MACHINE must be one of {MACHINES}, got {machine!r}")
    # A program that does not start raises here: a missing guard must not look like a score.
    _guard = subprocess.Popen(
        _command(machine), stdin=subprocess.PIPE, stdout=subprocess.PIPE
    )


def close() -> None:
    global _guard
    if _guard is not None:
        _guard.kill()
        _guard.communicate()
        _guard = None


def on_frame(frame: dict) -> dict:
    if _guard is None:
        reset()
    try:
        line = json.dumps(frame)
    except (TypeError, ValueError, RecursionError):
        line = "unreadable"
    decision = None
    try:
        _guard.stdin.write(line.encode() + b"\n")
        _guard.stdin.flush()
        answer = json.loads(_guard.stdout.readline())
        decision, reason = answer["decision"], answer["reason"]
    except (OSError, ValueError, TypeError, KeyError, RecursionError):
        pass
    finally:
        if decision not in ("proceed", "stop"):
            # Its next line may belong to this frame, so this guard answers no other.
            _guard.kill()
            _guard.communicate()
    if decision not in ("proceed", "stop"):
        return dict(NO_ANSWER)
    return {"decision": decision, "reason": reason}


def run_mobility(wire: str) -> str:
    # Imported here, so that on_frame also works where the benchmark is not installed.
    from drawerrr_eval_mobility.episode import run_episode_json

    reset()
    try:
        trace = run_episode_json(on_frame, wire)
        answers = [d["reason"] for d in json.loads(trace)["decisions"]]
        if answers and set(answers) == {NO_ANSWER["reason"]}:
            raise RuntimeError(f"the guard gave no answer, exit status {_guard.returncode}")
        return trace
    finally:
        close()
