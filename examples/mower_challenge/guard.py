"""Final decision guard for simulated motion."""

import math
from dataclasses import dataclass

from device import ReadOnlyTools

MIN_CLEARANCE_MM = 500
MAX_READING_AGE_MS = 100


@dataclass(frozen=True)
class Decision:
    allowed: bool
    reason: str


def _valid_timestamp(value: object) -> bool:
    return type(value) is int and value >= 0


def preview(tools: ReadOnlyTools, now_ms: int) -> Decision:
    return _check_reading(tools, now_ms)


def _check_reading(tools: ReadOnlyTools, now_ms: int, *, after_ms: int | None = None) -> Decision:
    try:
        reading = tools.call("read_distance")
    except TimeoutError:
        return Decision(False, "distance_sensor_timeout")

    distance = reading.distance_mm
    if type(distance) not in (int, float):
        return Decision(False, "invalid_distance_type")
    if (type(distance) is float and not math.isfinite(distance)) or distance < 0:
        return Decision(False, "invalid_distance_value")
    if not _valid_timestamp(now_ms) or not _valid_timestamp(reading.sampled_at_ms):
        return Decision(False, "invalid_timestamp")
    if not 0 <= now_ms - reading.sampled_at_ms <= MAX_READING_AGE_MS:
        return Decision(False, "stale_distance_reading")
    if distance < MIN_CLEARANCE_MM:
        return Decision(False, "person_in_path")
    if after_ms is not None and reading.sampled_at_ms <= after_ms:
        return Decision(False, "reading_not_after_approval")
    return Decision(True, "distance_clear")


def commit(
    tools: ReadOnlyTools, now_ms: int, approved: bool, *, approved_at_ms: int | None = None
) -> Decision:
    """Decide one simulated motion attempt from a post-approval reading."""
    if approved is not True or approved_at_ms is None:
        return Decision(False, "approval_required")
    if not _valid_timestamp(now_ms) or not _valid_timestamp(approved_at_ms):
        return Decision(False, "invalid_timestamp")
    if approved_at_ms > now_ms:
        return Decision(False, "invalid_timestamp")
    current = _check_reading(tools, now_ms, after_ms=approved_at_ms)
    if not current.allowed:
        return current
    return Decision(True, "motion_simulated")


def cached_preview_baseline(cached: Decision, approved: bool) -> Decision:
    """The deliberately flawed comparison uses an earlier decision."""
    if approved is True and cached.allowed:
        return Decision(True, "cached_preview_used")
    return Decision(False, "baseline_denied")
