import unittest

from imu_math import attitude_from_quaternion


class ImuMathTests(unittest.TestCase):
    def test_level_quaternion_is_zero_slope_and_tilt(self) -> None:
        res = attitude_from_quaternion(0.0, 0.0, 0.0, 1.0)
        self.assertFalse(res.imu_fault)
        self.assertAlmostEqual(res.slope_deg or 0.0, 0.0, places=6)
        self.assertAlmostEqual(res.tilt_deg or 0.0, 0.0, places=6)
