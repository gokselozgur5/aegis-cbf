import json
import tempfile
import unittest
from importlib.util import find_spec
from pathlib import Path

from demo import scenario_events


class FoxgloveReplayTests(unittest.TestCase):
    def test_audit_events_are_unchanged_and_have_slow_playback(self):
        logs = self.record()
        audit = [(msg.log_time, json.loads(msg.data))
                 for _, channel, msg in logs if channel.topic == "/mower/audit"]
        self.assertEqual([event for _, event in audit], scenario_events())
        times = {event["stage"]: ns for ns, event in audit}
        self.assertEqual(times["baseline_commit"], times["guarded_commit"])
        self.assertGreaterEqual(times["alert_delivered"] - times["guarded_commit"], 1_000_000_000)

    def record(self, binary=None):
        from mcap.reader import make_reader
        from foxglove_replay import write_replay

        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "replay.mcap"
            write_replay(path, binary)
            with path.open("rb") as recording:
                return list(make_reader(recording, validate_crcs=True).iter_messages())


def load_tests(loader, tests, pattern):
    if find_spec("foxglove") is None or find_spec("mcap_protobuf") is None:
        return unittest.TestSuite()
    return tests


if __name__ == "__main__":
    unittest.main()
