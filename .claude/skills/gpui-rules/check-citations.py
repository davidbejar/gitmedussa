#!/usr/bin/env python3
"""Re-check every citation in the gpui-rules skill against the pinned GPUI source.

Run after the GPUI pin changes (and after editing a rule):

    python3 -I .claude/skills/gpui-rules/check-citations.py [--zed DIR]

A citation is a backticked `prefix:path#symbol` in SKILL.md or reference/*.md. The symbol is a
literal string that must occur in the file. Exit status 1 if any citation fails. The Zed checkout
is found in cargo's git checkouts by the pinned revision unless --zed is given.
"""
import glob
import os
import re
import sys

PIN = "7ac54b354902618be46dccf90c06edffdf0b87dd"
HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.normpath(os.path.join(HERE, "..", "..", ".."))


def find_zed(argv):
    if "--zed" in argv:
        return argv[argv.index("--zed") + 1]
    home = os.path.expanduser("~")
    for pattern in (f"{home}/.cargo/git/checkouts/zed-*/{PIN[:7]}*",):
        hits = sorted(glob.glob(pattern))
        if hits:
            return hits[0]
    sys.exit(f"Zed checkout for {PIN} not found; pass --zed DIR")


def main(argv):
    zed = find_zed(argv)
    crates = os.path.join(zed, "crates")
    roots = {
        "zed": zed,
        "gpui": os.path.join(crates, "gpui"),
        "gpuiplat": os.path.join(crates, "gpui_platform"),
        "gpuimacros": os.path.join(crates, "gpui_macros"),
        "macos": os.path.join(crates, "gpui_macos"),
        "windows": os.path.join(crates, "gpui_windows"),
        "scheduler": os.path.join(crates, "scheduler"),
        "probe": os.path.join(REPO, "spikes", "probe-gpui"),
        "repo": REPO,
    }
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
    print(f"{total} citations checked, {bad} failed (pin {PIN[:7]}, Zed at {zed})")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
