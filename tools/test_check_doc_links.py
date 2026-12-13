"""Tests of tools/check-doc-links.py on small made-up repositories.
Run: python3 -m unittest discover -s tools -p 'test_check_doc_links.py'"""
import importlib.util
import os
import shutil
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("check_doc_links", os.path.join(HERE, "check-doc-links.py"))
cdl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cdl)

URL = "https://github.com/davidbejar/gitmedussa/"


class Fixture(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp(prefix="doclinks-test-")
        self.addCleanup(shutil.rmtree, self.root, True)
        cdl._anchor_cache.clear()

    def write(self, name, text=""):
        path = os.path.join(self.root, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)

    def problems(self):
        return cdl.check(self.root)


class Outside(Fixture):
    def test_a_good_link_and_anchor_pass(self):
        self.write("a.md", "[b](b.md#second-part) [self](#top)\n\n# Top\n")
        self.write("b.md", "# B\n\n## Second part\n")
        self.assertEqual(self.problems(), [])

    def test_a_missing_file_is_found(self):
        self.write("a.md", "[b](gone.md)\n")
        self.assertEqual(len(self.problems()), 1)

    def test_a_missing_anchor_is_found(self):
        self.write("a.md", "[b](b.md#nope)\n")
        self.write("b.md", "# B\n")
        self.assertIn("nope", self.problems()[0])

    def test_an_in_page_anchor_is_checked(self):
        self.write("a.md", "[x](#nowhere)\n\n# Here\n")
        self.assertEqual(len(self.problems()), 1)

    def test_duplicate_headings_get_numbered_anchors(self):
        self.write("a.md", "[x](#same-1)\n\n# Same\n\n# Same\n")
        self.assertEqual(self.problems(), [])

    def test_links_in_code_are_ignored(self):
        self.write("a.md", "```\n[x](gone.md)\n```\n\nand `[y](gone.md)`\n")
        self.assertEqual(self.problems(), [])

    def test_web_addresses_are_not_fetched(self):
        self.write("a.md", "[x](https://example.com/nothing) [m](mailto:a@b.c)\n")
        self.assertEqual(self.problems(), [])

    def test_a_reference_definition_is_checked(self):
        self.write("a.md", "[x][r]\n\n[r]: gone.md\n")
        self.assertEqual(len(self.problems()), 1)

    def test_a_link_out_of_the_repository_is_a_github_address(self):
        self.write("a.md", "[r](../../releases)\n")
        self.assertEqual(self.problems(), [])

    def test_a_folder_link_passes_when_the_folder_exists(self):
        self.write("a.md", "[t](tools/)\n")
        self.write("tools/x.py")
        self.assertEqual(self.problems(), [])


class Docs(Fixture):
    def test_links_inside_the_site_are_left_to_the_build(self):
        self.write("docs/a.md", "[x](gone.md)\n")
        self.assertEqual(self.problems(), [])

    def test_a_link_from_docs_to_a_missing_file_outside_is_found(self):
        self.write("docs/a.md", "[x](../crates/README.md)\n")
        self.assertEqual(len(self.problems()), 1)

    def test_a_link_from_docs_to_a_file_outside_passes(self):
        self.write("docs/a.md", "[x](../crates/README.md)\n")
        self.write("crates/README.md", "# Crates\n")
        self.assertEqual(self.problems(), [])

    def test_the_repository_address_must_name_an_existing_path(self):
        self.write("docs/a.md", "[x](%sblob/main/crates/README.md) [y](%sblob/main/gone.md)\n" % (URL, URL))
        self.write("crates/README.md")
        problems = self.problems()
        self.assertEqual(len(problems), 1)
        self.assertIn("gone.md", problems[0])

    def test_benchmark_attempt_folders_are_checked_fully(self):
        self.write("docs/benchmarks/i/attempt-1/summary.md", "[x](gone.md)\n")
        self.assertEqual(len(self.problems()), 1)


class Forms(Fixture):
    def test_a_single_quoted_title_is_allowed(self):
        self.write("a.md", "[b](b.md 'a title') [c](gone.md 'a title')\n")
        self.write("b.md")
        self.assertEqual(len(self.problems()), 1)

    def test_a_link_wrapped_across_lines_is_checked(self):
        self.write("a.md", "[the words\nof a link](\n  gone.md\n)\n")
        problems = self.problems()
        self.assertEqual(len(problems), 1)
        self.assertTrue(problems[0].startswith("a.md:3:"))  # the line of the target

    def test_a_link_after_a_code_block_keeps_its_line_number(self):
        self.write("a.md", "```\nx\n```\n[b](gone.md)\n")
        self.assertTrue(self.problems()[0].startswith("a.md:4:"))

    def test_file_names_are_compared_exactly(self):
        self.write("a.md", "[b](B.md) [c](sub/C.md) [d](Sub/c.md)\n")
        self.write("b.md")
        self.write("sub/c.md")
        self.assertEqual(len(self.problems()), 3)

    def test_exact_file_names_pass(self):
        self.write("a.md", "[b](Readme.md) [c](sub/c.md)\n")
        self.write("Readme.md")
        self.write("sub/c.md")
        self.assertEqual(self.problems(), [])

    def test_anchors_are_compared_in_case(self):
        self.write("a.md", "[x](#Top-Part)\n\n# Top Part\n")
        self.assertEqual(len(self.problems()), 1)

    def test_an_html_id_is_matched_exactly(self):
        self.write("a.md", '[x](#MyId) [y](#myid)\n\n<a id="MyId"></a>\n')
        self.assertEqual(len(self.problems()), 1)

    def test_html_anchor_and_image_are_checked(self):
        self.write("a.md", '<a href="gone.md">x</a> <img src="gone.png"> <img src="ok.png" alt="">\n'
                           '<a href="https://example.com">e</a>\n')
        self.write("ok.png")
        self.assertEqual(len(self.problems()), 2)

    def test_html_in_code_is_ignored(self):
        self.write("a.md", '`<a href="gone.md">x</a>`\n')
        self.assertEqual(self.problems(), [])


class Slug(unittest.TestCase):
    def test_github_style(self):
        self.assertEqual(cdl.slug("Speed gates & the benchmark"), "speed-gates--the-benchmark")
        self.assertEqual(cdl.slug("The `git` read path"), "the-git-read-path")


class RealRepository(unittest.TestCase):
    def test_the_repository_has_no_broken_link(self):
        root = os.path.dirname(HERE)
        cdl._anchor_cache.clear()
        self.assertEqual(cdl.check(root), [])


if __name__ == "__main__":
    unittest.main()
