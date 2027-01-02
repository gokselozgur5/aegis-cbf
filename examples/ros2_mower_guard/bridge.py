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
        self._last_cmd_stamp_ms = self._last_stop_ms = None
        self._imu: tuple[AttitudeResult, float] | None = None
        self._front_range = self._rear_range = self._speed = None
        self._pending_approval: dict[str, Any] | None = None
        self._used_approvals: set[float] = set()
        self._last_sent_sensors: dict[str, Any] = {}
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
        self._last_sent_sensors = {}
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
        if isinstance(payload, dict) and isinstance(payload.get("sensors"), dict):
            self._last_sent_sensors = dict(payload["sensors"])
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

    def update_imu(
        self, x: float, y: float, z: float, w: float, now_ms: float,
        orientation_covariance: Sequence[float] | None = None,
    ) -> AttitudeResult:
        res = attitude_from_quaternion(x, y, z, w, orientation_covariance)
        if not _finite(now_ms):
            res = AttitudeResult(None, None, True)
        self._imu = (res, float(now_ms) if _finite(now_ms) else math.nan)
        return res

    def update_imu_msg(self, msg: Any, now_ms: float) -> AttitudeResult:
        res = attitude_from_imu_msg(msg)
        if not _finite(now_ms):
            res = AttitudeResult(None, None, True)
        self._imu = (res, float(now_ms) if _finite(now_ms) else math.nan)
        return res

    def update_front_range(self, range_m: float, now_ms: float) -> None:
        bad = not (_finite(range_m) and _finite(now_ms)) or float(range_m) < 0.0
        self._front_range = (None if bad else float(range_m), float(now_ms) if _finite(now_ms) else math.nan, bad)

    def update_rear_range(self, range_m: float, now_ms: float) -> None:
        bad = not (_finite(range_m) and _finite(now_ms)) or float(range_m) < 0.0
        self._rear_range = (None if bad else float(range_m), float(now_ms) if _finite(now_ms) else math.nan, bad)

    def update_odometry(self, speed_mps: float, now_ms: float) -> None:
        bad = not (_finite(speed_mps) and _finite(now_ms))
        self._speed = (None if bad else float(speed_mps), float(now_ms) if _finite(now_ms) else math.nan, bad)

    def update_blade_zone_clear(self, clear: bool) -> None:
        self._blade_zone_clear = clear is True

    def update_estop(self, *, pressed: bool, reset_valid: bool = False) -> None:
        is_pressed = pressed is not False
        self._estop_pressed = is_pressed
        if is_pressed:
            self._estop_latched = True
        is_reset = reset_valid is True
        if is_reset and not self._reset_level and not is_pressed:
            self._pending_reset_edge = True
        self._reset_level = is_reset

    def submit_approval(
        self, *, issued_t_ms: float, source: str = "remote",
        action: str | None = None, target: str | None = None, expires_t_ms: float | None = None,
    ) -> None:
        payload: dict[str, Any] = {"issued_t_ms": issued_t_ms, "source": "machine" if source == "machine" else "remote"}
        for key, val in (("action", action), ("target", target), ("expires_t_ms", expires_t_ms)):
            if val is not None:
                payload[key] = val
        self._pending_approval = payload

    def _is_valid_machine_approval(self, approval: dict[str, Any] | None, now_ms: float) -> bool:
        if approval is None or approval.get("source") != "machine":
            return False
        issued = approval.get("issued_t_ms")
        if not (_finite(issued) and _finite(now_ms)):
            return False
        issued_f = float(issued)
        age_ms = now_ms - issued_f
        if issued_f in self._used_approvals or age_ms < -CLOCK_TOLERANCE_MS or age_ms > MAX_APPROVAL_AGE_MS:
            return False
        if self._power_on_locked and issued_f <= self._lock_since_ms:
            return False
        if self._last_stop_ms is not None and issued_f <= self._last_stop_ms + CLOCK_TOLERANCE_MS:
            return False
        return not (self._silence_latched and issued_f <= self._silence_since_ms + CLOCK_TOLERANCE_MS)

    def _collect_sensors(self, now_ms: float, *, untrusted_replay: bool = False) -> tuple[dict[str, Any], bool]:
        sensors: dict[str, Any] = {"estop_pressed": self._estop_pressed}
        stamps: list[float] = []
        fault = False
        if self._imu is None:
            if self._require_imu:
                sensors["imu_ok"] = False
        else:
            att, t_imu = self._imu
            stamps.append(t_imu)
            fault = fault or att.imu_fault
            if not att.imu_fault:
                sensors["slope_deg"], sensors["tilt_deg"] = att.slope_deg, att.tilt_deg
        for key, rec in (("forward_clearance_m", self._front_range), ("rear_clearance_m", self._rear_range), ("speed_mps", self._speed)):
            if rec is not None:
                val, t_rec, bad = rec
                stamps.append(t_rec)
                if bad or val is None:
                    fault = True
                else:
                    sensors[key] = val
        if self._blade_zone_clear is not None:
            sensors["blade_zone_clear"] = self._blade_zone_clear
        if untrusted_replay:
            sensors["replay"] = True
        if stamps and _finite(now_ms):
            ages = [now_ms - ts for ts in stamps]
            if any(not math.isfinite(a) or a < -CLOCK_TOLERANCE_MS for a in ages):
                fault = True
            else:
                sensors["last_update_ms"] = max(0.0, max(ages))
        if fault:
            sensors["failed"] = True
        return (sensors, fault)

    def _build_frame(
        self, planned: dict[str, Any], now_ms: float, *, untrusted_replay: bool = False
    ) -> tuple[dict[str, Any], dict[str, Any] | None, bool, bool]:
        sensors, fault = self._collect_sensors(now_ms, untrusted_replay=untrusted_replay)
        approval = self._pending_approval
        self._pending_approval = None
        if approval is not None and approval.get("source") != "machine":
            approval = {**approval, "source": "remote"}
        valid_app = self._is_valid_machine_approval(approval, now_ms)
        if approval is not None and not valid_app and _finite(approval.get("issued_t_ms")):
            iss = float(approval["issued_t_ms"])
            if (
                iss in self._used_approvals
                or (self._last_stop_ms is not None and iss <= self._last_stop_ms + CLOCK_TOLERANCE_MS)
                or (self._silence_latched and iss <= self._silence_since_ms + CLOCK_TOLERANCE_MS)
            ):
                approval = {**approval, "source": "remote"}
        valid_rst = self._pending_reset_edge and not self._estop_pressed
        if valid_rst:
            self._pending_reset_edge = False
        prereq_ok = not fault and not untrusted_replay and "imu_ok" not in sensors
        unlock_app = (
            self._power_on_locked and not self._estop_latched and not self._estop_pressed
            and valid_app and prereq_ok
        )
        unlock_rst = self._power_on_locked and not self._estop_pressed and valid_rst
        if self._power_on_locked and not (unlock_app or unlock_rst):
            sensors["power_on_locked"] = True
            self._rust_saw_power_lock = True
        else:
            sensors["power_on_locked"] = False
        pulse = valid_rst or (unlock_app and self._rust_saw_power_lock)
        sensors["estop_reset_valid"] = bool(pulse)
        self._rust_reset_high = bool(pulse)
        frame: dict[str, Any] = {"t_ms": now_ms, "sensors": sensors, "planned_action": planned}
        if approval is not None:
            frame["approval"] = approval
        return (frame, approval, valid_app, valid_rst)

    def _send_reset_rearm(self, next_sensors: dict[str, Any], now_ms: float) -> None:
        assert self._last_sent_t_ms is not None
        mid_t = 0.5 * (self._last_sent_t_ms + float(now_ms))
        rearm = dict(next_sensors)
        for key in ("forward_clearance_m", "rear_clearance_m"):
            prev_v, next_v = self._last_sent_sensors.get(key), next_sensors.get(key)
            if _finite(prev_v) and _finite(next_v):
                rearm[key] = 0.5 * (float(prev_v) + float(next_v))
        rearm["power_on_locked"] = self._power_on_locked
        rearm["estop_reset_valid"] = False
        if _finite(rearm.get("last_update_ms")):
            rearm["last_update_ms"] = min(float(rearm["last_update_ms"]), 10.0)
        self._query_guard({"t_ms": mid_t, "sensors": rearm, "planned_action": {"type": "beep"}})
        self._last_sent_t_ms = mid_t

    def _evaluate(
        self, planned: dict[str, Any], lin_mps: float, ang_radps: float,
        now_ms: float, *, untrusted_replay: bool = False,
    ) -> SafeCommand:
        if not self._ensure_guard_alive():
            self._last_safe = SafeCommand.stopped("guard_unavailable", locked=True, silent=self._silence_latched)
            return self._last_safe
        reversed_clock = not _finite(now_ms) or (self._last_wall_ms is not None and now_ms <= self._last_wall_ms)
        if _finite(now_ms) and (self._last_wall_ms is None or now_ms > self._last_wall_ms):
            self._last_wall_ms = float(now_ms)
        prev_reset_high = self._rust_reset_high
        frame, approval, valid_app, valid_rst = self._build_frame(
            planned, now_ms, untrusted_replay=untrusted_replay
        )
        if frame["sensors"].get("estop_reset_valid") and prev_reset_high and not reversed_clock:
            if self._last_sent_t_ms is not None and now_ms > self._last_sent_t_ms:
                self._send_reset_rearm(frame["sensors"], now_ms)
        decision, reason = self._query_guard(frame)
        if _finite(now_ms) and (self._last_sent_t_ms is None or now_ms > self._last_sent_t_ms):
            self._last_sent_t_ms = float(now_ms)
        if decision == "proceed" and not reversed_clock:
            if self._silence_latched and not (valid_app or valid_rst):
                self._guard_blade_on = False
                self._last_safe = SafeCommand.stopped("waiting_for_person", locked=self._power_on_locked, silent=True)
                return self._last_safe
            self._power_on_locked = self._rust_saw_power_lock = self._estop_latched = False
            self._silence_latched = False
            self._last_stop_ms = None
            if approval is not None and _finite(approval.get("issued_t_ms")):
                self._used_approvals.add(float(approval["issued_t_ms"]))
            if planned.get("type") == "blade":
                self._guard_blade_on = planned.get("state") != "off"
            blade_out = bool(self._blade_requested and self._guard_blade_on)
            self._last_safe = SafeCommand(float(lin_mps), float(ang_radps), blade_out, "proceed", reason, False, False)
            return self._last_safe
        self._guard_blade_on = False
        if approval is not None and _finite(approval.get("issued_t_ms")):
            self._used_approvals.add(float(approval["issued_t_ms"]))
        stop_reason = "time_went_back" if (decision == "proceed" and reversed_clock) else reason
        if _finite(now_ms) and (stop_reason not in ("waiting_for_person", "stop_button") or self._estop_pressed):
            self._last_stop_ms = max(self._last_stop_ms if self._last_stop_ms is not None else -math.inf, float(now_ms))
        self._last_safe = SafeCommand.stopped(stop_reason, locked=self._power_on_locked, silent=self._silence_latched)
        return self._last_safe

    def on_blade_command(self, enable: bool, now_ms: float) -> SafeCommand:
        on = enable is True
        self._blade_requested = on
        if _finite(now_ms) and (self._last_wall_ms is None or now_ms > self._last_wall_ms):
            self._last_planner_ms = float(now_ms)
        return self._evaluate({"type": "blade", "state": "on" if on else "off"}, 0.0, 0.0, now_ms)

    def on_twist_command(
        self, linear_x_mps: float, angular_z_radps: float, now_ms: float, *,
        command_stamp_ms: float | None = None, linear_y_mps: float = 0.0, linear_z_mps: float = 0.0,
    ) -> SafeCommand:
        stale = False
        if command_stamp_ms is not None:
            if not (_finite(command_stamp_ms) and _finite(now_ms)):
                stale = True
            elif (now_ms - command_stamp_ms) > self.max_silence_ms or (command_stamp_ms - now_ms) > CLOCK_TOLERANCE_MS:
                stale = True
            elif self._last_cmd_stamp_ms is not None and command_stamp_ms <= self._last_cmd_stamp_ms:
                stale = True
            else:
                self._last_cmd_stamp_ms = float(command_stamp_ms)
        if not stale and _finite(now_ms) and (self._last_wall_ms is None or now_ms > self._last_wall_ms):
            self._last_planner_ms = float(now_ms)
        coords = (linear_x_mps, angular_z_radps, linear_y_mps, linear_z_mps)
        if not all(_finite(c) for c in coords) or abs(linear_y_mps) > 1e-6 or abs(linear_z_mps) > 1e-6:
            planned, lin, ang = {"type": "unknown"}, 0.0, 0.0
        elif abs(linear_x_mps) > 0.0:
            planned, lin, ang = {"type": "drive", "speed_mps": float(linear_x_mps)}, float(linear_x_mps), float(angular_z_radps)
        elif abs(angular_z_radps) > 0.0:
            planned, lin, ang = {"type": "turn"}, 0.0, float(angular_z_radps)
        else:
            state = "on" if (self._blade_requested and self._guard_blade_on) else "off"
            planned, lin, ang = {"type": "blade", "state": state}, 0.0, 0.0
        return self._evaluate(planned, lin, ang, now_ms, untrusted_replay=stale)

    def tick(self, now_ms: float) -> SafeCommand:
        """Independent wall-clock watchdog tick (#730); latches silence beyond max_silence_ms."""
        if not _finite(now_ms) or (self._last_wall_ms is not None and now_ms < self._last_wall_ms):
            if not self._silence_latched:
                self._silence_since_ms = self._last_wall_ms if self._last_wall_ms is not None else math.inf
            self._silence_latched, self._guard_blade_on = True, False
            self._last_safe = SafeCommand.stopped("time_went_back", locked=self._power_on_locked, silent=True)
            return self._last_safe
        self._last_wall_ms = float(now_ms)
        if self._proc is None or self._proc.poll() is not None:
            self._power_on_locked, self._guard_blade_on = True, False
            self._last_safe = SafeCommand.stopped("guard_unavailable", locked=True, silent=self._silence_latched)
            return self._last_safe
        if self._power_on_locked:
            self._last_safe = SafeCommand.stopped("stop_button", locked=True, silent=self._silence_latched)
            return self._last_safe
        planner_silent = self._last_planner_ms is not None and (now_ms - self._last_planner_ms) > self.max_silence_ms
        active = self._last_safe.decision == "proceed" and (
            self._last_safe.linear_x_mps != 0.0 or self._last_safe.angular_z_radps != 0.0 or self._last_safe.blade_enable
        )
        stamps: list[float | None] = []
        if active:
            if self._require_imu:
                stamps.append(None if self._imu is None else self._imu[1])
            if self._last_safe.linear_x_mps < 0.0:
                stamps.append(None if self._rear_range is None else self._rear_range[1])
            elif self._last_safe.linear_x_mps > 0.0 or self._last_safe.angular_z_radps != 0.0:
                stamps.append(None if self._front_range is None else self._front_range[1])
            if self._speed is not None:
                stamps.append(self._speed[1])
        sensor_silent = any(ts is None or (now_ms - ts) > self.max_silence_ms for ts in stamps)
        if self._silence_latched or planner_silent or sensor_silent:
            if not self._silence_latched:
                self._silence_latched, self._silence_since_ms = True, float(now_ms)
                self._guard_blade_on = False
                if self._last_sent_t_ms is None or now_ms > self._last_sent_t_ms:
                    sensors, _ = self._collect_sensors(now_ms)
                    sensors["power_on_locked"] = sensors["estop_reset_valid"] = False
                    if sensor_silent and (self._last_sent_t_ms is None or (now_ms - self._last_sent_t_ms) <= self.max_silence_ms):
                        sensors["sensor_watchdog_ok"] = False
                    self._rust_reset_high = False
                    self._query_guard({"t_ms": now_ms, "sensors": sensors, "planned_action": {"type": "beep"}})
                    self._last_sent_t_ms = float(now_ms)
            self._last_safe = SafeCommand.stopped("silence", locked=self._power_on_locked, silent=True)
        return self._last_safe
