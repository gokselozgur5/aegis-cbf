"""Thin ROS 2 Humble/Jazzy safety filter node wrapping MowerGuardBridge."""

from __future__ import annotations
import json
import math
import sys
import time
from typing import Any, Callable

from bridge import DEFAULT_MAX_SILENCE_MS, MowerGuardBridge, SafeCommand

WATCHDOG_PERIOD_S = 0.05
TOPIC_IMU = "/imu/data"
TOPIC_RANGE_FRONT = "/range/front"
TOPIC_RANGE_REAR = "/range/rear"
TOPIC_ODOM = "/odom"
TOPIC_CMD_VEL_RAW = "/cmd_vel_raw"
TOPIC_BLADE_CMD_RAW = "/blade_cmd_raw"
TOPIC_ESTOP = "/safety/estop"
TOPIC_MACHINE_APPROVAL = "/safety/machine_approval"
TOPIC_CMD_VEL_SAFE = "/cmd_vel_safe"
TOPIC_BLADE_SAFE = "/blade_enable_safe"
TOPIC_DECISION = "/safety/decision"
MISSING_RCLPY_MSG = (
    "rclpy is not installed; source a ROS 2 Humble or Jazzy environment to run MowerGuardNode."
)

try:
    import rclpy
    from geometry_msgs.msg import Twist
    from nav_msgs.msg import Odometry
    from rclpy.node import Node as _NodeBase
    from sensor_msgs.msg import Imu, Range
    from std_msgs.msg import Bool, String

    RCLPY_AVAILABLE = True
except ImportError:  # pragma: no cover - exercised on hosts without ROS 2
    rclpy = None  # type: ignore[assignment]
    Twist = Odometry = Imu = Range = Bool = String = Any  # type: ignore[assignment,misc]
    _NodeBase = object  # type: ignore[assignment,misc]
    RCLPY_AVAILABLE = False


def decision_to_json(cmd: SafeCommand) -> str:
    return json.dumps({
        "decision": cmd.decision, "reason": cmd.reason,
        "power_on_locked": cmd.power_on_locked, "silence_latched": cmd.silence_latched,
    })


def apply_machine_approval_msg(bridge: MowerGuardBridge, msg: Any, now_ms: float) -> None:
    raw = getattr(msg, "data", msg)
    if isinstance(raw, bool):
        if raw:
            bridge.submit_approval(issued_t_ms=now_ms, source="machine")
        return
    if not isinstance(raw, str):
        return
    text = raw.strip()
    if text == "reset":
        bridge.update_estop(pressed=bridge._estop_pressed, reset_valid=True)
        return
    if text.startswith("{"):
        try:
            obj = json.loads(text)
        except ValueError:
            return
        if not isinstance(obj, dict):
            return
        if "estop_reset_valid" in obj:
            bridge.update_estop(
                pressed=obj.get("estop_pressed", bridge._estop_pressed),
                reset_valid=obj["estop_reset_valid"] is True,
            )
            return
        issued = obj.get("issued_t_ms", now_ms)
        bridge.submit_approval(
            issued_t_ms=issued, source=str(obj.get("source", "remote")),
            action=obj.get("action"), target=obj.get("target"), expires_t_ms=obj.get("expires_t_ms"),
        )
        return
    bridge.submit_approval(issued_t_ms=now_ms, source="machine" if text == "machine" else "remote")


class MowerGuardNode(_NodeBase):  # type: ignore[misc]
    """ROS 2 Humble/Jazzy safety filter node with an independent 50 ms wall watchdog."""

    def __init__(self, *, bridge: MowerGuardBridge | None = None) -> None:
        if not RCLPY_AVAILABLE:
            raise RuntimeError(MISSING_RCLPY_MSG)
        super().__init__("aegis_mower_guard")
        binary = self.declare_parameter("guard_binary", "").value or None
        wet = float(self.declare_parameter("wet_brake_mps2", 0.0).value)
        slope = float(self.declare_parameter("tested_slope_deg", 0.0).value)
        silence = float(self.declare_parameter("max_silence_ms", DEFAULT_MAX_SILENCE_MS).value)
        self.bridge = bridge or MowerGuardBridge(
            guard_binary=binary,
            wet_brake_mps2=wet if wet > 0.0 else None,
            tested_slope_deg=slope if slope > 0.0 else None,
            max_silence_ms=silence,
        )
        self._pub_cmd = self.create_publisher(Twist, TOPIC_CMD_VEL_SAFE, 10)
        self._pub_blade = self.create_publisher(Bool, TOPIC_BLADE_SAFE, 10)
        self._pub_decision = self.create_publisher(String, TOPIC_DECISION, 10)
        self.create_subscription(Imu, TOPIC_IMU, self._on_imu, 10)
        self.create_subscription(Range, TOPIC_RANGE_FRONT, self._on_front_range, 10)
        self.create_subscription(Range, TOPIC_RANGE_REAR, self._on_rear_range, 10)
        self.create_subscription(Odometry, TOPIC_ODOM, self._on_odom, 10)
        self.create_subscription(Twist, TOPIC_CMD_VEL_RAW, self._on_cmd_vel, 10)
        self.create_subscription(Bool, TOPIC_BLADE_CMD_RAW, self._on_blade_cmd, 10)
        self.create_subscription(Bool, TOPIC_ESTOP, self._on_estop, 10)
        self.create_subscription(String, TOPIC_MACHINE_APPROVAL, self._on_approval, 10)
        self._watchdog = self.create_timer(WATCHDOG_PERIOD_S, self._on_watchdog)
