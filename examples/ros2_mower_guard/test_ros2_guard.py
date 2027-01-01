import math
from types import SimpleNamespace
import unittest

from imu_math import (
    attitude_from_imu_msg,
    attitude_from_quaternion,
    expected_ground_hit_m,
    quaternion_from_rpy_deg,
)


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
        self.assertTrue(attitude_from_quaternion(math.nan, 0.0, 0.0, 1.0).imu_fault)
        self.assertTrue(attitude_from_quaternion(0.0, 0.0, 0.0, 1.08).imu_fault)
        self.assertTrue(attitude_from_quaternion(0.0, 0.0, 0.0, 0.0).imu_fault)
        self.assertFalse(attitude_from_quaternion(0.0, 0.0, 0.0, 1.03).imu_fault)

    def test_nose_dip_ground_intersection_geometry(self) -> None:
        self.assertIsNone(expected_ground_hit_m(0.25, 10.0, -12.0))
        self.assertIsNone(expected_ground_hit_m(0.0, 10.0, 20.0))
        self.assertAlmostEqual(expected_ground_hit_m(0.25, 10.0, 20.0) or 0.0, 0.50, places=6)
