#!/usr/bin/python3
"""Finds result files that hold personal data: the home folder, the user name, a host or computer name.

    /usr/bin/python3 tools/bench/privacy_check.py <results-folder> --needle TEXT [--needle TEXT ...]

Prints the path of each file that holds a needle, one per line (never the needle), and exits 1 when
there is one. When there is none it prints the line `privacy-check: clean` and exits 0; a caller
must see both before it counts the results as clean. It exits 2 for bad usage or a results folder
that is missing or not a folder. An empty needle and "/" are skipped. A needle is a fixed string,
not a pattern. Binary files are skipped.

One match is not counted: a needle that lies inside the hardware model identifier the run recorded
(`model_identifier` in machine.json, for example "MacBookPro18,3"). A host name that is also the
first part of the model identifier would otherwise match the identifier that every result holds.
The identifier is blanked out before the search, so the same name anywhere else in a file still
matches. Only a well-formed identifier is blanked (letters, digits, a comma, digits; at least 6
characters), so a damaged machine.json cannot hide a short name.

Standard library only, Python 3.9 syntax.
"""
import json
import os
import re
import sys


CLEAN = "privacy-check: clean"
IDENTIFIER_SHAPE = re.compile(r"^[A-Za-z]+[0-9]+,[0-9]+$")


def model_identifier(folder):
    try:
        with open(os.path.join(folder, "machine.json")) as f:
            value = json.load(f).get("model_identifier")
    except (OSError, ValueError, AttributeError):
        return None
    if isinstance(value, str) and len(value) >= 6 and IDENTIFIER_SHAPE.match(value):
        return value
    return None


def holds_needle(data, needles, identifier=None):
    """True when the bytes hold a needle outside the recorded model identifier."""
    if identifier:
        data = data.replace(identifier.encode("utf-8"), b"\0")
    return any(n.encode("utf-8") in data for n in needles)


def usable(needles):
    return [n for n in needles if n and n != "/"]


def files_with_needles(folder, needles, identifier=None):
    """The paths (sorted) of the text files under folder that hold a needle."""
    needles = usable(needles)
    found = []
    if not needles:
        return found
    for base, _dirs, names in os.walk(folder):
        for name in names:
            path = os.path.join(base, name)
            try:
                with open(path, "rb") as f:
                    data = f.read()
            except OSError:
                continue
            if b"\0" in data[:8192]:
                continue
            if holds_needle(data, needles, identifier):
                found.append(path)
    return sorted(found)


USAGE = "usage: privacy_check.py <results-folder> --needle TEXT [--needle TEXT ...]\n"


def main(argv):
    folder, needles, args = None, [], list(argv)
    while args:
        arg = args.pop(0)
        if arg == "--needle" and args:
            needles.append(args.pop(0))
        elif folder is None and not arg.startswith("--"):
            folder = arg
        else:
            sys.stderr.write(USAGE)
            return 2
    if folder is None:
        sys.stderr.write(USAGE)
        return 2
    if not os.path.isdir(folder):
        sys.stderr.write("privacy_check.py: the results folder is missing or not a folder\n")
        return 2
    found = files_with_needles(folder, needles, model_identifier(folder))
    for path in found:
        print(path)
    if found:
        return 1
    print(CLEAN)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
