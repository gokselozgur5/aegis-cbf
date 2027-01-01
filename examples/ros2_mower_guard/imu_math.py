"""Pure-Python REP-103 quaternion attitude and ground-dip geometry helpers."""

from __future__ import annotations
from dataclasses import dataclass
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
    if orientation_covariance is not None and (
        len(orientation_covariance) == 0
        or not all(_finite(v) for v in orientation_covariance)
        or float(orientation_covariance[0]) < 0.0
    ):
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
