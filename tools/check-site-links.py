#!/usr/bin/env python3
"""Fails when a link or a resource of the BUILT documentation site points to a file that is not in
the built site. Standard library only, no network. Run after `mkdocs build`:
python3 tools/check-site-links.py [--base /path/] [site folder]   (default folder: site)

Why it exists: MkDocs reports a link to a page that the site leaves out (for example the raw
benchmark folders, which `exclude_docs` keeps out) only as an INFO line, so `mkdocs build --strict`
and tools/check-doc-links.py both pass while the published link is dead. This check reads the
built HTML instead.

It reads every HTML file and checks each `href` of `a`, `link` and `area` and each `src`, `srcset`,
`poster` and `data` of the resource tags. It skips an empty value, an anchor alone and anything
with a scheme (`https:`, `mailto:`, `data:`, `tel:`, `javascript:`) or a leading `//`. For the rest
it drops the query and the fragment, decodes the percent-encoding, and resolves the path from the
page's own folder. A leading `/` is read from the site's root, or, with `--base /gitmedussa/`, from
under that path (the folder of the published address): the theme's 404 page links that way, and a
link that does not start with the base is then not in the site. A path that names a folder, with or
without the closing slash, needs an `index.html` in it. It does not check that a fragment exists in
the target page: `mkdocs build --strict` does that for links between pages. A name must match in
case, on every system.

Usage: python3 tools/check-site-links.py [--base /path/] [site folder]
"""
import os
import posixpath
import re
import sys
from html.parser import HTMLParser
from urllib.parse import unquote

SCHEME = re.compile(r"^(?:[A-Za-z][A-Za-z0-9+.-]*:|//)")
LINK_TAGS = {"a", "link", "area"}
SRC_TAGS = {"img", "script", "source", "video", "audio", "iframe", "embed", "track", "input"}


def targets(tag, attrs):
    """The (attribute, value) pairs of a tag that name a file."""
    a = dict(attrs)
    found = []
    if tag in LINK_TAGS:
        found.append(("href", a.get("href")))
    if tag in SRC_TAGS:
        found.append(("src", a.get("src")))
        for part in (a.get("srcset") or "").split(","):
            part = part.strip()
            if part:
                found.append(("srcset", part.split()[0]))
    if tag == "video":
        found.append(("poster", a.get("poster")))
    if tag == "object":
        found.append(("data", a.get("data")))
    return found


class Page(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.found = []

    def handle_starttag(self, tag, attrs):
        for attr, value in targets(tag, attrs):
            if value is not None:
                self.found.append((tag, attr, value))

    handle_startendtag = handle_starttag


def resolve(page_rel, value, base=""):
    """The site-relative path a link names, or None if it is not a file of the site (empty, an
    anchor alone, another scheme or host)."""
    value = value.strip()
    if not value or value.startswith("#") or SCHEME.match(value):
        return None
    path = unquote(re.split(r"[?#]", value, maxsplit=1)[0])
    if not path:
        return None
    if path.startswith("/"):
        if base:
            if not (path + "/").startswith(base):
                return ".."
            path = path[len(base) - 1:] if path.startswith(base) else "/"
        joined = path.lstrip("/")
    else:
        joined = posixpath.join(posixpath.dirname(page_rel), path)
    # Keep the closing slash: normpath drops it, and it tells a folder from a file.
    slash = path.endswith("/")
    normal = posixpath.normpath(joined) if joined else "."
    if normal == ".." or normal.startswith("../"):
        return ".."
    if normal == ".":
        normal = ""
    return normal + ("/" if slash and normal else "")


def exists(site, rel):
    """Whether the site holds the file, or a folder with an index.html. Every name along the path
    must match in case: the published site is served from a case-sensitive file system, and a
    macOS or Windows folder would otherwise let `About.html` find `about.html`."""
    if rel == "..":
        return False
    here = site
    for part in [p for p in rel.split("/") if p]:
        if not os.path.isdir(here) or part not in os.listdir(here):
            return False
        here = os.path.join(here, part)
    if os.path.isdir(here):
        return "index.html" in os.listdir(here) and os.path.isfile(os.path.join(here, "index.html"))
    return os.path.isfile(here)


def check(site, base=""):
    problems = []
    for dirpath, _, names in sorted(os.walk(site)):
        for name in sorted(names):
            if not name.endswith((".html", ".htm")):
                continue
            path = os.path.join(dirpath, name)
            page_rel = os.path.relpath(path, site).replace(os.sep, "/")
            page = Page()
            with open(path, encoding="utf-8", errors="replace") as f:
                page.feed(f.read())
            for tag, attr, value in page.found:
                rel = resolve(page_rel, value, base)
                if rel is not None and not exists(site, rel):
                    problems.append("%s: <%s %s=%s> is not in the site" % (page_rel, tag, attr, value.strip()))
    return problems


def main(argv):
    args = argv[1:]
    base = ""
    if args[:1] == ["--base"] and len(args) > 1:
        base = "/" + args[1].strip("/") + "/"
        args = args[2:]
    site = args[0] if args else "site"
    if not os.path.isdir(site):
        print("no site folder: %s (run mkdocs build first)" % site)
        return 2
    problems = check(site, base)
    for p in problems:
        print(p)
    print("%d link(s) to a file the site does not have" % len(problems))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
