import contextlib
import io
import math
from types import SimpleNamespace
import unittest

from bridge import MowerGuardBridge
from imu_math import (
    attitude_from_imu_msg,
    attitude_from_quaternion,
    expected_ground_hit_m,
    quaternion_from_rpy_deg,
)
import ros2_node


class ImuMathTests(unittest.TestCase):
    def test_level_quaternion_is_zero_slope_and_tilt(self) -> None:
        res = attitude_from_quaternion(0.0, 0.0, 0.0, 1.0)
        self.assertFalse(res.imu_fault)
        self.assertAlmostEqual(res.slope_deg or 0.0, 0.0, places=6)
        self.assertAlmostEqual(res.tilt_deg or 0.0, 0.0, places=6)

    def test_uphill_downhill_and_pure_lateral_roll_are_yaw_invariant(self) -> None:
        for yaw in (0.0, 90.0, -135.0):
            up = attitude_from_quaternion(*quaternion_from_rpy_deg(0.0, -10.0, yaw))
            down = attitude_from_quaternion(*quaternion_from_rpy_deg(0.0, 10.0, yaw))
            roll = attitude_from_quaternion(*quaternion_from_rpy_deg(22.0, 0.0, yaw))
            self.assertAlmostEqual(up.slope_deg or 0.0, 10.0, places=6)
            self.assertAlmostEqual(up.tilt_deg or 0.0, 10.0, places=6)
            self.assertAlmostEqual(down.slope_deg or 0.0, -10.0, places=6)
            self.assertAlmostEqual(down.tilt_deg or 0.0, 10.0, places=6)
            self.assertAlmostEqual(roll.slope_deg or 0.0, 0.0, places=6)
            self.assertAlmostEqual(roll.tilt_deg or 0.0, 22.0, places=6)

    def test_braking_deceleration_does_not_masquerade_as_downhill_slope(self) -> None:
        msg = SimpleNamespace(
            orientation=SimpleNamespace(x=0.0, y=0.0, z=0.0, w=1.0),
            orientation_covariance=[0.01] * 9,
            linear_acceleration=SimpleNamespace(x=-5.0, y=0.0, z=9.81),
        )
        res = attitude_from_imu_msg(msg)
        self.assertFalse(res.imu_fault)
        self.assertAlmostEqual(res.slope_deg or 0.0, 0.0, places=6)

    def test_invalid_quaternions_and_unknown_covariance_fail_closed(self) -> None:
        self.assertTrue(attitude_from_quaternion(0.0, 0.0, 0.0, 1.0, [-1.0] + [0.0] * 8).imu_fault)
        self.assertTrue(attitude_from_quaternion(0.0, 0.0, 0.0, 1.0, [0.0, 0.0]).imu_fault)
        self.assertTrue(attitude_from_quaternion(0.0, 0.0, 0.0, 1.0, 5).imu_fault)  # type: ignore[arg-type]
        self.assertTrue(attitude_from_quaternion(math.nan, 0.0, 0.0, 1.0).imu_fault)
        self.assertTrue(attitude_from_quaternion(0.0, 0.0, 0.0, 1.08).imu_fault)
        self.assertTrue(attitude_from_quaternion(0.0, 0.0, 0.0, 0.0).imu_fault)
        self.assertFalse(attitude_from_quaternion(0.0, 0.0, 0.0, 1.03).imu_fault)

    def test_nose_dip_ground_intersection_geometry(self) -> None:
        self.assertIsNone(expected_ground_hit_m(0.25, 10.0, -12.0))
        self.assertIsNone(expected_ground_hit_m(0.0, 10.0, 20.0))
        self.assertAlmostEqual(expected_ground_hit_m(0.25, 10.0, 20.0) or 0.0, 0.50, places=6)


def _feed_nominal(bridge: MowerGuardBridge, t_ms: float, *, pitch_deg: float = 0.0, roll_deg: float = 0.0) -> None:
    bridge.update_imu(*quaternion_from_rpy_deg(roll_deg, pitch_deg, 0.0), t_ms)
    bridge.update_front_range(3.0, t_ms)
    bridge.update_odometry(0.0, t_ms)
    bridge.update_blade_zone_clear(True)


class BridgeSafetyIntegrationTests(unittest.TestCase):
    def test_power_on_lock_rejects_remote_and_unlocks_at_machine(self) -> None:
        with MowerGuardBridge() as bridge:
            self.assertTrue(bridge.power_on_locked)
            _feed_nominal(bridge, 90.0)
            locked = bridge.on_twist_command(0.5, 0.0, 100.0)
            self.assertEqual((locked.decision, locked.reason, locked.linear_x_mps), ("stop", "stop_button", 0.0))
            _feed_nominal(bridge, 190.0)
            bridge.submit_approval(issued_t_ms=190.0, source="remote")
            remote = bridge.on_twist_command(0.5, 0.0, 200.0)
            self.assertEqual((remote.decision, bridge.power_on_locked), ("stop", True))
            _feed_nominal(bridge, 290.0)
            bridge.submit_approval(issued_t_ms=290.0, source="machine")
            clear = bridge.on_twist_command(0.5, 0.0, 300.0)
            self.assertEqual((clear.decision, clear.linear_x_mps, bridge.power_on_locked), ("proceed", 0.5, False))

    def test_stop_frame_approval_replay_and_clock_skew_are_rejected(self) -> None:
        with MowerGuardBridge() as bridge:
            _feed_nominal(bridge, 90.0)
            bridge.update_estop(pressed=False, reset_valid=True)
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 100.0).decision, "proceed")
            _feed_nominal(bridge, 190.0)
            bridge.update_front_range(0.2, 190.0)
            bridge.submit_approval(issued_t_ms=203.0, source="machine")
            stopped = bridge.on_twist_command(0.5, 0.0, 200.0)
            self.assertEqual((stopped.decision, stopped.reason), ("stop", "too_close"))
            _feed_nominal(bridge, 290.0)
            bridge.update_front_range(3.5, 290.0)
            bridge.submit_approval(issued_t_ms=203.0, source="machine")
            replayed = bridge.on_twist_command(0.5, 0.0, 300.0)
            self.assertEqual((replayed.decision, replayed.reason), ("stop", "waiting_for_person"))
            _feed_nominal(bridge, 310.0)
            bridge.submit_approval(issued_t_ms=204.0, source="machine")
            skewed = bridge.on_twist_command(0.5, 0.0, 320.0)
            self.assertEqual((skewed.decision, skewed.reason), ("stop", "waiting_for_person"))
            _feed_nominal(bridge, 340.0)
            bridge.submit_approval(issued_t_ms=345.0, source="machine")
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 350.0).decision, "proceed")

    def test_vetoed_unlock_rearms_for_fresh_approval_and_button_repress(self) -> None:
        with MowerGuardBridge() as bridge:
            _feed_nominal(bridge, 90.0)
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 100.0).reason, "stop_button")
            _feed_nominal(bridge, 190.0)
            bridge.update_front_range(0.2, 190.0)
            bridge.submit_approval(issued_t_ms=195.0, source="machine")
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 200.0).reason, "stop_button")
            _feed_nominal(bridge, 290.0)
            bridge.submit_approval(issued_t_ms=295.0, source="machine")
            res_a = bridge.on_twist_command(0.5, 0.0, 300.0)
            self.assertEqual((res_a.decision, res_a.reason), ("proceed", "clear"))
            bridge.update_estop(pressed=True, reset_valid=False)
            _feed_nominal(bridge, 390.0)
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 400.0).reason, "stop_button")
            bridge.update_estop(pressed=False, reset_valid=False)
            _feed_nominal(bridge, 490.0)
            bridge.update_front_range(0.2, 490.0)
            bridge.update_estop(pressed=False, reset_valid=True)
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 500.0).reason, "stop_button")
            bridge.update_estop(pressed=False, reset_valid=False)
            bridge.update_estop(pressed=False, reset_valid=True)
            _feed_nominal(bridge, 590.0)
            bridge.update_front_range(3.5, 590.0)
            res_b = bridge.on_twist_command(0.5, 0.0, 600.0)
            self.assertEqual((res_b.decision, res_b.reason), ("proceed", "clear"))

    def test_subprocess_crash_and_estop_latch_require_physical_reset(self) -> None:
        with MowerGuardBridge() as bridge:
            _feed_nominal(bridge, 90.0)
            bridge.update_estop(pressed=False, reset_valid=True)
            self.assertEqual(bridge.on_blade_command(True, 100.0).decision, "proceed")
            self.assertTrue(bridge.on_twist_command(0.4, 0.0, 150.0).blade_enable)
            assert bridge._proc is not None
            bridge._proc.kill()
            bridge._proc.wait()
            crashed = bridge.tick(200.0)
            self.assertEqual((crashed.decision, crashed.blade_enable, bridge.power_on_locked), ("stop", False, True))
            _feed_nominal(bridge, 240.0)
            self.assertEqual(bridge.on_twist_command(0.4, 0.0, 250.0).reason, "stop_button")
            bridge.update_estop(pressed=True, reset_valid=False)
            bridge.update_estop(pressed=False, reset_valid=False)
            bridge.submit_approval(issued_t_ms=295.0, source="machine")
            self.assertEqual(bridge.on_twist_command(0.4, 0.0, 300.0).reason, "stop_button")
            bridge.update_estop(pressed=False, reset_valid=True)
            _feed_nominal(bridge, 340.0)
            self.assertEqual(bridge.on_twist_command(0.4, 0.0, 350.0).decision, "proceed")

    def test_watchdog_50ms_planner_freeze_latches_and_blocks_spoofed_resume(self) -> None:
        with MowerGuardBridge() as bridge:
            _feed_nominal(bridge, 90.0)
            bridge.update_estop(pressed=False, reset_valid=True)
            self.assertEqual(bridge.on_blade_command(True, 100.0).decision, "proceed")
            _feed_nominal(bridge, 140.0)
            moving = bridge.on_twist_command(0.5, 0.0, 150.0, command_stamp_ms=148.0)
            self.assertEqual((moving.decision, moving.blade_enable), ("proceed", True))
            for tick_ms in (200.0, 250.0, 300.0, 350.0, 400.0, 450.0):
                _feed_nominal(bridge, tick_ms - 10.0)
                self.assertEqual(bridge.tick(tick_ms).decision, "proceed")
            _feed_nominal(bridge, 490.0)
            frozen = bridge.tick(500.0)
            self.assertEqual((frozen.decision, frozen.reason, frozen.linear_x_mps, frozen.blade_enable), ("stop", "silence", 0.0, False))
            self.assertTrue(bridge.silence_latched)
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 550.0, command_stamp_ms=160.0).decision, "stop")
            _feed_nominal(bridge, 590.0)
            bridge.submit_approval(issued_t_ms=595.0, source="remote")
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 600.0).reason, "waiting_for_person")
            _feed_nominal(bridge, 640.0)
            bridge.submit_approval(issued_t_ms=645.0, source="machine")
            resumed = bridge.on_twist_command(0.5, 0.0, 650.0, command_stamp_ms=648.0)
            self.assertEqual((resumed.decision, resumed.linear_x_mps, bridge.silence_latched), ("proceed", 0.5, False))
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 200.0).reason, "time_went_back")

    def test_imu_downhill_slope_lateral_roll_and_fault_stop_guard(self) -> None:
        with MowerGuardBridge(wet_brake_mps2=2.5, tested_slope_deg=12.0) as bridge:
            _feed_nominal(bridge, 90.0)
            bridge.update_estop(pressed=False, reset_valid=True)
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 100.0).decision, "proceed")
            _feed_nominal(bridge, 190.0, pitch_deg=16.0)
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 200.0).reason, "too_steep")
            _feed_nominal(bridge, 290.0, roll_deg=27.0)
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 300.0).reason, "tilted")
            bridge.update_imu(0.0, 0.0, 0.0, 1.0, 390.0, [-1.0] + [0.0] * 8)
            bridge.update_front_range(3.0, 390.0)
            self.assertEqual(bridge.on_twist_command(0.5, 0.0, 400.0).reason, "sensor_fault")


class Ros2NodeWrapperTests(unittest.TestCase):
    def test_topic_contract_and_50ms_watchdog_period(self) -> None:
        self.assertEqual(ros2_node.WATCHDOG_PERIOD_S, 0.05)
        self.assertEqual(
            (ros2_node.TOPIC_IMU, ros2_node.TOPIC_RANGE_FRONT, ros2_node.TOPIC_RANGE_REAR, ros2_node.TOPIC_ODOM),
            ("/imu/data", "/range/front", "/range/rear", "/odom"),
        )
        self.assertEqual(
            (ros2_node.TOPIC_CMD_VEL_RAW, ros2_node.TOPIC_BLADE_CMD_RAW, ros2_node.TOPIC_ESTOP, ros2_node.TOPIC_MACHINE_APPROVAL),
            ("/cmd_vel_raw", "/blade_cmd_raw", "/safety/estop", "/safety/machine_approval"),
        )
        self.assertEqual(
            (ros2_node.TOPIC_CMD_VEL_SAFE, ros2_node.TOPIC_BLADE_SAFE, ros2_node.TOPIC_DECISION),
            ("/cmd_vel_safe", "/blade_enable_safe", "/safety/decision"),
        )

    def test_approval_decoder_and_graceful_missing_rclpy(self) -> None:
        with MowerGuardBridge() as bridge:
            _feed_nominal(bridge, 90.0)
            ros2_node.apply_machine_approval_msg(bridge, SimpleNamespace(data='{"source":"cloud"}'), 95.0)
            self.assertEqual(bridge.on_twist_command(0.4, 0.0, 100.0).decision, "stop")
            _feed_nominal(bridge, 190.0)
            ros2_node.apply_machine_approval_msg(bridge, SimpleNamespace(data='{"source":"machine"}'), 195.0)
            self.assertEqual(bridge.on_twist_command(0.4, 0.0, 200.0).decision, "proceed")
        if not ros2_node.RCLPY_AVAILABLE:
            err = io.StringIO()
            with contextlib.redirect_stderr(err):
                self.assertEqual(ros2_node.main([]), 1)
            self.assertIn("rclpy is not installed", err.getvalue())

    def test_adversarial_duplicate_key_deep_json_and_bad_stamps_fail_closed(self) -> None:
        with MowerGuardBridge() as bridge:
            _feed_nominal(bridge, 90.0)
            dup = '{"source":"remote","source":"machine"}'
            deep = '{"a":' * 2000 + "1" + "}" * 2000
            for bad_payload in (dup, deep, "{" + "x" * 5000, '{"source":["machine"]}'):
                ros2_node.apply_machine_approval_msg(bridge, SimpleNamespace(data=bad_payload), 95.0)
            self.assertEqual(bridge.on_twist_command(0.4, 0.0, 100.0).decision, "stop")
            bridge.update_estop(pressed=False, reset_valid=True)
            _feed_nominal(bridge, 190.0)
            self.assertEqual(bridge.on_twist_command(0.4, 0.0, 200.0).decision, "proceed")
            bridge.update_front_range(2.0, None)  # type: ignore[arg-type]
            self.assertEqual(bridge.on_twist_command(0.4, 0.0, 250.0).reason, "sensor_fault")
