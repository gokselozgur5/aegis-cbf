"""Thin ROS 2 Humble/Jazzy safety filter node wrapping MowerGuardBridge."""

from __future__ import annotations
import json
import sys
import time
from typing import Any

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


def _strict_json_object(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
    out: dict[str, Any] = {}
    for key, val in pairs:
        if key in out:
            raise ValueError(f"duplicate JSON key: {key}")
        out[key] = val
    return out


def apply_machine_approval_msg(bridge: MowerGuardBridge, msg: Any, now_ms: float) -> None:
    raw = getattr(msg, "data", msg)
    if isinstance(raw, bool):
        if raw:
            bridge.submit_approval(issued_t_ms=now_ms, source="machine")
        return
    if not isinstance(raw, str) or len(raw) > 4096:
        return
    text = raw.strip()
    if text == "reset":
        bridge.update_estop(pressed=bridge._estop_pressed, reset_valid=True)
        return
    if text.startswith("{"):
        try:
            obj = json.loads(text, object_pairs_hook=_strict_json_object)
        except (ValueError, TypeError, RecursionError):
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
        source = obj.get("source")
        bridge.submit_approval(
            issued_t_ms=issued, source="machine" if source == "machine" else "remote",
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

    @staticmethod
    def _now_ms() -> float:
        return time.monotonic() * 1000.0

    def _publish(self, safe: SafeCommand) -> None:
        twist, blade, dec = Twist(), Bool(), String()
        twist.linear.x, twist.angular.z = float(safe.linear_x_mps), float(safe.angular_z_radps)
        blade.data, dec.data = bool(safe.blade_enable), decision_to_json(safe)
        self._pub_cmd.publish(twist)
        self._pub_blade.publish(blade)
        self._pub_decision.publish(dec)

    def _on_imu(self, msg: Any) -> None:
        self.bridge.update_imu_msg(msg, self._now_ms())

    def _on_front_range(self, msg: Any) -> None:
        self.bridge.update_front_range(float(msg.range), self._now_ms())

    def _on_rear_range(self, msg: Any) -> None:
        self.bridge.update_rear_range(float(msg.range), self._now_ms())

    def _on_odom(self, msg: Any) -> None:
        self.bridge.update_odometry(float(msg.twist.twist.linear.x), self._now_ms())

    def _on_cmd_vel(self, msg: Any) -> None:
        safe = self.bridge.on_twist_command(
            float(msg.linear.x), float(msg.angular.z), self._now_ms(),
            linear_y_mps=float(msg.linear.y), linear_z_mps=float(msg.linear.z),
        )
        self._publish(safe)

    def _on_blade_cmd(self, msg: Any) -> None:
        self._publish(self.bridge.on_blade_command(bool(msg.data), self._now_ms()))

    def _on_estop(self, msg: Any) -> None:
        self.bridge.update_estop(pressed=bool(msg.data))

    def _on_approval(self, msg: Any) -> None:
        apply_machine_approval_msg(self.bridge, msg, self._now_ms())

    def _on_watchdog(self) -> None:
        self._publish(self.bridge.tick(self._now_ms()))

    def destroy_node(self) -> None:
        self.bridge.close()
        super().destroy_node()


def main(args: list[str] | None = None) -> int:
    if not RCLPY_AVAILABLE:
        print(MISSING_RCLPY_MSG, file=sys.stderr)
        return 1
    rclpy.init(args=args)
    node = MowerGuardNode()
    try:
        rclpy.spin(node)
    finally:
        node.destroy_node()
        rclpy.shutdown()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
