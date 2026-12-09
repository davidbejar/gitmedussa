#!/usr/bin/python3
"""Finds result files that hold personal data: the home folder, the user name, a host or computer name.

    /usr/bin/python3 tools/bench/privacy_check.py <results-folder> --needle TEXT [--needle TEXT ...]

Prints the path of each file that holds a needle, one per line (never the needle), and exits 1 when
there is one; exits 0 when there is none. An empty needle and "/" are skipped. A needle is a fixed
string, not a pattern. Binary files are skipped.

One match is not counted: a needle that lies inside the hardware model identifier the run recorded
(`model_identifier` in machine.json, for example "MacBookPro18,3"). A host name that is also the first part of
the model identifier would otherwise match the identifier that every result holds. The identifier
is blanked out before the search, so the same name anywhere else in the file still matches.

Standard library only, Python 3.9 syntax.
"""
import json
import os
import sys


CLEAN = "privacy-check: clean"


def model_identifier(folder):
    try:
        with open(os.path.join(folder, "machine.json")) as f:
            value = json.load(f).get("model_identifier")
    except (OSError, ValueError, AttributeError):
        return None
    return value if isinstance(value, str) and value else None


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


def main(argv):
    folder, needles, args = None, [], list(argv)
    while args:
        arg = args.pop(0)
        if arg == "--needle" and args:
            needles.append(args.pop(0))
        elif folder is None and not arg.startswith("--"):
            folder = arg
        else:
            sys.stderr.write("usage: privacy_check.py <results-folder> --needle TEXT [--needle TEXT ...]\n")
            return 2
    if folder is None:
        sys.stderr.write("usage: privacy_check.py <results-folder> --needle TEXT [--needle TEXT ...]\n")
        return 2
    found = files_with_needles(folder, needles, model_identifier(folder))
    for path in found:
        print(path)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
