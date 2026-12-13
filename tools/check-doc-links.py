#!/usr/bin/env python3
"""Checks that the links between the repository's Markdown files resolve. Standard library only,
no network. Run: python3 tools/check-doc-links.py [repository folder]

What it checks, in every Markdown file:
- a relative link points at a file or folder that exists, and a `#anchor` (alone or after a file)
  names a heading or an HTML id of the Markdown file it points at;
- a link to this repository's own GitHub address (`github.com/davidbejar/gitmedussa/blob|tree/main/<path>`)
  names a path that exists in the working tree.

Where it looks: every Markdown file outside `docs/`, and inside `docs/` only the files that
`mkdocs build --strict` does not see (the benchmark attempt folders) plus, for every other file,
the links that leave `docs/` or use the repository's GitHub address. Links inside the site are
the build's job. Links inside code blocks and inline code are ignored. Other web addresses are
not fetched. A relative link that climbs out of the repository's folder (`../../releases`) is a GitHub
page address and is not checked.
"""
import os
import re
import sys

REPO_URL = "https://github.com/davidbejar/gitmedussa/"
SKIP_DIRS = {".git", ".worktrees", "target", "node_modules", "site", ".venv-docs", "venv", "__pycache__"}

LINK = re.compile(r"""(?<!\\)\]\(\s*<?([^)\s>]+)>?(?:\s+(?:"[^"]*"|'[^']*'))?\s*\)""")
HTML_LINK = re.compile(r"""<(?:a|img)\b[^>]*?\b(?:href|src)\s*=\s*["']([^"']+)["']""", re.I)
REFDEF = re.compile(r"^ {0,3}\[[^\]]+\]:\s*<?(\S+?)>?(?:\s+.*)?$")
HTML_ID = re.compile(r"""\b(?:id|name)=["']([^"']+)["']""")


def markdown_files(root):
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
        for name in sorted(filenames):
            if name.endswith(".md"):
                yield os.path.join(dirpath, name)


def scrub(text):
    """The text with fenced blocks and inline code blanked out, every newline kept, so that an
    offset still gives the right line number."""
    out, fence = [], None
    for line in text.split("\n"):
        m = re.match(r"^ {0,3}(`{3,}|~{3,})", line)
        if m:
            if fence is None:
                fence = m.group(1)[0] * len(m.group(1))
            elif line.strip().startswith(fence):
                fence = None
            out.append("")
        elif fence is not None:
            out.append("")
        else:
            out.append(line)
    text = "\n".join(out)
    return re.sub(r"`+[^`]*`+", lambda m: re.sub(r"[^\n]", " ", m.group(0)), text)


def lines_outside_code(text):
    """(line number, line) for each line outside code."""
    return enumerate(scrub(text).split("\n"), 1)


def exists_exactly(root, path):
    """True when `path` exists with the exact letter case of every part, whatever the file system
    (macOS ignores case by default, Linux does not)."""
    rel = os.path.relpath(path, root)
    here = root
    for part in rel.split(os.sep):
        if part in ("", "."):
            continue
        try:
            if part not in os.listdir(here):
                return False
        except OSError:
            return False
        here = os.path.join(here, part)
    return True


def slug(heading):
    """GitHub's anchor for a heading: lower case, punctuation dropped, spaces to hyphens."""
    heading = re.sub(r"!?\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    heading = re.sub(r"[`*_~]", "", heading).strip().lower()
    heading = re.sub(r"[^\w\- ]", "", heading)
    return heading.replace(" ", "-")


_anchor_cache = {}


def anchors(path):
    if path in _anchor_cache:
        return _anchor_cache[path]
    found, seen = set(), {}
    with open(path, encoding="utf-8") as f:
        text = f.read()
    for _, line in lines_outside_code(text):
        m = re.match(r"^ {0,3}#{1,6}\s+(.*?)\s*#*\s*$", line)
        if m:
            base = slug(m.group(1))
            n = seen.get(base, 0)
            seen[base] = n + 1
            found.add(base if n == 0 else "%s-%d" % (base, n))
        found.update(HTML_ID.findall(line))
    _anchor_cache[path] = found
    return found


def links(text):
    """(line number, target) of every link: inline, reference definition, HTML a/img."""
    clean = scrub(text)
    for m in list(LINK.finditer(clean)) + list(HTML_LINK.finditer(clean)):
        yield clean.count("\n", 0, m.start(m.lastindex)) + 1, m.group(m.lastindex)
    for number, line in enumerate(clean.split("\n"), 1):
        m = REFDEF.match(line)
        if m:
            yield number, m.group(1)


def in_docs_site(root, path):
    """True for a file under docs/ that the site build reads (everything except the benchmark
    attempt folders, which mkdocs.yml excludes)."""
    rel = os.path.relpath(path, root).replace(os.sep, "/")
    return rel.startswith("docs/") and not re.match(r"docs/benchmarks/[^/]+/attempt-", rel)


def check_link(root, path, target):
    """The problem with a link, or None. `path` is the Markdown file that holds it."""
    if target.startswith(REPO_URL):
        m = re.match(r"(?:blob|tree)/main/([^#?]*)", target[len(REPO_URL):])
        if not m:
            return None
        local = os.path.join(root, m.group(1))
        return None if exists_exactly(root, local) else "GitHub address of a path that does not exist"
    if re.match(r"[A-Za-z][A-Za-z0-9+.-]*:", target) or target.startswith("//"):
        return None
    file_part, _, anchor = target.partition("#")
    file_part = file_part.split("?")[0]
    if file_part == "":
        dest = path
    else:
        base = root if file_part.startswith("/") else os.path.dirname(path)
        dest = os.path.normpath(os.path.join(base, file_part.lstrip("/") if base == root else file_part))
        if os.path.relpath(dest, root).startswith(".."):
            return None  # climbs out of the repository: a GitHub page address such as ../../releases
        if not exists_exactly(root, dest):
            return "target does not exist (names are compared letter for letter)"
        # A link from the site's own pages that stays in docs/ is checked by the site build.
        if in_docs_site(root, path) and in_docs_site(root, dest) and os.path.isfile(dest):
            return None
    if anchor and os.path.isfile(dest) and dest.endswith(".md"):
        if anchor not in anchors(dest):
            return "no heading or id '%s' in %s" % (anchor, os.path.relpath(dest, root))
    return None


def check(root):
    problems = []
    for path in markdown_files(root):
        with open(path, encoding="utf-8") as f:
            text = f.read()
        for number, target in links(text):
            if in_docs_site(root, path) and not target.startswith(REPO_URL):
                # Inside the site only links that leave docs/ matter here.
                file_part = target.partition("#")[0]
                if (file_part == "" or re.match(r"[A-Za-z][A-Za-z0-9+.-]*:", target)
                        or file_part.startswith("//")):
                    continue
                dest = os.path.normpath(os.path.join(os.path.dirname(path), file_part))
                if dest == os.path.join(root, "docs") or dest.startswith(os.path.join(root, "docs") + os.sep):
                    continue
            problem = check_link(root, path, target)
            if problem:
                problems.append("%s:%d: %s: %s" % (os.path.relpath(path, root), number, target, problem))
    return problems


def main(argv):
    root = os.path.abspath(argv[1]) if len(argv) > 1 else os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    problems = check(root)
    for p in problems:
        print(p)
    print("%d broken link(s)" % len(problems))
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
