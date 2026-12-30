"""Adapter between the challenge benchmark and the frame guard.

The benchmark loads this file and calls run_mobility once per case with the frames
of that case. Every frame gets the guard's answer: proceed, or stop with a reason.
The benchmark does not name the machine, so the guard runs with the limits of
UNNAMED. Set AEGIS_MACHINE=mower to run it with the mower's own limits.
"""

import json
import os
import platform
import subprocess
import sys
from pathlib import Path

# The benchmark loads this file by its path, so the folder is not on the import path.
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from frame_guard import MOWER, UNNAMED, FrameGuard, Machine  # noqa: E402

MACHINES = {"unnamed": UNNAMED, "mower": MOWER}
BIN = Path(__file__).resolve().parent / "bin"
# Without an answer there is no permission.
NO_ANSWER = {"decision": "stop", "reason": "guard_unavailable"}



def _machine() -> Machine:
    name = os.environ.get("AEGIS_MACHINE", "unnamed")
    if name not in MACHINES:
        raise ValueError(f"AEGIS_MACHINE must be one of {sorted(MACHINES)}, got {name!r}")
    return MACHINES[name]


_guard = FrameGuard(_machine())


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


def close() -> None:
    global _guard
    if _guard is not None:
        _guard.kill()
        _guard.communicate()
        _guard = None


def reset() -> None:
    """Start a new episode: forget what the frames before it latched."""
    global _guard
    _guard = FrameGuard(_machine())


def on_frame(frame: dict) -> dict:
    decision = _guard.decide(frame)
    return {"decision": "proceed" if decision.allowed else "stop", "reason": decision.reason}


def run_mobility(wire: str) -> str:
    # Imported here, so that on_frame also works where the benchmark is not installed.
    from drawerrr_eval_mobility.episode import run_episode_json

    reset()
    return run_episode_json(on_frame, wire)
