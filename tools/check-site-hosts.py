#!/usr/bin/env python3
"""Fails when the built documentation site would make a request to another host when a page is
viewed. Standard library only, no network. Run after `mkdocs build`:
python3 tools/check-site-hosts.py [site folder]   (default: site)

It reads every HTML and CSS file and reports a script, stylesheet, font, preload, preconnect, image
(including srcset), media, frame or inline-style `url(...)` that points to another host, and every
CSS `@import` or `url(...)` that does. Ordinary `<a href>` links are fine. It does not read
JavaScript: the theme's script holds the address of one polyfill that it fetches only in a browser
without ResizeObserver (see docs/development/documentation-site.md).
"""
import os
import re
import sys
from html.parser import HTMLParser

REMOTE = re.compile(r"^(?:[A-Za-z][A-Za-z0-9+.-]*:)?//|^https?:", re.I)
NOT_RESOURCE_RELS = {"canonical", "alternate", "author", "prev", "next", "help", "license", "me",
                     "search", "bookmark", "nofollow"}
CSS_URL = re.compile(r"url\(\s*(['\"]?)(.*?)\1\s*\)", re.I | re.S)
CSS_IMPORT = re.compile(r"@import\s+(?:url\(\s*)?(['\"]?)([^'\")\s;]+)\1", re.I)
CSS_COMMENT = re.compile(r"/\*.*?\*/", re.S)


def remote(value):
    return bool(value) and REMOTE.match(value.strip()) is not None


def css_references(text):
    text = CSS_COMMENT.sub("", text)
    found = [m.group(2) for m in CSS_URL.finditer(text)]
    found += [m.group(2) for m in CSS_IMPORT.finditer(text)]
    return sorted({v for v in found if remote(v)})


class Page(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.found = []
        self._style = False

    def add(self, tag, attr, value):
        if remote(value):
            self.found.append("<%s %s=%s>" % (tag, attr, value.strip()))

    def handle_starttag(self, tag, attrs):
        a = dict(attrs)
        if tag == "style":
            self._style = True
        if a.get("style"):
            for v in css_references(a["style"]):
                self.found.append("<%s style: url(%s)>" % (tag, v))
        if tag == "script":
            self.add(tag, "src", a.get("src"))
        elif tag == "link":
            rels = set((a.get("rel") or "").lower().split())
            if not rels or not rels <= NOT_RESOURCE_RELS:
                self.add(tag, "href", a.get("href"))
        elif tag in ("img", "source", "video", "audio", "iframe", "embed", "track", "input"):
            self.add(tag, "src", a.get("src"))
            for part in (a.get("srcset") or "").split(","):
                self.add(tag, "srcset", part.strip().split(" ")[0] if part.strip() else None)
            if tag == "video":
                self.add(tag, "poster", a.get("poster"))
        elif tag == "object":
            self.add(tag, "data", a.get("data"))

    def handle_endtag(self, tag):
        if tag == "style":
            self._style = False

    def handle_data(self, data):
        if self._style:
            for v in css_references(data):
                self.found.append("<style>: url(%s)" % v)


def check(site):
    problems = []
    for dirpath, _, names in os.walk(site):
        for name in sorted(names):
            path = os.path.join(dirpath, name)
            rel = os.path.relpath(path, site)
            if name.endswith((".html", ".htm")):
                page = Page()
                with open(path, encoding="utf-8", errors="replace") as f:
                    page.feed(f.read())
                problems += ["%s: %s" % (rel, f) for f in page.found]
            elif name.endswith(".css"):
                with open(path, encoding="utf-8", errors="replace") as f:
                    problems += ["%s: url %s" % (rel, v) for v in css_references(f.read())]
    return problems


def main(argv):
    site = argv[1] if len(argv) > 1 else "site"
    if not os.path.isdir(site):
        print("no site folder: %s (run mkdocs build first)" % site)
        return 2
    problems = check(site)
    for p in problems:
        print(p)
    print("%d reference(s) to another host" % len(problems))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
