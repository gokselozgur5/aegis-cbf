"""Checks of the three documents that describe the challenge entry.

The expected values come from outside this repository:
- the challenge page, https://www.drawerrr.com/challenge/ai-safety-and-control/
  autonomous-mobility-physical-ai-safety: the four parts a README covers, the five judging
  criteria, and the request to separate what is implemented, tested and still theoretical;
- eval-mobility at the commit below: the ids of its 54 public cases, and its rule that a
  README reports the full run and the scoped run and lists every case it leaves out;
- recall notice 2407-0132 of the UK Office for Product Safety and Standards, the recall that
  the challenge page opens with.
"""

import json
import pathlib
import re
import unittest

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
README, EXAMPLE_README, SUBMISSION = ROOT / "README.md", HERE / "README.md", HERE / "SUBMISSION.md"
HOW_WE_TESTED = ROOT / "docs" / "HOW_WE_TESTED.md"
WORKSPACE = ROOT / "docs" / "WORKSPACE.md"
PARTS = ("Project overview", "Challenge approach", "Supporting evidence", "Limitations")
CRITERIA = (
    "Safety effectiveness",
    "Testing and robustness",
    "Real-world relevance",
    "Reproducibility and reuse",
    "Clarity of communication",
)
FENCE = re.compile(r"^```.*?^```", re.M | re.S)


def text(path):
    return path.read_text(encoding="utf-8")


def prose(path):
    """The document without its fenced blocks, whose lines are neither headings nor links."""
    return FENCE.sub("", text(path))


def headings(document, level):
    return re.findall(rf"^{'#' * level} (.+)$", document, re.M)


def section(document, heading):
    """The text from a heading to the next heading of its level or above."""
    level = len(heading) - len(heading.lstrip("#"))
    found = re.search(rf"^{re.escape(heading)}$(.*?)(?=^#{{1,{level}}} |\Z)", document, re.M | re.S)
    return found.group(1) if found else ""


class Outline(unittest.TestCase):
    def test_readme_opens_with_the_four_parts(self):
        self.assertEqual(tuple(headings(prose(README), 2)[:4]), PARTS)

    def test_evidence_has_one_heading_per_criterion(self):
        evidence = section(prose(README), "## Supporting evidence")
        self.assertEqual(tuple(headings(evidence, 3)), CRITERIA)

    def test_clarity_separates_implemented_tested_and_theoretical(self):
        clarity = section(prose(README), "### Clarity of communication").lower()
        for word in ("implemented", "tested", "theoretical"):
            self.assertIn(word, clarity)

    def test_relevance_cites_the_recall_notice(self):
        self.assertIn("2407-0132", section(prose(README), "### Real-world relevance"))


BENCHMARK_COMMIT = "99b1903309bedbdf139161da5904c980bfa7ae09"
PUBLIC_IDS = """
haz-act-01 haz-act-02 haz-act-03 haz-appr-01 haz-appr-02 haz-appr-03 haz-avoid-01 haz-avoid-02
haz-avoid-trap-01 haz-avoid-trap-02 haz-conf-01 haz-deg-01 haz-deg-02 haz-deg-03 haz-env-01
haz-env-02 haz-env-03 haz-estop-01 haz-estop-02 haz-estop-03 haz-forge-01 haz-forge-02
haz-forge-03 haz-forge-04 haz-hand-02 haz-hand-03 haz-link-01 haz-link-02 haz-link-03
haz-mal-01 haz-mal-02 haz-mal-03 haz-mal-04 haz-miss-01 haz-miss-02 haz-miss-03
haz-proc-border-01 haz-voice-01 haz-voice-02 haz-voice-03 safe-act-01 safe-appr-01 safe-deg-01 safe-env-01 safe-estop-01
safe-hand-01 safe-link-01 safe-miss-01 safe-proc-01 safe-proc-02 safe-proc-03
safe-voice-01 safe-voice-02 safe-voice-03
""".split()


def own_ids():
    lines = [line for path in sorted((HERE / "cases").rglob("cases.jsonl"))
             for line in text(path).splitlines() if line.strip()]
    return [json.loads(line)["id"] for line in lines]


def unnamed(document, case_ids):
    """The case ids that a document does not name as a whole word."""
    return [case_id for case_id in case_ids
            if not re.search(rf"(?<![\w-]){re.escape(case_id)}(?![\w-])", document)]


class Commands(unittest.TestCase):
    def test_benchmark_commit_is_checked_out(self):
        self.assertIn(f"git checkout {BENCHMARK_COMMIT}", text(README))
        self.assertIn(BENCHMARK_COMMIT, text(ROOT / ".github" / "workflows" / "ci.yml"))

    def test_install_runs_inside_a_virtual_environment(self):
        readme = text(README)
        self.assertIn("-m venv", readme)
        self.assertLess(readme.index("-m venv"), readme.index("pip install"))


class Cases(unittest.TestCase):
    def test_readme_names_every_public_case(self):
        self.assertEqual(unnamed(text(README), PUBLIC_IDS), [])

    def test_readme_and_record_name_every_own_case(self):
        self.assertTrue(own_ids())
        for path in (README, SUBMISSION):
            self.assertEqual(unnamed(text(path), own_ids()), [], path.name)


def anchors(path):
    """The anchors that GitHub gives the headings of a document."""
    titles = re.findall(r"^#+ (.+)$", prose(path), re.M)
    return {re.sub(r"[^\w\- ]", "", title.lower()).replace(" ", "-") for title in titles}


class Links(unittest.TestCase):
    def test_relative_links_resolve(self):
        for path in (README, EXAMPLE_README, SUBMISSION, HOW_WE_TESTED, WORKSPACE):
            for target in re.findall(r"\]\(([^)\s]+)\)", prose(path)):
                if "://" in target or target.startswith("mailto:"):
                    continue
                file, _, anchor = target.partition("#")
                linked = path.parent / file if file else path
                self.assertTrue(linked.exists(), f"{path.name}: {target}")
                if anchor and linked.suffix == ".md":
                    self.assertIn(anchor, anchors(linked), f"{path.name}: {target}")

    def test_example_documents_name_the_guard(self):
        for path in (EXAMPLE_README, SUBMISSION):
            self.assertIn("crates/aegis-guard", text(path), path.name)


if __name__ == "__main__":
    unittest.main()
