"""Scratch tool of the drawables investigation (iteration 3, package I). Never merged.

    python3 -I tools/drawables/frames.py RESULT.json [RESULT.json ...]

Prints, per scroll result, the frame count, the median, 95th and 99th percentile and the maximum
of the frame intervals, and the share of intervals longer than 1.5 refresh intervals (late frames).
The first second of frames is skipped (start-up of the scroll).
"""
import json
import statistics
import sys


def pct(sorted_values, p):
    if not sorted_values:
        return float("nan")
    k = (len(sorted_values) - 1) * p
    lo = int(k)
    hi = min(lo + 1, len(sorted_values) - 1)
    return sorted_values[lo] + (sorted_values[hi] - sorted_values[lo]) * (k - lo)


def summary(path):
    with open(path) as f:
        r = json.load(f)
    ms = r.get("frame_ms") or []
    hz = r.get("refresh_hz") or 60.0
    interval = 1000.0 / hz
    t = 0.0
    kept = []
    for v in ms:
        t += v
        if t >= 1000.0:
            kept.append(v)
    s = sorted(kept)
    late = sum(1 for v in kept if v > 1.5 * interval)
    return {
        "status": r.get("status"),
        "hz": hz,
        "frames": len(kept),
        "median": statistics.median(s) if s else float("nan"),
        "p95": pct(s, 0.95),
        "p99": pct(s, 0.99),
        "max": s[-1] if s else float("nan"),
        "late_pct": 100.0 * late / len(kept) if kept else float("nan"),
        "fps": 1000.0 * len(kept) / sum(kept) if kept else float("nan"),
    }


if __name__ == "__main__":
    for p in sys.argv[1:]:
        s = summary(p)
        print(
            f"{p.split('/')[-1]}: status={s['status']} hz={s['hz']:.0f} frames={s['frames']} "
            f"fps={s['fps']:.1f} median={s['median']:.2f} p95={s['p95']:.2f} "
            f"p99={s['p99']:.2f} max={s['max']:.1f} late={s['late_pct']:.2f}%"
        )
