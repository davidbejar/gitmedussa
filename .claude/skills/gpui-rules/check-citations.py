#!/usr/bin/env python3
"""Re-check every citation in the gpui-rules skill against the pinned GPUI source.

Run after the GPUI pin changes (and after editing a rule):

    python3 -I .claude/skills/gpui-rules/check-citations.py [--gpui DIR] [--repo DIR]

A citation is a backticked `prefix:path#symbol` in SKILL.md or reference/*.md. The symbol is a
literal string that must occur in the file. Exit status 1 if any citation fails. The GPUI checkout
is found in cargo's git checkouts by the pinned revision unless --gpui is given. `repo:` and
`probe:` are read from the repository this file is in unless --repo is given (for a rule that
describes product code still on another branch).

This proves that the place exists, not that the rule about it is true: read the place.
"""
import argparse
import glob
import os
import re
import sys

PIN = "8033604e6b36262fd4548998ff5d0091d824ff37"
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, "..", "..", ".."))
# Citation prefix -> crate folder under crates/ in the GPUI repository.
CRATES = {
    "gpui": "gpui",
    "gpuiplat": "gpui_platform",
    "gpuimacros": "gpui_macros",
    "macos": "gpui_platform_macos",
    "windows": "gpui_platform_windows",
    "apple": "gpui_platform_apple",
    "direct": "gpui_renderer_d3d11",
    "scheduler": "gpui_scheduler",
}


def find_gpui():
    pattern = os.path.expanduser(f"~/.cargo/git/checkouts/gpui-*/{PIN[:7]}*")
    hits = sorted(glob.glob(pattern))
    if hits:
        return hits[0]
    sys.exit(f"GPUI checkout for {PIN} not found; pass --gpui DIR")


def main():
    parser = argparse.ArgumentParser(description="Re-check the citations of the gpui-rules skill.")
    parser.add_argument("--gpui", metavar="DIR", help="a checkout of the GPUI repository at the pin")
    parser.add_argument("--repo", metavar="DIR", default=REPO, help="a checkout of this repository")
    args = parser.parse_args()
    gpui = args.gpui or find_gpui()
    repo = args.repo
    roots = {prefix: os.path.join(gpui, "crates", crate) for prefix, crate in CRATES.items()}
    roots["gpuirepo"] = gpui
    roots["probe"] = os.path.join(repo, "spikes", "probe-gpui")
    roots["repo"] = repo
    files = [os.path.join(HERE, "SKILL.md")] + sorted(
        glob.glob(os.path.join(HERE, "reference", "*.md"))
    )
    pattern = re.compile(r"`(" + "|".join(roots) + r"):([^`#]+)#([^`]+)`")
    total = bad = 0
    loose = re.compile(r"`([a-z]+):([^` ]+#[^`]*)`")
    cache = {}
    for md in files:
        text = open(md, encoding="utf-8").read()
        for m in loose.finditer(text):
            if m.group(1) not in roots:
                bad += 1
                print(f"UNKNOWN PREFIX {os.path.relpath(md, HERE)}: {m.group(0)}")
        for m in pattern.finditer(text):
            prefix, rel, symbol = m.groups()
            total += 1
            path = os.path.normpath(os.path.join(roots[prefix], rel))
            if path not in cache:
                try:
                    cache[path] = open(path, encoding="utf-8", errors="replace").read()
                except OSError:
                    cache[path] = None
            body = cache[path]
            name = os.path.relpath(md, HERE)
            if body is None:
                bad += 1
                print(f"MISSING FILE  {name}: {prefix}:{rel}")
            elif symbol not in body:
                bad += 1
                print(f"MISSING SYMBOL {name}: {prefix}:{rel}#{symbol}")
    skill_text = open(os.path.join(HERE, "SKILL.md"), encoding="utf-8").read()
    log_text = open(os.path.join(HERE, "reference", "verification-log.md"), encoding="utf-8").read()
    rules = re.findall(r"^- \*\*([A-Z]\d+)\.", skill_text, re.M)
    for rule in rules:
        if not re.search(r"^\| %s \|" % rule, log_text, re.M):
            bad += 1
            print(f"NO EVIDENCE ROW in verification-log.md for rule {rule}")
    print(f"{len(rules)} rules in SKILL.md")
    print(f"{total} citations checked, {bad} failed (pin {PIN[:7]}, GPUI at {gpui}, repository at {repo})")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
