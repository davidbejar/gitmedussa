#!/usr/bin/env python3
"""Mac measurement driver for the component trial (throwaway). Usage:
  measure.py startup <binary> [<binary> ...]   1 discarded warm-up + 10 launches each, interleaved
  measure.py idle <binary> [<binary> ...]      3 launches each, `footprint` 25 s after launch
Start-up figure: `first_frame_since_launch_ms` (launcher epoch taken just before Popen).
Env EXTRA_ARGS is appended to every launch (e.g. "--rows 10" for the trial).
Run nothing else (no builds) while it runs. Prints one JSON result per line."""
import json, os, re, statistics, subprocess, sys, time

def launch(binary, extra):
    t = int(time.time() * 1000)
    return subprocess.Popen([binary, "--launch-epoch-ms", str(t)] + extra + os.environ.get("EXTRA_ARGS", "").split(),
                            stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)

def startup(binaries):
    res = {b: [] for b in binaries}
    for rnd in range(11):  # round 0 is the discarded warm-up
        for b in binaries:
            p = launch(b, ["--bench", "startup"])
            out, _ = p.communicate(timeout=60)
            d = json.loads(out.strip().splitlines()[-1])
            if rnd > 0:
                res[b].append(d)
            time.sleep(1.0)
    for b, rs in res.items():
        a = sorted(r["first_frame_since_launch_ms"] for r in rs)
        m = sorted(r["first_frame_ms"] for r in rs)
        print(json.dumps({"binary": b, "n": len(a), "since_launch_ms": a, "median_since_launch_ms": statistics.median(a),
                          "in_main_ms": m, "median_in_main_ms": statistics.median(m)}))

def idle(binaries):
    for b in binaries:
        for i in range(3):
            p = launch(b, ["--bench", "idle", "--seconds", "30"])
            time.sleep(25)
            out = subprocess.run(["/usr/bin/footprint", "-f", "bytes", "--noCategories", str(p.pid)],
                                 capture_output=True, text=True).stdout
            m = re.search(r"Footprint: ([0-9]+) B", out)
            p.communicate(timeout=60)
            print(json.dumps({"binary": b, "run": i + 1, "footprint_bytes": int(m.group(1)) if m else None}))
            time.sleep(2)

if __name__ == "__main__":
    {"startup": startup, "idle": idle}[sys.argv[1]](sys.argv[2:])
