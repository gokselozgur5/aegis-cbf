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


def build_guard_command(
    guard_binary: str | None = None,
    machine: str = "mower",
    wet_brake_mps2: float | None = None,
    tested_slope_deg: float | None = None,
) -> list[str]:
    if machine not in MACHINES:
        raise ValueError(f"machine must be one of {MACHINES}, got {machine!r}")
    program = guard_binary or default_guard_binary()
    if wet_brake_mps2 is None and tested_slope_deg is None:
        return [program, machine]
    if machine != "mower" or wet_brake_mps2 is None or tested_slope_deg is None:
        raise ValueError("mower calibration requires both wet_brake_mps2 and tested_slope_deg")
    if not (_finite(wet_brake_mps2) and _finite(tested_slope_deg) and wet_brake_mps2 > 0 and tested_slope_deg > 0):
        raise ValueError("calibration limits must be finite positive numbers")
    return [program, "mower", f"wet_brake={wet_brake_mps2}", f"tested_slope={tested_slope_deg}"]


class MowerGuardBridge:
    """Stateful ROS 2 sensor assembler and watchdog driving the Rust aegis-guard binary."""

    def __init__(
        self, *, guard_binary: str | None = None, machine: str = "mower",
        wet_brake_mps2: float | None = None, tested_slope_deg: float | None = None,
        max_silence_ms: float = DEFAULT_MAX_SILENCE_MS, require_imu: bool = True,
    ) -> None:
        if not _finite(max_silence_ms) or max_silence_ms <= 0.0:
            raise ValueError("max_silence_ms must be a positive finite number")
        self._cmd = build_guard_command(guard_binary, machine, wet_brake_mps2, tested_slope_deg)
        self.max_silence_ms, self._require_imu = float(max_silence_ms), bool(require_imu)
        self._proc: subprocess.Popen[str] | None = None
        self._power_on_locked, self._lock_since_ms = True, -math.inf
        self._silence_latched, self._silence_since_ms = False, -math.inf
        self._estop_pressed, self._estop_latched = False, False
        self._reset_level, self._pending_reset_edge = False, False
        self._rust_saw_power_lock, self._rust_reset_high = False, False
        self._blade_requested, self._guard_blade_on = False, False
        self._blade_zone_clear: bool | None = None
        self._last_wall_ms = self._last_sent_t_ms = self._last_planner_ms = None
        self._last_cmd_stamp_ms: float | None = None
        self._imu: tuple[AttitudeResult, float] | None = None
        self._front_range = self._rear_range = self._speed = None
        self._pending_approval: dict[str, Any] | None = None
        self._used_approvals: set[float] = set()
        self._last_safe = SafeCommand.stopped("stop_button", locked=True)
        self.restart_guard()

    @property
    def power_on_locked(self) -> bool:
        return self._power_on_locked

    @property
    def silence_latched(self) -> bool:
        return self._silence_latched

    def __enter__(self) -> MowerGuardBridge:
        return self

    def __exit__(self, *_: object) -> None:
        self.close()

    def close(self) -> None:
        if self._proc is not None:
            self._proc.kill()
            self._proc.communicate()
            self._proc = None

    def restart_guard(self) -> None:
        """Start a fresh aegis-guard subprocess armed in power-on lock (#734)."""
        self.close()
        self._power_on_locked = True
        self._lock_since_ms = self._last_wall_ms if self._last_wall_ms is not None else -math.inf
        self._guard_blade_on = False
        self._rust_saw_power_lock = self._rust_reset_high = False
        self._last_sent_t_ms = None
        self._proc = subprocess.Popen(
            self._cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True
        )

    def _ensure_guard_alive(self) -> bool:
        if self._proc is not None and self._proc.poll() is None:
            return True
        try:
            self.restart_guard()
            return True
        except OSError:
            self._power_on_locked, self._guard_blade_on = True, False
            return False

    def _query_guard(self, payload: dict[str, Any] | str) -> tuple[str, str]:
        if self._proc is None or self._proc.stdin is None or self._proc.stdout is None:
            return ("stop", "guard_unavailable")
        try:
            line = payload if isinstance(payload, str) else json.dumps(payload, allow_nan=False)
        except (TypeError, ValueError, RecursionError):
            line = "unreadable"
        try:
            self._proc.stdin.write(line + "\n")
            self._proc.stdin.flush()
            ans = json.loads(self._proc.stdout.readline())
            dec, reason = ans["decision"], str(ans["reason"])
            if dec in ("proceed", "stop"):
                return (dec, reason)
        except (OSError, ValueError, TypeError, KeyError, RecursionError):
            pass
        self.close()
        self._power_on_locked, self._guard_blade_on = True, False
        return ("stop", "guard_unavailable")
