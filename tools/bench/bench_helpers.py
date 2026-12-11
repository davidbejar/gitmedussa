#!/usr/bin/python3
"""Helpers of bench-mac.sh for the recorded speed measurements (RECORDED, NOT GATED).

    bench_helpers.py cpu PID                      print the CPU time of a process as a JSON fragment
    bench_helpers.py iosurface PID                print the IOSurface memory of a process as a JSON fragment
    bench_helpers.py copy SRC DST                 make the throwaway copy of a dataset, print its path
    bench_helpers.py drive --sync-dir D --repo R  make the on-disk changes of the change-to-view run

Standard library only, Python 3.9 syntax (the Mac's /usr/bin/python3). The shell script stays thin
glue around these, so that they are tested (test_bench_helpers.py).
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time


class HelperError(Exception):
    """Something the script cannot go on after; the message holds no folder."""


_NUMBER = re.compile(r"^\d+$")
_SECONDS = re.compile(r"^(\d{1,2})(?:\.(\d+))?$")


def parse_ps_time(text):
    """The seconds in the TIME column of `ps` (`M:SS.cc`, `H:MM:SS.cc`, `D-H:MM:SS`), or None."""
    if not isinstance(text, str):
        return None
    text = text.strip()
    days = 0
    if "-" in text:
        head, text = text.split("-", 1)
        if not _NUMBER.match(head):
            return None
        days = int(head)
    parts = text.split(":")
    if len(parts) not in (2, 3):
        return None
    match = _SECONDS.match(parts[-1])
    if not match or int(match.group(1)) >= 60:
        return None
    seconds = float(parts[-1])
    whole = parts[:-1]
    if not all(_NUMBER.match(p) for p in whole):
        return None
    minutes = int(whole[-1])
    hours = int(whole[0]) if len(whole) == 2 else 0
    if len(whole) == 2 and minutes >= 60:
        return None
    return days * 86400 + hours * 3600 + minutes * 60 + seconds


def cpu_sample(pid):
    """The CPU time `ps` reports for `pid`, with the wall clock (ms since the Unix epoch) read just
    before and just after the call: the reading happened between them. An empty dict when the
    process is gone or `ps` says nothing usable."""
    before = time.time() * 1000
    try:
        out = subprocess.run(
            ["ps", "-o", "time=", "-p", str(int(pid))], capture_output=True, text=True, timeout=10
        )
    except (OSError, subprocess.SubprocessError, ValueError):
        return {}
    after = time.time() * 1000
    text = out.stdout.strip()
    if out.returncode != 0 or parse_ps_time(text) is None:
        return {}
    return {"cpu_time": text, "epoch_ms_before": round(before, 3), "epoch_ms_after": round(after, 3)}


_IOSURFACE_ROW = re.compile(r"^\s*(\d+) B\s+\d+ B\s+\d+ B\s+(\d+)\s+IOSurface\s*$", re.M)
_TOTAL_ROW = re.compile(r"^\s*\d+ B\s+\d+ B\s+\d+ B\s+\d+\s+TOTAL\s*$", re.M)


def parse_iosurface(text):
    """The window-buffer memory in the output of `/usr/bin/footprint -f bytes PID` (the category table):
    the dirty bytes and the number of regions of the `IOSurface` row, as the fields of a launch's memory
    sample. The row is absent when the process holds no such memory: that reads as 0 bytes and 0 regions,
    but only when the table is whole (its TOTAL row is there). Anything else gives `{}`, so a sample is
    never made up from a failed or cut-off call."""
    if not isinstance(text, str) or not _TOTAL_ROW.search(text):
        return {}
    row = _IOSURFACE_ROW.search(text)
    if row is None:
        return {"iosurface_bytes": 0, "iosurface_regions": 0}
    return {"iosurface_bytes": int(row.group(1)), "iosurface_regions": int(row.group(2))}


def iosurface_sample(pid, runner=subprocess.run):
    """The IOSurface fields for a running process, read with the categories (the idle footprint of the
    gate is read by another call, without them). `{}` when the tool fails or says nothing usable."""
    try:
        out = runner(["/usr/bin/footprint", "-f", "bytes", str(int(pid))], capture_output=True, text=True, timeout=30)
    except (OSError, subprocess.SubprocessError, ValueError):
        return {}
    if out.returncode != 0:
        return {}
    return parse_iosurface(out.stdout)


def _git_status(folder):
    """`git status --porcelain` of a folder, with no fsmonitor hook; it refreshes that folder's index."""
    out = subprocess.run(
        ["git", "-c", "core.fsmonitor=false", "status", "--porcelain"],
        cwd=folder, capture_output=True, text=True, timeout=300,
    )
    if out.returncode != 0:
        raise HelperError("git status failed in the copy")
    return out.stdout


def _inside(path, folder):
    path, folder = os.path.realpath(path), os.path.realpath(folder)
    return path == folder or path.startswith(folder + os.sep)


def make_copy(src, dst):
    """Copies the dataset `src` to `dst` for a run that changes files on disk, and returns the
    physical path of the copy. Never writes to `src`. The copy keeps file times (and is a clone on
    APFS, so it is quick and takes no room), and its index is refreshed here, so that the product's
    first status read does not have to re-hash every file. A copy that is not a clean repository is
    removed and refused."""
    if not os.path.isdir(os.path.join(src, ".git")):
        raise HelperError("the source is not a repository")
    if _inside(dst, src) or _inside(src, dst):
        # Also when the source is inside the destination or is the destination: the old copy that
        # is removed below would be the source.
        raise HelperError("the copy and the source must not be inside one another")
    if os.path.lexists(dst):
        shutil.rmtree(dst)
    copied = False
    for flags in (("-Rpc",), ("-Rp",)):
        done = subprocess.run(["cp", flags[0], src, dst], capture_output=True)
        if done.returncode == 0:
            copied = True
            break
        if os.path.lexists(dst):
            shutil.rmtree(dst, ignore_errors=True)
    if not copied:
        raise HelperError("the copy could not be made")
    try:
        if _git_status(dst).strip():
            raise HelperError("the copy is not a clean repository")
    except Exception:
        shutil.rmtree(dst, ignore_errors=True)
        raise
    return os.path.realpath(dst)


def drive(sync_dir, repo, limit_s, poll_s=0.002):
    """Answers the product's marks until it says `done`, or `limit_s` seconds are up. For each
    `ready-<i>` it reads the clock, makes the new file `gitmedussa-bench-change-<i>.txt` in `repo`
    and then publishes the reading as `t-<i>` (milliseconds since the Unix epoch, written whole by
    a rename). The reading is taken immediately before the file is made. Returns how many marks
    were answered."""
    end = time.time() + limit_s
    answered = 0
    while time.time() < end:
        if os.path.exists(os.path.join(sync_dir, "done")):
            break
        if os.path.exists(os.path.join(sync_dir, "ready-%d" % answered)):
            stamp = time.time_ns() / 1e6
            path = os.path.join(repo, "gitmedussa-bench-change-%d.txt" % answered)
            with open(path, "w") as f:
                f.write("change %d\n" % answered)
            tmp = os.path.join(sync_dir, "t-%d.tmp" % answered)
            with open(tmp, "w") as f:
                f.write("%.3f" % stamp)
            os.replace(tmp, os.path.join(sync_dir, "t-%d" % answered))
            answered += 1
            continue
        time.sleep(poll_s)
    return answered


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="command", required=True)
    cpu = sub.add_parser("cpu")
    cpu.add_argument("pid", type=int)
    copy = sub.add_parser("copy")
    copy.add_argument("src")
    copy.add_argument("dst")
    surface = sub.add_parser("iosurface")
    surface.add_argument("pid", type=int, nargs="?")
    surface.add_argument("--from-file", help="read the output of footprint from a file (for tests)")
    run = sub.add_parser("drive")
    run.add_argument("--sync-dir", required=True)
    run.add_argument("--repo", required=True)
    run.add_argument("--limit", type=float, default=300.0)
    args = parser.parse_args(argv)
    if args.command == "cpu":
        fields = cpu_sample(args.pid)
        if fields:
            print(json.dumps(fields)[1:-1])
        return 0
    if args.command == "iosurface":
        if args.from_file:
            with open(args.from_file) as f:
                fields = parse_iosurface(f.read())
        elif args.pid is not None:
            fields = iosurface_sample(args.pid)
        else:
            parser.error("iosurface needs a PID or --from-file")
        if fields:
            print(json.dumps(fields)[1:-1])
        return 0
    if args.command == "copy":
        try:
            print(make_copy(args.src, args.dst))
        except HelperError as error:
            print("bench_helpers: %s" % error, file=sys.stderr)
            return 1
        return 0
    drive(args.sync_dir, args.repo, args.limit)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
