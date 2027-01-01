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
