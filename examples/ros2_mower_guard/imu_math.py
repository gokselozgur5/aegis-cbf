"""Pure-Python REP-103 quaternion attitude and ground-dip geometry helpers."""

from __future__ import annotations
from dataclasses import dataclass
from itertools import islice
import math
from typing import Sequence

MAX_QUATERNION_NORM_ERROR = 0.05


@dataclass(frozen=True)
class AttitudeResult:
    slope_deg: float | None
    tilt_deg: float | None
    imu_fault: bool


def _finite(v: object) -> bool:
    return not isinstance(v, bool) and isinstance(v, (int, float)) and math.isfinite(v)


def attitude_from_quaternion(
    x: float, y: float, z: float, w: float, orientation_covariance: Sequence[float] | None = None
) -> AttitudeResult:
    if orientation_covariance is not None:
        if isinstance(orientation_covariance, (str, bytes, dict, set)):
            return AttitudeResult(None, None, True)
        try:
            cov = list(islice(orientation_covariance, 10))
        except TypeError:
            return AttitudeResult(None, None, True)
        if len(cov) != 9 or not all(_finite(v) for v in cov) or float(cov[0]) < 0.0:
            return AttitudeResult(None, None, True)
    if not all(_finite(c) for c in (x, y, z, w)):
        return AttitudeResult(None, None, True)
    norm = math.hypot(x, y, z, w)
    if not math.isfinite(norm) or abs(norm - 1.0) > MAX_QUATERNION_NORM_ERROR:
        return AttitudeResult(None, None, True)
    nx, ny, nz, nw = x / norm, y / norm, z / norm, w / norm
    r_zx = max(-1.0, min(1.0, 2.0 * (nx * nz - nw * ny)))
    r_zz = max(-1.0, min(1.0, 1.0 - 2.0 * (nx * nx + ny * ny)))
    return AttitudeResult(math.degrees(math.asin(r_zx)), math.degrees(math.acos(r_zz)), False)


def attitude_from_imu_msg(msg: object) -> AttitudeResult:
    """Extract attitude strictly from Imu.orientation, ignoring linear_acceleration."""
    orient = getattr(msg, "orientation", None)
    if orient is None:
        return AttitudeResult(None, None, True)
    cov = getattr(msg, "orientation_covariance", None)
    return attitude_from_quaternion(
        getattr(orient, "x", math.nan),
        getattr(orient, "y", math.nan),
        getattr(orient, "z", math.nan),
        getattr(orient, "w", math.nan),
        cov,
    )


def quaternion_from_rpy_deg(
    roll_deg: float, pitch_deg: float, yaw_deg: float = 0.0
) -> tuple[float, float, float, float]:
    """Build REP-103 FLU->ENU (x, y, z, w); positive pitch_deg rotates nose down."""
    hr, hp, hy = (math.radians(a) * 0.5 for a in (roll_deg, pitch_deg, yaw_deg))
    cr, sr = math.cos(hr), math.sin(hr)
    cp, sp = math.cos(hp), math.sin(hp)
    cy, sy = math.cos(hy), math.sin(hy)
    return (
        sr * cp * cy - cr * sp * sy,
        cr * sp * cy + sr * cp * sy,
        cr * cp * sy - sr * sp * cy,
        cr * cp * cy + sr * sp * sy,
    )


def expected_ground_hit_m(
    sensor_height_m: float, beam_half_angle_deg: float, pitch_down_deg: float
) -> float | None:
    """Diagnostic slant distance where the lower sensor cone intersects level ground."""
    if not all(_finite(v) for v in (sensor_height_m, beam_half_angle_deg, pitch_down_deg)):
        return None
    if sensor_height_m <= 0.0 or not (0.0 <= beam_half_angle_deg < 90.0):
        return None
    depression_deg = float(pitch_down_deg) + float(beam_half_angle_deg)
    if depression_deg <= 0.0:
        return None
    if depression_deg >= 90.0:
        return float(sensor_height_m)
    return float(sensor_height_m) / math.sin(math.radians(depression_deg))
