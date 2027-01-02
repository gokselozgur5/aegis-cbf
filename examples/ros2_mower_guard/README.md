# ROS 2 Mower Safety Guard (`ros2_mower_guard`)

Thin ROS 2 Humble and Jazzy safety filter package that bridges real robot topics to the stateful Rust `aegis-guard` subprocess without re-implementing safety rules in Python.

## Quick Verification

Run the offline attitude unit tests and live `aegis-guard` binary integration tests from the repository root without installing `rclpy`:

```bash
python3 -B -m unittest discover -s examples/ros2_mower_guard -v
```

## Topic Wiring

| Direction | Topic | Message Type | Role |
| --- | --- | --- | --- |
| Subscribe | `/imu/data` | `sensor_msgs/msg/Imu` | Orientation quaternion `(x, y, z, w)` and covariance |
| Subscribe | `/range/front` | `sensor_msgs/msg/Range` | Forward obstacle distance (`forward_clearance_m`) |
| Subscribe | `/range/rear` | `sensor_msgs/msg/Range` | Rear obstacle distance (`rear_clearance_m`) |
| Subscribe | `/odom` | `nav_msgs/msg/Odometry` | Measured longitudinal speed (`speed_mps`) |
| Subscribe | `/cmd_vel_raw` | `geometry_msgs/msg/Twist` | Unfiltered planner linear and angular velocity |
| Subscribe | `/blade_cmd_raw` | `std_msgs/msg/Bool` | Unfiltered blade enable request |
| Subscribe | `/safety/estop` | `std_msgs/msg/Bool` | Physical emergency stop state (`True` when pressed) |
| Subscribe | `/safety/machine_approval` | `std_msgs/msg/String` | Physical reset or approval JSON (`{"source":"machine"}`) |
| Publish | `/cmd_vel_safe` | `geometry_msgs/msg/Twist` | Guarded velocity; forced to zero on any `stop` |
| Publish | `/blade_enable_safe` | `std_msgs/msg/Bool` | Guarded blade enable; forced `False` on any `stop` |
| Publish | `/safety/decision` | `std_msgs/msg/String` | JSON decision, reason, and active lock states |

An independent `50 ms` wall-clock timer (`create_timer(0.05, ...)`) drives `bridge.tick(now_ms)` even if `/cmd_vel_raw` stops publishing.

## REP-103 IMU Frame Convention and Fault Handling

Attitude is computed strictly from `Imu.orientation` in REP-103 FLU body (`+X` forward, `+Y` left, `+Z` up) relative to an ENU world frame (`+Z` up), never from `linear_acceleration` (where braking deceleration masquerades as a downhill slope).

- `slope_deg`: longitudinal pitch `asin(clamp(2*(x*z - w*y), -1, 1))`, positive uphill and negative downhill.

- `tilt_deg`: total inclination `acos(clamp(1 - 2*(x*x + y*y), -1, 1))` between body `+Z` and world `+Z`, capturing both lateral roll and longitudinal pitch.

- Fail-closed checks: `orientation_covariance[0] < 0.0`, any non-finite quaternion component, or `|norm - 1.0| > 0.05` sets `imu_fault = True` and sends `failed: true` to `aegis-guard`.

- `expected_ground_hit_m(sensor_height_m, beam_half_angle_deg, pitch_down_deg)`: diagnostic slant range `h / sin(pitch_down_deg + beam_half_angle_deg)` where the lower range cone intersects level ground during a bump; it never suppresses obstacle stops in `aegis-guard`.

## Safety Latches and Manufacturer Calibration

- **Power-On and Crash Lock:** `MowerGuardBridge` starts with `power_on_locked = True` and re-arms the lock whenever the `aegis-guard` subprocess restarts, holding zero velocity and `blade_enable = False` until a physical reset edge or an approval with `source="machine"` arrives.

- **50 ms Wall-Clock Watchdog:** If no fresh planner command or active sensor sample arrives within `max_silence_ms` (`300.0 ms`), `tick(now_ms)` immediately commands zero `Twist` and `blade_enable = False`, latches silence, and rejects stale timestamps or `source="remote"` approvals.

- **Manufacturer Calibration:** Pass both `wet_brake_mps2` and `tested_slope_deg` (satisfying `left_on_slope(wet_brake_mps2, tested_slope_deg) >= 0.3 m/s^2`, for example `wet_brake_mps2=2.5` and `tested_slope_deg=12.0`) as ROS 2 parameters or `MowerGuardBridge` arguments to replace default mower assumptions.
