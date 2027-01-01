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
