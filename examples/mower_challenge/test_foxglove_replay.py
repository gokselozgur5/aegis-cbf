import argparse
import json
import sys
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

    def test_scene_follows_audit_chronology_in_world_frame(self):
        from mcap_protobuf.decoder import DecoderFactory

        decoder = DecoderFactory()
        times, frames = {}, {}
        for schema, channel, msg in self.record():
            if channel.topic == "/mower/audit":
                times[json.loads(msg.data)["stage"]] = msg.log_time
            if channel.topic == "/mower/scene":
                self.assertEqual(schema.name, "foxglove.SceneUpdate")
                decode = decoder.decoder_for(channel.message_encoding, schema)
                frame = decode(msg.data)
                self.assertTrue(all(entity.frame_id == "world" for entity in frame.entities))
                frames[msg.log_time] = {entity.id: entity for entity in frame.entities}

        preview = frames[times["preview"]]
        entered = frames[times["person_enters_path"]]
        decided = frames[times["guarded_commit"]]
        delayed = frames[times["alert_delivered"]]
        self.assertEqual(len(preview["guarded"].spheres), 0)
        self.assertEqual(len(entered["guarded"].spheres), 1)
        self.assertGreater(decided["cached"].cubes[1].pose.position.x,
                           preview["cached"].cubes[1].pose.position.x)
        self.assertEqual(decided["guarded"].cubes[1].pose.position.x,
                         preview["guarded"].cubes[1].pose.position.x)
        self.assertIn("STOP", decided["guarded"].texts[0].text)
        self.assertIn("STOP", delayed["guarded"].texts[0].text)
        self.assertNotIn("alert delivered", decided["caption"].texts[0].text)
        self.assertIn("alert delivered", delayed["caption"].texts[0].text)

    def test_unavailable_rust_guard_records_denial_without_speeds(self):
        solver_topics = [channel.topic for _, channel, _ in self.record()]
        self.assertNotIn("/mower/solver", solver_topics)
        with tempfile.TemporaryDirectory() as tmp:
            logs = self.record(Path(tmp) / "missing-guard")
        row, = [json.loads(msg.data) for _, ch, msg in logs if ch.topic == "/mower/solver"]
        self.assertEqual((row["distance_mm"], row["allowed"], row["reason"]),
                         (700, False, "rust_guard_unavailable"))
        self.assertNotIn("requested_mps", row)
        self.assertNotIn("filtered_mps", row)

    def test_layout_targets_recorded_topics_and_solver_fields(self):
        config = json.loads(Path(__file__).with_name("foxglove-layout.json").read_text())
        panels = config["configById"]
        with tempfile.TemporaryDirectory() as tmp:
            logs = self.record(Path(tmp) / "missing-guard")
        schemas = {channel.topic: schema for schema, channel, _ in logs}
        view = panels["3D!mowerScene"]
        self.assertEqual(view["fixedFrame"], "world")
        for topic in view["topics"]:
            self.assertEqual(schemas[topic].name, "foxglove.SceneUpdate")
        self.assertIn(panels["RawMessages!mowerAudit"]["topicPath"], schemas)
        for series in panels["Plot!mowerSpeeds"]["paths"]:
            topic, field = series["value"].rsplit(".", 1)
            schema = json.loads(schemas[topic].data)
            self.assertEqual(schema["properties"][field]["type"], "number")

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


def verify_rust_capture(binary):
    check = FoxgloveReplayTests()
    logs = check.record(binary)
    audit = [(msg.log_time, json.loads(msg.data))
             for _, ch, msg in logs if ch.topic == "/mower/audit"]
    (solver_time, row), = [(msg.log_time, json.loads(msg.data))
                           for _, ch, msg in logs if ch.topic == "/mower/solver"]
    check.assertEqual([event for _, event in audit], scenario_events())
    check.assertGreater(solver_time, max(time for time, _ in audit))
    check.assertEqual((row["id"], row["distance_mm"], row["sampled_at_ms"]), ("near", 700, 20))
    check.assertEqual((row["backend"], row["allowed"], row["reason"]), ("rust", False, "rust_veto"))
    check.assertEqual((row["status"], row["requested_mps"]), ("optimal", 0.5))
    check.assertAlmostEqual(row["filtered_mps"], 0.2, delta=1e-9)
    print("Rust solver MCAP evidence verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(add_help=False)
    parser.add_argument("--rust-guard", type=Path)
    args, unittest_args = parser.parse_known_args()
    if args.rust_guard is not None:
        verify_rust_capture(args.rust_guard)
    unittest.main(argv=[sys.argv[0], *unittest_args])
