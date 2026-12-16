"""The committed result of iteration 6 (the official run of 2026-12-15) re-renders to the same summary.md,
byte for byte, and carries the hide, solo and show all section and the lane-colour lookup.
Run: /usr/bin/python3 -m unittest discover -s tools/bench -p 'test_*.py'"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import analyze  # noqa: E402

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


class CommittedIteration6(unittest.TestCase):
    def test_the_committed_summary_of_version_0_6_re_renders_identical(self):
        root = os.path.join(REPO_ROOT, "docs", "benchmarks")
        folder_root = os.path.join(root, "iteration-6")
        if not os.path.isdir(folder_root):
            self.skipTest("no committed iteration 6 result")
        checked = 0
        for name in sorted(os.listdir(folder_root)):
            folder = os.path.join(folder_root, name)
            path = os.path.join(folder, "summary.md")
            if not os.path.exists(path):
                continue
            with open(path, encoding="utf-8") as f:
                committed = f.read()
            summary = analyze.analyze_folder(folder, root, write=False)
            self.assertEqual(analyze.render_markdown(summary), committed, folder)
            self.assertIn("hide_solo", summary["recorded"])
            self.assertIn("lane_lookup", summary["recorded"]["history"])
            checked += 1
        self.assertGreaterEqual(checked, 1)


if __name__ == "__main__":
    unittest.main()
