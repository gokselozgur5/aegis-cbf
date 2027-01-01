"""Deterministic ROS 2 sensor-to-JSON bridge, power-on lock, and 50 ms watchdog."""

from __future__ import annotations
from dataclasses import dataclass
import json
import math
import os
from pathlib import Path
import platform
import subprocess
from typing import Any, Sequence

from imu_math import AttitudeResult, _finite, attitude_from_imu_msg, attitude_from_quaternion

DEFAULT_MAX_SILENCE_MS = 300.0
MAX_APPROVAL_AGE_MS = 150.0
CLOCK_TOLERANCE_MS = 5.0
MACHINES = ("mower", "unnamed")
PREBUILT_BIN = Path(__file__).resolve().parents[1] / "mower_challenge" / "bin"


@dataclass(frozen=True)
class SafeCommand:
    linear_x_mps: float
    angular_z_radps: float
    blade_enable: bool
    decision: str
    reason: str
    power_on_locked: bool
    silence_latched: bool

    @classmethod
    def stopped(cls, reason: str, *, locked: bool = False, silent: bool = False) -> SafeCommand:
        return cls(0.0, 0.0, False, "stop", reason, locked, silent)


def default_guard_binary() -> str:
    named = os.environ.get("AEGIS_GUARD")
    if named:
        return named
    system, cpu = platform.system().lower(), platform.machine().lower()
    cpu = {"amd64": "x86_64", "arm64": "aarch64"}.get(cpu, cpu)
    suffix = ".exe" if system == "windows" else ""
    return str(PREBUILT_BIN / f"aegis-guard-{system}-{cpu}{suffix}")
