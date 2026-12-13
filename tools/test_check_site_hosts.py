"""Tests of tools/check-site-hosts.py. Run: python3 -m unittest discover -s tools -p 'test_check_site_hosts.py'"""
import importlib.util
import os
import shutil
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("check_site_hosts", os.path.join(HERE, "check-site-hosts.py"))
csh = importlib.util.module_from_spec(spec)
spec.loader.exec_module(csh)


class Check(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp(prefix="sitehosts-test-")
        self.addCleanup(shutil.rmtree, self.root, True)

    def page(self, body, name="index.html"):
        with open(os.path.join(self.root, name), "w") as f:
            f.write("<!doctype html><html><head></head><body>%s</body></html>" % body)

    def head(self, head):
        with open(os.path.join(self.root, "index.html"), "w") as f:
            f.write("<!doctype html><html><head>%s</head><body></body></html>" % head)

    def css(self, text):
        with open(os.path.join(self.root, "a.css"), "w") as f:
            f.write(text)

    def test_local_resources_and_anchors_pass(self):
        self.head('<link rel="stylesheet" href="a.css"><script src="b.js"></script>')
        self.page('<a href="https://example.com/x">out</a><img src="logo.svg"><img src="data:image/png;base64,AA">',
                  "p.html")
        self.assertEqual(csh.check(self.root), [])

    def test_a_script_on_another_host_is_found(self):
        self.head('<script src="https://unpkg.com/x.js"></script>')
        self.assertEqual(len(csh.check(self.root)), 1)

    def test_a_protocol_relative_script_is_found(self):
        self.head('<script src="//cdn.example/x.js"></script>')
        self.assertEqual(len(csh.check(self.root)), 1)

    def test_a_stylesheet_font_and_preconnect_are_found(self):
        self.head('<link rel="stylesheet" href="https://fonts.googleapis.com/css">'
                  '<link rel="preconnect" href="https://fonts.gstatic.com">'
                  '<link rel="preload" as="font" href="https://f.example/a.woff2">')
        self.assertEqual(len(csh.check(self.root)), 3)

    def test_a_canonical_link_is_not_a_resource(self):
        self.head('<link rel="canonical" href="https://davidbejar.github.io/gitmedussa/">')
        self.assertEqual(csh.check(self.root), [])

    def test_an_image_on_another_host_is_found(self):
        self.page('<img src="https://img.example/a.png">')
        self.assertEqual(len(csh.check(self.root)), 1)

    def test_a_srcset_on_another_host_is_found(self):
        self.page('<img src="a.png" srcset="b.png 1x, https://img.example/c.png 2x">')
        self.assertEqual(len(csh.check(self.root)), 1)

    def test_css_import_and_url_are_found(self):
        self.css('@import "https://fonts.example/a.css";\n@import url(https://x.example/b.css);\n'
                 'a{background:url("https://y.example/i.png")}\nb{background:url(local.png)}\n'
                 'c{background:url(data:image/svg+xml;base64,AA)}')
        self.assertEqual(len(csh.check(self.root)), 3)

    def test_a_url_in_a_css_comment_is_not_a_request(self):
        self.css('/* see https://example.com/x */ a{color:red}')
        self.assertEqual(csh.check(self.root), [])

    def test_an_inline_style_with_a_remote_url_is_found(self):
        self.page('<div style="background:url(https://z.example/i.png)"></div>')
        self.assertEqual(len(csh.check(self.root)), 1)


if __name__ == "__main__":
    unittest.main()
