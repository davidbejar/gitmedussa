"""Tests of tools/check-site-links.py. Run: python3 -m unittest discover -s tools -p 'test_check_site_links.py'"""
import importlib.util
import os
import shutil
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("check_site_links", os.path.join(HERE, "check-site-links.py"))
csl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(csl)


class Check(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp(prefix="sitelinks-test-")
        self.addCleanup(shutil.rmtree, self.root, True)

    def write(self, rel, text=""):
        path = os.path.join(self.root, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)

    def page(self, rel, body):
        self.write(rel, "<!doctype html><html><head></head><body>%s</body></html>" % body)

    def test_a_link_to_a_page_that_exists_passes(self):
        self.page("index.html", '<a href="guide/tour/">tour</a><a href="about.html">about</a>')
        self.page("guide/tour/index.html", '<a href="../../">home</a>')
        self.page("about.html", "")
        self.assertEqual(csl.check(self.root), [])

    def test_a_link_to_a_file_that_is_not_in_the_site_is_found(self):
        self.page("index.html", '<a href="benchmarks/run-1/summary/">raw</a>')
        problems = csl.check(self.root)
        self.assertEqual(len(problems), 1)
        self.assertIn("index.html", problems[0])
        self.assertIn("benchmarks/run-1/summary/", problems[0])

    def test_a_directory_link_needs_an_index_page(self):
        self.page("index.html", '<a href="guide/">guide</a><a href="empty/">empty</a>')
        self.page("guide/index.html", "")
        self.write("empty/readme.txt", "x")
        problems = csl.check(self.root)
        self.assertEqual(len(problems), 1)
        self.assertIn("empty/", problems[0])

    def test_a_directory_link_without_the_slash_is_read_as_a_directory(self):
        self.page("index.html", '<a href="guide">guide</a>')
        self.page("guide/index.html", "")
        self.assertEqual(csl.check(self.root), [])

    def test_anchors_alone_and_the_fragment_of_a_link_are_not_a_target(self):
        self.page("index.html", '<a href="#top">top</a><a href="">same</a><a href="about/#x">about</a>')
        self.page("about/index.html", "")
        self.assertEqual(csl.check(self.root), [])

    def test_a_query_is_ignored(self):
        self.page("index.html", '<a href="about/?h=1#x">about</a>')
        self.page("about/index.html", "")
        self.assertEqual(csl.check(self.root), [])

    def test_external_links_and_other_schemes_are_ignored(self):
        self.page("index.html",
                  '<a href="https://example.com/nothing">a</a><a href="//cdn.example/x.js">b</a>'
                  '<a href="mailto:a@example.com">c</a><img src="data:image/png;base64,AA">'
                  '<a href="javascript:void(0)">d</a><a href="tel:123">e</a>')
        self.assertEqual(csl.check(self.root), [])

    def test_url_encoding_is_decoded_before_the_file_is_looked_up(self):
        self.page("index.html", '<a href="a%20b/">spaces</a><a href="caf%C3%A9.html">cafe</a>')
        self.page("a b/index.html", "")
        self.page("café.html", "")
        self.assertEqual(csl.check(self.root), [])

    def test_a_dead_image_script_and_stylesheet_are_found(self):
        self.page("p/index.html", '<img src="missing.png"><script src="../js/gone.js"></script>'
                  '<link rel="stylesheet" href="../css/gone.css">')
        problems = csl.check(self.root)
        self.assertEqual(len(problems), 3)

    def test_an_image_in_a_srcset_is_checked(self):
        self.page("index.html", '<img srcset="a.png 1x, b.png 2x">')
        self.write("a.png")
        problems = csl.check(self.root)
        self.assertEqual(len(problems), 1)
        self.assertIn("b.png", problems[0])

    def test_a_link_that_leaves_the_site_is_found(self):
        self.page("index.html", '<a href="../outside.html">out</a>')
        self.assertEqual(len(csl.check(self.root)), 1)

    def test_a_root_relative_link_is_read_from_the_site_root(self):
        self.page("a/index.html", '<a href="/b/">b</a><a href="/c/">c</a>')
        self.page("b/index.html", "")
        problems = csl.check(self.root)
        self.assertEqual(len(problems), 1)
        self.assertIn("/c/", problems[0])

    def test_a_link_inside_a_base_page_in_a_folder_is_read_from_that_folder(self):
        self.page("a/b/index.html", '<a href="../c/">c</a><a href="d.html">d</a>')
        self.page("a/c/index.html", "")
        problems = csl.check(self.root)
        self.assertEqual(len(problems), 1)
        self.assertIn("d.html", problems[0])

    def test_with_a_base_path_a_root_relative_link_is_read_from_under_it(self):
        self.page("404.html", '<a href="/gitmedussa/guide/">g</a><a href="/gitmedussa/.">home</a>'
                  '<a href="/gitmedussa/gone/">x</a><a href="/elsewhere/">y</a>')
        self.page("guide/index.html", "")
        self.page("index.html", "")
        problems = csl.check(self.root, base="/gitmedussa/")
        self.assertEqual(len(problems), 2)
        self.assertTrue(any("gone/" in p for p in problems))
        self.assertTrue(any("elsewhere/" in p for p in problems))

    def test_main_takes_the_base_path_as_an_option(self):
        self.page("404.html", '<a href="/gitmedussa/">home</a>')
        self.page("index.html", "")
        self.assertEqual(csl.main(["x", "--base", "/gitmedussa/", self.root]), 0)
        self.assertEqual(csl.main(["x", self.root]), 1)

    def test_the_name_must_match_in_case_on_every_system(self):
        self.page("index.html", '<a href="About.html">a</a><a href="Guide/">g</a><a href="guide/">ok</a>')
        self.page("about.html", "")
        self.page("guide/index.html", "")
        problems = csl.check(self.root)
        self.assertEqual(len(problems), 2)
        self.assertTrue(any("About.html" in p for p in problems))
        self.assertTrue(any("Guide/" in p for p in problems))

    def test_a_missing_site_folder_is_reported_by_main(self):
        self.assertEqual(csl.main(["x", os.path.join(self.root, "nope")]), 2)

    def test_main_returns_one_for_a_dead_link_and_zero_for_a_clean_site(self):
        self.page("index.html", '<a href="gone/">gone</a>')
        self.assertEqual(csl.main(["x", self.root]), 1)
        self.page("index.html", "<a href='#a'>a</a>")
        self.assertEqual(csl.main(["x", self.root]), 0)


if __name__ == "__main__":
    unittest.main()
