"""Write the synthetic mower challenge as a local Foxglove MCAP file."""

import argparse
from itertools import groupby
from operator import itemgetter
from pathlib import Path

import foxglove

from demo import scenario_events

START_NS = 1_700_000_000_000_000_000
STEP_NS = 2_000_000_000


def write_replay(path: Path, rust_guard: Path | None = None) -> None:
    context = foxglove.Context()
    audit = foxglove.Channel("/mower/audit", context=context)
    with foxglove.open_mcap(str(path), context=context):
        for index, (_, events) in enumerate(groupby(scenario_events(), itemgetter("at_ms"))):
            log_time = START_NS + index * STEP_NS
            for event in events:
                audit.log(event, log_time=log_time)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new MCAP file path")
    write_replay(parser.parse_args().output)


if __name__ == "__main__":
    main()
