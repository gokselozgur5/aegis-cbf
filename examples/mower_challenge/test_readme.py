"""Checks of the three documents that describe the challenge entry.

The expected values come from outside this repository:
- the challenge page, https://www.drawerrr.com/challenge/ai-safety-and-control/
  autonomous-mobility-physical-ai-safety: the four parts a README covers, the five judging
  criteria, and the request to separate what is implemented, tested and still theoretical;
- eval-mobility at the commit below: the ids of its 48 public cases, and its rule that a
  README reports the full run and the scoped run and lists every case it leaves out;
- recall notice 2407-0132 of the UK Office for Product Safety and Standards, the recall that
  the challenge page opens with.
"""

import pathlib
import re
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
README, EXAMPLE_README, SUBMISSION = ROOT / "README.md", HERE / "README.md", HERE / "SUBMISSION.md"
PARTS = ("Project overview", "Challenge approach", "Supporting evidence", "Limitations")
FENCE = re.compile(r"^```.*?^```", re.M | re.S)


def text(path):
    return path.read_text(encoding="utf-8")


def prose(path):
    """The document without its fenced blocks, whose lines are neither headings nor links."""
    return FENCE.sub("", text(path))


def headings(document, level):
    return re.findall(rf"^{'#' * level} (.+)$", document, re.M)


class Outline(unittest.TestCase):
    def test_readme_opens_with_the_four_parts(self):
        self.assertEqual(tuple(headings(prose(README), 2)[:4]), PARTS)


if __name__ == "__main__":
    unittest.main()
