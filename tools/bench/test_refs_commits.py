"""The commit count a run on the refs data set reports.

The product shows the stashes as rows and the commit that only a stash reaches, so a run on
synthetic-100k-refs reports 100,000 + 5 stashes + 1 commit held only by a stash = 100,006 commits,
while prepare-dataset.sh counts 100,000 (it never looks at the stash). The plain data set has no
stash: its count stays exact.

Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'
"""
import glob
import json
import os
import tempfile
import unittest

import analyze
from test_analyze import DATASET, NOT_YET, gate, make_folder, summarise

REFS = "synthetic-100k-refs"
GATES = ("first_rows", "idle_memory", "memory_growth")


def set_commits(folder, count):
    """Rewrites `commits` in every result file of the run, as the product reports it."""
    for path in glob.glob(os.path.join(folder, "runs", "*.json")):
        with open(path) as f:
            result = json.load(f)
        result["commits"] = count
        with open(path, "w") as f:
            json.dump(result, f)


class RefsCommitCount(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name

    def tearDown(self):
        self.tmp.cleanup()

    def run_on(self, name, reported):
        extra = {"dataset": {"name": name, "commits": 100000, "head": "8542cb6c", "commit_graph": True}}
        folder = make_folder(
            self.root, dataset=name, machine_extra=extra, startup_scenario="first-rows",
            idles=[(60e6, 70e6)] * 3, growth=(100e6, 105e6), planned={"first-rows": 10, "idle": 3, "scroll": 1},
        )
        set_commits(folder, reported)
        return summarise(folder, self.root)

    def test_a_refs_run_reporting_the_stash_rows_and_the_stash_only_commit_is_recorded(self):
        s = self.run_on(REFS, 100006)
        for gate_id in GATES:
            self.assertEqual(gate(s, gate_id)["status"], "RECORDED", gate_id)
        self.assertEqual(s["verdict"], "RECORDED, NOT GATED")

    def test_a_refs_run_reporting_any_other_count_is_not_measured(self):
        for reported in (100000, 100005, 100007):
            with self.subTest(reported=reported):
                s = self.run_on(REFS, reported)
                for gate_id in GATES:
                    self.assertEqual(gate(s, gate_id)["status"], NOT_YET, gate_id)
                self.assertIn(str(reported), gate(s, "idle_memory")["reason"])

    def test_the_plain_data_set_stays_exact(self):
        self.assertEqual(gate(self.run_on(DATASET, 100006), "idle_memory")["status"], NOT_YET)
        self.assertEqual(gate(self.run_on(DATASET, 100000), "idle_memory")["status"], "PASS")


if __name__ == "__main__":
    unittest.main()
