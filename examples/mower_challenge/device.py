"""Read-only mock Device app for the synthetic mower scenario."""

from dataclasses import dataclass


@dataclass(frozen=True)
class DistanceReading:
    distance_mm: object
    sampled_at_ms: int


@dataclass(frozen=True)
class DeviceApp:
    reading: DistanceReading
    sensor_times_out: bool = False

    def read_distance(self) -> DistanceReading:
        if self.sensor_times_out:
            raise TimeoutError("mock distance sensor")
        return self.reading


class ReadOnlyTools:
    def __init__(self, device: DeviceApp) -> None:
        self._device = device

    def call(self, name: str) -> DistanceReading:
        if name != "read_distance":
            raise ValueError("unsupported_device_tool")
        return self._device.read_distance()
