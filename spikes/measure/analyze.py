#!/usr/bin/env python3
"""Summarise a measurement results folder (Mac or Windows) for the GPUI / Slint comparison.

    python3 analyze.py <results-dir> [<results-dir> ...] [--no-write]

Standard library only, no syntax newer than Python 3.9 (the Mac's /usr/bin/python3 is 3.9).
Everything is recomputed from the raw per-frame arrays (`frame_ms`) and the external memory
samples; the probes' own summary fields (p50_ms, over_33_ms, ...) are ignored. The definitions
are in README.md next to this file. The output never ranks the toolkits and never names a winner:
it applies each pass mark mechanically (PASS / FAIL / NOT MEASURED) and shows the numbers.

Writes summary.md and summary.json into each results folder.
"""
import json
import math
import os
import statistics
import sys

OVER_MS = 33.0
VALID_FRAME_FRACTION = 0.8
WARM_LIMIT_MS = 300.0
COLD_LIMIT_MS = 1000.0
IDLE_LIMIT_BYTES = 100000000  # strictest reading of "100 MB"
IDLE_LIMIT_MIB_BYTES = 100 * 1024 * 1024
GROWTH_LIMIT_PCT = 10.0
ON_TIME_LIMIT_PCT = 95.0
IDLE_SAMPLE_S = 25.0
GROWTH_START_S = 15.0
GROWTH_END_S = 285.0

# Scenario order for the report.
SCENARIOS = [
    "startup",
    "startup-cold",
    "scroll",
    "scroll-trivial",
    "scroll-topo",
    "scroll-stream",
    "diff-scroll",
    "select-walk",
    "idle",
    "scroll-300s",
]
FRAME_SCENARIOS = [
    "scroll",
    "scroll-trivial",
    "scroll-topo",
    "scroll-stream",
    "diff-scroll",
    "select-walk",
    "scroll-300s",
]
SKIP_FILES = {"machine.json", "summary.json", "git-cost.json"}
PLAUSIBLE_HZ = (20.0, 500.0)  # a refresh rate outside this range is treated as unknown


# ---------------------------------------------------------------------------------------------
# The arithmetic (kept tiny and tested).
# ---------------------------------------------------------------------------------------------
def percentile(sorted_vals, p):
    """Percentile index = ceil(p * n) - 1 on the sorted values."""
    n = len(sorted_vals)
    if n == 0:
        return None
    idx = int(math.ceil(round(p * n, 9))) - 1
    idx = min(max(idx, 0), n - 1)
    return sorted_vals[idx]


def slots(d, period):
    """Refresh slots an interval spans: round(d / T), halves rounded up."""
    return int(math.floor(d / period + 0.5))


def skipped(d, period):
    return max(0, slots(d, period) - 1)


def slots_on_time_pct(frame_ms, period):
    """frames / (frames + skipped) * 100, from the raw intervals."""
    n = len(frame_ms)
    if n == 0:
        return None
    sk = sum(skipped(d, period) for d in frame_ms)
    return 100.0 * n / (n + sk)


def frame_stats(frame_ms, period):
    srt = sorted(frame_ms)
    return {
        "intervals": len(frame_ms),
        "skipped_slots": sum(skipped(d, period) for d in frame_ms),
        "slots_on_time_pct": slots_on_time_pct(frame_ms, period),
        "over_33_ms": sum(1 for d in frame_ms if d > OVER_MS),
        "p50_ms": percentile(srt, 0.50),
        "p95_ms": percentile(srt, 0.95),
        "p99_ms": percentile(srt, 0.99),
        "max_ms": srt[-1] if srt else None,
    }


def growth_pct(m_start, m_end):
    if not m_start:
        return None
    return 100.0 * (m_end - m_start) / m_start


def verdict(ok):
    """PASS / FAIL / NOT MEASURED from True / False / None."""
    if ok is None:
        return "NOT MEASURED"
    return "PASS" if ok else "FAIL"


# ---------------------------------------------------------------------------------------------
# Loading.
# ---------------------------------------------------------------------------------------------
def read_json(path):
    with open(path, "r", encoding="utf-8-sig") as f:
        return json.load(f)


def read_jsonl(path):
    out = []
    with open(path, "r", encoding="utf-8-sig") as f:
        for line in f:
            line = line.strip()
            if line:
                try:
                    out.append(json.loads(line))
                except ValueError:
                    pass
    return out


def infer_variant(result):
    renderer = str(result.get("renderer", ""))
    if result.get("toolkit") != "slint":
        return "default"
    if "winit-skia" in renderer:
        return "skia"
    if "femtovg-wgpu" in renderer:
        return "femtovg-wgpu"
    if "software" in renderer and "SLINT_BACKEND" in renderer:
        return "software"
    return "default"


def infer_scenario(result, phase):
    name = result.get("scenario", "?")
    if name == "scroll":
        if result.get("trivial_rows"):
            return "scroll-trivial"
        if "topo" in str(result.get("snapshot", "")):
            return "scroll-topo"
        if float(result.get("seconds") or 0) >= 250:
            return "scroll-300s"
    if name == "startup" and phase == "cold":
        return "startup-cold"
    return name


def load_entries(root):
    """One entry per launch: manifest fields plus the parsed result (None if missing)."""
    manifest_path = os.path.join(root, "manifest.jsonl")
    entries = []
    if os.path.exists(manifest_path):
        for m in read_jsonl(manifest_path):
            e = dict(m)
            e["_has_manifest"] = True
            rel = m.get("file")
            e["result"] = None
            e["result_error"] = None
            if rel:
                path = os.path.join(root, *rel.split("/"))
                if os.path.exists(path):
                    try:
                        e["result"] = read_json(path)
                    except ValueError as exc:
                        e["result_error"] = "unreadable JSON: %s" % exc
            entries.append(e)
        return entries
    # No manifest: infer everything from the result files.
    runs = os.path.join(root, "runs")
    scan = runs if os.path.isdir(runs) else root
    for dirpath, _dirs, files in os.walk(scan):
        for fn in sorted(files):
            if not fn.endswith(".json") or fn in SKIP_FILES:
                continue
            path = os.path.join(dirpath, fn)
            try:
                res = read_json(path)
            except ValueError:
                continue
            if not isinstance(res, dict) or "toolkit" not in res:
                continue
            entries.append(
                {
                    "file": os.path.relpath(path, root).replace(os.sep, "/"),
                    "toolkit": res.get("toolkit"),
                    "variant": infer_variant(res),
                    "scenario": infer_scenario(res, None),
                    "index": None,
                    "attempt": 1,
                    "warmup": False,
                    "phase": "main",
                    "result": res,
                    "result_error": None,
                    "_has_manifest": False,
                }
            )
    return entries


# ---------------------------------------------------------------------------------------------
# Per-run analysis.
# ---------------------------------------------------------------------------------------------
def mem_primary(sample):
    """(bytes, metric name) of one memory sample: footprint, else private bytes, else RSS."""
    for key in ("footprint", "private", "rss", "working_set"):
        if sample.get(key) is not None:
            return sample[key], key
    return None, None


def pick_sample(samples, target_s, tolerance_s=6.0, label=None):
    """The sample carrying `label` (the scripts label them), else the one nearest `target_s`."""
    if label:
        for s in samples or []:
            if s.get("label") == label:
                return s
    best = None
    for s in samples or []:
        t = s.get("t_s")
        if t is None:
            continue
        if abs(t - target_s) <= tolerance_s and (best is None or abs(t - target_s) < abs(best["t_s"] - target_s)):
            best = s
    return best


def plausible_hz(v):
    try:
        v = float(v)
    except (TypeError, ValueError):
        return None
    return v if PLAUSIBLE_HZ[0] <= v <= PLAUSIBLE_HZ[1] else None


def folder_refresh(entries, machine):
    """ONE refresh rate for the whole results folder, so that both toolkits are scored against the
    same period: the most common plausible value the probes reported, else the plausible value in
    machine.json, else None (each run then estimates its own and is flagged)."""
    counts = {}
    for e in entries:
        res = e.get("result") or {}
        hz = plausible_hz(res.get("refresh_hz"))
        if hz:
            key = round(hz, 1)
            counts[key] = counts.get(key, 0) + 1
    if counts:
        return max(counts.items(), key=lambda kv: (kv[1], kv[0]))[0], "probes (most common value)"
    hz = plausible_hz((machine or {}).get("display_refresh_hz"))
    if hz:
        return hz, "machine.json"
    return None, None


def analyse_run(entry, machine, folder_hz=None, folder_hz_source=None):
    """All numbers of one launch, recomputed from raw data."""
    res = entry.get("result")
    r = {
        "file": entry.get("file"),
        "toolkit": entry.get("toolkit"),
        "variant": entry.get("variant") or "default",
        "scenario": entry.get("scenario"),
        "index": entry.get("index"),
        "attempt": entry.get("attempt"),
        "warmup": bool(entry.get("warmup")),
        "phase": entry.get("phase") or "main",
        "reasons": [],
        "warnings": [],
    }
    if r["phase"] == "cold" and r["scenario"] == "startup":
        r["scenario"] = "startup-cold"
    if entry.get("discarded"):
        r["reasons"].append("script: %s" % entry["discarded"])
    for key in ("locked_before", "locked_after"):
        if entry.get(key):
            r["reasons"].append("screen locked or display asleep (%s)" % key)
    if entry.get("frontmost_ok") is False:
        r["warnings"].append("probe was not the frontmost application early in the run")
    if res is None:
        r["reasons"].append(entry.get("result_error") or "no result file")
        return r
    if res.get("error"):
        r["reasons"].append("probe error: %s" % res["error"])
        return r
    if res.get("timed_out"):
        r["reasons"].append("timed out (window never drew or was covered)")
    if res.get("coverage_problem"):
        r["reasons"].append("coverage problem reported by the probe")
    if res.get("frames_window_inactive"):
        r["warnings"].append("window not the active window in %s frames" % res["frames_window_inactive"])
    r["first_rows_ms"] = res.get("first_rows_ms")
    r["first_rows_since_launch_ms"] = res.get("first_rows_since_launch_ms")
    ar = res.get("first_rows_after_rendering_ms")
    if ar is not None and r["first_rows_ms"] is not None and r["first_rows_since_launch_ms"] is not None:
        # Slint only: the same start-up figure taken before the buffer swap instead of after it.
        r["first_rows_pre_swap_since_launch_ms"] = r["first_rows_since_launch_ms"] - (r["first_rows_ms"] - ar)
    r["rss_bytes_at_end"] = res.get("rss_bytes_at_end")
    r["peak_rss_bytes"] = res.get("peak_rss_bytes")
    r["window"] = "%sx%s @%sx" % (res.get("window_width"), res.get("window_height"), res.get("scale_factor"))
    r["renderer"] = res.get("renderer")

    frames = res.get("frame_ms")
    if r["scenario"] in FRAME_SCENARIOS or frames:
        if not frames:
            r["reasons"].append("no frame_ms array")
        else:
            probe_hz = plausible_hz(res.get("refresh_hz"))
            hz = folder_hz
            source = folder_hz_source
            if not hz:
                hz = probe_hz
                source = "probe (this run only)"
            if not hz:
                period = statistics.median(frames)
                source = "estimated from the median interval"
                hz = 1000.0 / period if period else None
            else:
                period = 1000.0 / float(hz)
            if probe_hz and folder_hz and abs(probe_hz - folder_hz) > 0.02 * folder_hz:
                r["warnings"].append("probe reported %.1f Hz, the folder uses %.1f Hz" % (probe_hz, folder_hz))
            r["refresh_hz"] = hz
            r["refresh_source"] = source
            if source.startswith("estimated"):
                r["warnings"].append("refresh rate unknown: estimated from the run")
            r.update(frame_stats(frames, period))
            rs = res.get("render_start_ms")
            if rs:
                st = frame_stats(rs, period)
                r["rs_slots_on_time_pct"] = st["slots_on_time_pct"]
                r["rs_over_33_ms"] = st["over_33_ms"]
            expected = res.get("frames_expected")
            if expected is not None and probe_hz and hz and abs(probe_hz - hz) > 0.02 * hz:
                expected = float(expected) * float(hz) / probe_hz
            if expected is None and r["scenario"] != "select-walk" and source != "estimated from the median interval":
                seconds = res.get("seconds") or 20.0
                expected = round(float(seconds) * float(hz))
            r["frames_expected"] = expected
            if r["scenario"] == "select-walk":
                pass  # frame-driven: the frame count cannot be short
            elif expected and len(frames) < VALID_FRAME_FRACTION * float(expected):
                r["reasons"].append(
                    "frames %d below 80%% of expected %d" % (len(frames), int(round(float(expected))))
                )
    samples = entry.get("mem") or []
    r["mem_samples"] = samples
    if r["scenario"] == "idle":
        s = pick_sample(samples, IDLE_SAMPLE_S, label="idle")
        if s:
            r["idle_bytes"], r["idle_metric"] = mem_primary(s)
            r["idle_sample_t_s"] = s.get("t_s")
            r["idle_sample"] = s
    if r["scenario"] == "scroll-300s":
        a = pick_sample(samples, GROWTH_START_S, 8.0, label="growth_start")
        b = pick_sample(samples, GROWTH_END_S, 8.0, label="growth_end")
        if a and b:
            ma, metric = mem_primary(a)
            mb, _ = mem_primary(b)
            if ma and mb:
                r["mem_15s_bytes"] = ma
                r["mem_285s_bytes"] = mb
                r["growth_pct"] = growth_pct(ma, mb)
                r["growth_metric"] = metric
                r["growth_sample_times_s"] = [a.get("t_s"), b.get("t_s")]
    return r


def med_range(values):
    vals = [v for v in values if v is not None]
    if not vals:
        return None
    return {"median": statistics.median(vals), "min": min(vals), "max": max(vals), "n": len(vals)}


def analyse_dir(root):
    machine = None
    mp = os.path.join(root, "machine.json")
    if os.path.exists(mp):
        try:
            machine = read_json(mp)
        except ValueError:
            machine = None
    entries = load_entries(root)
    folder_hz, folder_src = folder_refresh(entries, machine)
    runs = [analyse_run(e, machine, folder_hz, folder_src) for e in entries]
    kind = "windows" if os.path.basename(os.path.normpath(root)).startswith("windows") else "mac"
    if machine and machine.get("kind"):
        kind = machine["kind"]
    groups = {}
    for r in runs:
        key = (r["toolkit"], r["variant"])
        groups.setdefault(key, []).append(r)
    out = {
        "results_dir": os.path.abspath(root),
        "refresh_hz_used": folder_hz,
        "refresh_hz_source": folder_src,
        "kind": kind,
        "machine": machine,
        "has_manifest": bool(entries and entries[0].get("_has_manifest")),
        "sets": [],
    }
    for (toolkit, variant), rs in sorted(groups.items(), key=lambda kv: (kv[0][1] != "default", str(kv[0]))):
        out["sets"].append(summarise_set(toolkit, variant, rs))
    gp = os.path.join(root, "git-cost.json")
    if os.path.exists(gp):
        try:
            out["git_cost"] = read_json(gp)
        except ValueError:
            out["git_cost"] = None
    return out


def summarise_set(toolkit, variant, runs):
    scen = {}
    discarded = []
    warmups = []
    for r in runs:
        if r["warmup"]:
            warmups.append(r)
            continue
        scen.setdefault(r["scenario"], {"valid": [], "discarded": []})
        if r["reasons"]:
            scen[r["scenario"]]["discarded"].append(r)
            discarded.append(r)
        else:
            scen[r["scenario"]]["valid"].append(r)
    summary = {"toolkit": toolkit, "variant": variant, "scenarios": {}, "discarded": discarded, "warmups": warmups}
    for name in SCENARIOS + sorted(set(scen) - set(SCENARIOS)):
        if name not in scen:
            continue
        v = scen[name]["valid"]
        d = scen[name]["discarded"]
        entry = {"valid_runs": len(v), "discarded_runs": len(d), "runs": v}
        if name in ("startup", "startup-cold"):
            entry["first_rows_ms"] = med_range([x.get("first_rows_ms") for x in v])
            entry["first_rows_since_launch_ms"] = med_range([x.get("first_rows_since_launch_ms") for x in v])
        if name in FRAME_SCENARIOS:
            for k in ("slots_on_time_pct", "over_33_ms", "p50_ms", "p95_ms", "p99_ms", "max_ms", "intervals", "rs_slots_on_time_pct", "rs_over_33_ms"):
                entry[k] = med_range([x.get(k) for x in v])
        if name == "idle":
            entry["idle_bytes"] = med_range([x.get("idle_bytes") for x in v])
        if name == "scroll-300s":
            entry["growth_pct"] = med_range([x.get("growth_pct") for x in v])
        summary["scenarios"][name] = entry
    summary["pass_marks"] = pass_marks(summary)
    return summary


# ---------------------------------------------------------------------------------------------
# Pass marks, applied mechanically.
# ---------------------------------------------------------------------------------------------
def pass_marks(s):
    sc = s["scenarios"]
    rows = []

    def valid(name):
        return sc.get(name, {}).get("runs", [])

    # 1. First drawn rows under 300 ms, warm.
    v = valid("startup")
    vals = [x.get("first_rows_since_launch_ms") for x in v if x.get("first_rows_since_launch_ms") is not None]
    inmain = [x.get("first_rows_ms") for x in v if x.get("first_rows_ms") is not None]
    pre = [x.get("first_rows_pre_swap_since_launch_ms") for x in v if x.get("first_rows_pre_swap_since_launch_ms") is not None]
    if vals:
        mx = max(vals)
        rows.append(
            {
                "mark": "First drawn rows under 300 ms, warm",
                "reading": "every warm startup run's first_rows_since_launch_ms < 300",
                "value": "max %.0f ms of %d runs" % (mx, len(vals)),
                "verdict": verdict(mx < WARM_LIMIT_MS),
                "also": "median %.0f ms; in-main median %s%s" % (
                    statistics.median(vals),
                    ("%.0f ms" % statistics.median(inmain)) if inmain else "n/a",
                    ("; max %.0f ms if taken before the buffer swap (Slint only)" % max(pre)) if pre else "",
                ),
                "control": "",
            }
        )
    else:
        rows.append(
            {
                "mark": "First drawn rows under 300 ms, warm",
                "reading": "every warm startup run's first_rows_since_launch_ms < 300",
                "value": "no valid startup run with a launch epoch",
                "verdict": verdict(None),
                "also": "in-main figure: %s" % (("median %.0f ms" % statistics.median(inmain)) if inmain else "n/a"),
                "control": "",
            }
        )
    # 2. Cold.
    vc = valid("startup-cold")
    cvals = [x.get("first_rows_since_launch_ms") for x in vc if x.get("first_rows_since_launch_ms") is not None]
    rows.append(
        {
            "mark": "First drawn rows under 1 s, cold",
            "reading": "every cold run's first_rows_since_launch_ms < 1000 (needs a --cold run after a reboot)",
            "value": ("max %.0f ms of %d runs" % (max(cvals), len(cvals))) if cvals else "no cold run supplied",
            "verdict": verdict((max(cvals) < COLD_LIMIT_MS) if cvals else None),
            "also": "",
            "control": "",
        }
    )
    # 3. Idle memory.
    iv = [x.get("idle_bytes") for x in valid("idle") if x.get("idle_bytes") is not None]
    metrics = sorted({x.get("idle_metric") for x in valid("idle") if x.get("idle_metric")})
    rows.append(
        {
            "mark": "Under 100 MB memory, idle",
            "reading": "external %s at 25 s of idle: every run < 100,000,000 bytes" % ("/".join(metrics) or "memory"),
            "value": ("max %.1f MB of %d runs" % (max(iv) / 1e6, len(iv))) if iv else "no memory sample",
            "verdict": verdict((max(iv) < IDLE_LIMIT_BYTES) if iv else None),
            "also": (
                "median %.1f MB; under 100 MiB: %s" % (statistics.median(iv) / 1e6, verdict(max(iv) < IDLE_LIMIT_MIB_BYTES))
                if iv
                else ""
            ),
            "control": "",
        }
    )
    # 4. Growth.
    gv = [x for x in valid("scroll-300s") if x.get("growth_pct") is not None]
    if gv:
        g = gv[0]
        rows.append(
            {
                "mark": "Under 10% growth after five minutes of scrolling",
                "reading": "(%s at 285 s - at 15 s) / at 15 s < 10%%" % g.get("growth_metric"),
                "value": "%.1f %% (%.1f MB to %.1f MB)" % (g["growth_pct"], g["mem_15s_bytes"] / 1e6, g["mem_285s_bytes"] / 1e6),
                "verdict": verdict(g["growth_pct"] < GROWTH_LIMIT_PCT),
                "also": "absolute %.1f MB" % ((g["mem_285s_bytes"] - g["mem_15s_bytes"]) / 1e6),
                "control": "",
            }
        )
    else:
        rows.append(
            {
                "mark": "Under 10% growth after five minutes of scrolling",
                "reading": "(memory at 285 s - at 15 s) / at 15 s < 10%",
                "value": "no valid scroll-300s run with both memory samples",
                "verdict": verdict(None),
                "also": "",
                "control": "",
            }
        )
    # 5 and 6. Frames.
    sv = valid("scroll")
    triv = valid("scroll-trivial")

    def trivial_text(key, fmt):
        vals = [x.get(key) for x in triv if x.get(key) is not None]
        if not vals:
            return "trivial rows: no run"
        return "trivial rows: " + fmt(vals)

    def rs_text(runs):
        vals_rs = [x.get("rs_slots_on_time_pct") for x in runs if x.get("rs_slots_on_time_pct") is not None]
        if not vals_rs:
            return ""
        return "; render-start series (secondary): min %.2f %%" % min(vals_rs)

    pcts = [x.get("slots_on_time_pct") for x in sv if x.get("slots_on_time_pct") is not None]
    if pcts:
        rows.append(
            {
                "mark": "95% of scroll frames within one screen refresh",
                "reading": "slots on time %% of every valid scroll run >= 95 (%d runs)" % len(pcts),
                "value": "min %.2f %%" % min(pcts),
                "verdict": verdict(min(pcts) >= ON_TIME_LIMIT_PCT),
                "also": "median %.2f %%, max %.2f %%%s" % (statistics.median(pcts), max(pcts), rs_text(sv)),
                "control": trivial_text("slots_on_time_pct", lambda v: "min %.2f %%, median %.2f %%" % (min(v), statistics.median(v))),
            }
        )
    else:
        rows.append(
            {
                "mark": "95% of scroll frames within one screen refresh",
                "reading": "slots on time % of every valid scroll run >= 95",
                "value": "no valid scroll run",
                "verdict": verdict(None),
                "also": "",
                "control": trivial_text("slots_on_time_pct", lambda v: "min %.2f %%" % min(v)),
            }
        )
    def rs_over_text(runs):
        vals_rs = [x.get("rs_over_33_ms") for x in runs if x.get("rs_over_33_ms") is not None]
        if not vals_rs:
            return ""
        return "; render-start series (secondary), per run: %s" % ", ".join(str(int(c)) for c in vals_rs)

    counts = [x.get("over_33_ms") for x in sv if x.get("over_33_ms") is not None]
    if counts:
        rows.append(
            {
                "mark": "None over 33 ms",
                "reading": "zero intervals over 33 ms in every valid scroll run (%d runs)" % len(counts),
                "value": "per run: %s" % ", ".join(str(int(c)) for c in counts),
                "verdict": verdict(max(counts) == 0),
                "also": "worst run %d%s" % (max(counts), rs_over_text(sv)),
                "control": trivial_text("over_33_ms", lambda v: "per run: %s" % ", ".join(str(int(c)) for c in v)),
            }
        )
    else:
        rows.append(
            {
                "mark": "None over 33 ms",
                "reading": "zero intervals over 33 ms in every valid scroll run",
                "value": "no valid scroll run",
                "verdict": verdict(None),
                "also": "",
                "control": trivial_text("over_33_ms", lambda v: "per run: %s" % ", ".join(str(int(c)) for c in v)),
            }
        )
    rows.append(
        {
            "mark": "Drag onto a row and the right-click menu work on both systems",
            "reading": "by hand: CHECKLIST.md",
            "value": "",
            "verdict": verdict(None),
            "also": "",
            "control": "",
        }
    )
    return rows


# ---------------------------------------------------------------------------------------------
# Output.
# ---------------------------------------------------------------------------------------------
def fnum(x, digits=1):
    if x is None:
        return "n/a"
    return ("%." + str(digits) + "f") % x


def mr_text(mr, digits=1, scale=1.0):
    if not mr:
        return "n/a"
    if mr["n"] == 1:
        return fnum(mr["median"] / scale, digits)
    return "%s (%s to %s)" % (fnum(mr["median"] / scale, digits), fnum(mr["min"] / scale, digits), fnum(mr["max"] / scale, digits))


def set_label(s):
    label = s["toolkit"]
    if s["variant"] != "default":
        label += " / " + s["variant"] + " (SECONDARY renderer)"
    return label


def render_markdown(result):
    kind = result["kind"]
    m = result.get("machine") or {}
    L = []
    title = "Mac" if kind == "mac" else "Windows"
    L.append("# Measurement summary: %s" % title)
    L.append("")
    L.append("Results folder: `%s`" % result["results_dir"])
    if kind != "mac":
        L.append("")
        L.append("**Indicative only.** The pass marks apply to the Mac (decision of 2026-11-30); this table applies the same arithmetic to %s data for reference." % title)
    if m.get("is_virtual_machine"):
        L.append("")
        L.append("Measured in a virtual machine: numbers are indicative only.")
    if m.get("quick"):
        L.append("")
        L.append("**QUICK RUN: validation only, not results.**")
    if not result["has_manifest"]:
        L.append("")
        L.append("No manifest.jsonl: scenarios were inferred from the result files; memory and lock checks are missing.")
    L.append("")
    if result.get("refresh_hz_used"):
        L.append("Refresh rate used for both toolkits: %.1f Hz (%s)." % (result["refresh_hz_used"], result["refresh_hz_source"]))
        L.append("")
    L.append("All figures are recomputed from raw `frame_ms` arrays and the external memory samples. This report does not rank the toolkits or name a winner.")
    L.append("")
    if m:
        L.append("## Machine")
        L.append("")
        for k in (
            "model", "computer_model", "computer_manufacturer", "os_caption", "macos_version", "os_version", "os_build",
            "cpu", "architecture", "memory_bytes", "display", "display_width", "display_height", "display_refresh_hz",
            "display_scaling_percent", "power", "power_source", "defender", "git_version", "load_average_start",
            "load_average_end", "cpu_load_percent_start", "cpu_load_percent_end", "memory_tool", "repository_commit",
            "git_cost",
        ):
            if m.get(k) is not None:
                L.append("- %s: %s" % (k, m[k]))
        L.append("")
    for s in result["sets"]:
        L.append("## %s" % set_label(s))
        L.append("")
        if s["variant"] != "default":
            L.append("SECONDARY result set: a different renderer; never mixed with the primary set.")
            L.append("")
        L.append("### Pass marks (mechanical)")
        L.append("")
        L.append("| Pass mark | Reading used | Measured | Verdict | Alternatives | Control: trivial rows |")
        L.append("|---|---|---|---|---|---|")
        for r in s["pass_marks"]:
            L.append("| %s | %s | %s | **%s** | %s | %s |" % (r["mark"], r["reading"], r["value"], r["verdict"], r["also"], r["control"]))
        L.append("")
        L.append("### Scenarios (median, range over valid runs)")
        L.append("")
        sc = s["scenarios"]
        if "startup" in sc or "startup-cold" in sc:
            L.append("| Start-up | valid / discarded | since launch ms | in-main ms |")
            L.append("|---|---|---|---|")
            for name in ("startup", "startup-cold"):
                if name in sc:
                    e = sc[name]
                    L.append("| %s | %d / %d | %s | %s |" % (name, e["valid_runs"], e["discarded_runs"], mr_text(e["first_rows_since_launch_ms"], 0), mr_text(e["first_rows_ms"], 0)))
            if s["warmups"]:
                w = s["warmups"][0]
                L.append("")
                L.append("Warm-up launch (not in the statistics): since launch %s ms, in-main %s ms." % (fnum(w.get("first_rows_since_launch_ms"), 0), fnum(w.get("first_rows_ms"), 0)))
            L.append("")
        frames = [n for n in FRAME_SCENARIOS if n in sc]
        if frames:
            L.append("| Scenario | valid / discarded | slots on time % | intervals over 33 ms (per run) | p50 ms | p95 ms | p99 ms | max ms | intervals | slots on time %, render-start series |")
            L.append("|---|---|---|---|---|---|---|---|---|---|")
            for name in frames:
                e = sc[name]
                per_run = ", ".join(str(int(x.get("over_33_ms", 0))) for x in e["runs"]) or "n/a"
                L.append(
                    "| %s | %d / %d | %s | %s | %s | %s | %s | %s | %s | %s |"
                    % (
                        name, e["valid_runs"], e["discarded_runs"], mr_text(e["slots_on_time_pct"], 2), per_run,
                        mr_text(e["p50_ms"], 2), mr_text(e["p95_ms"], 2), mr_text(e["p99_ms"], 2), mr_text(e["max_ms"], 1),
                        mr_text(e["intervals"], 0), mr_text(e.get("rs_slots_on_time_pct"), 2),
                    )
                )
            L.append("")
        if "idle" in sc or "scroll-300s" in sc:
            L.append("| Memory (external) | valid / discarded | value |")
            L.append("|---|---|---|")
            if "idle" in sc:
                e = sc["idle"]
                metrics = sorted({x.get("idle_metric") for x in e["runs"] if x.get("idle_metric")})
                L.append("| idle at 25 s (%s), MB | %d / %d | %s |" % ("/".join(metrics) or "n/a", e["valid_runs"], e["discarded_runs"], mr_text(e["idle_bytes"], 1, 1e6)))
                inproc = [x.get("rss_bytes_at_end") for x in e["runs"] if x.get("rss_bytes_at_end")]
                if inproc:
                    L.append("| idle, in-process figure at end (not used for a mark), MB | | %s |" % mr_text(med_range(inproc), 1, 1e6))
            if "scroll-300s" in sc:
                e = sc["scroll-300s"]
                for x in e["runs"]:
                    if x.get("growth_pct") is not None:
                        L.append(
                            "| five-minute run, %s at 15 s and 285 s, MB | %d / %d | %.1f to %.1f (growth %.1f %%, sample times %s s) |"
                            % (x.get("growth_metric"), e["valid_runs"], e["discarded_runs"], x["mem_15s_bytes"] / 1e6, x["mem_285s_bytes"] / 1e6, x["growth_pct"], x.get("growth_sample_times_s"))
                        )
                        peak = x.get("peak_rss_bytes")
                        if peak:
                            L.append("| five-minute run, in-process peak, MB | | %.1f |" % (peak / 1e6))
                if not any(x.get("growth_pct") is not None for x in e["runs"]):
                    L.append("| five-minute run | %d / %d | no valid run with both samples |" % (e["valid_runs"], e["discarded_runs"]))
            L.append("")
        warnings = [(r, w) for e in sc.values() for r in e["runs"] for w in r["warnings"]]
        if warnings:
            L.append("### Warnings (runs kept)")
            L.append("")
            for r, w in warnings:
                L.append("- `%s`: %s" % (r["file"], w))
            L.append("")
        L.append("### Discarded runs: %d" % len(s["discarded"]))
        L.append("")
        if s["discarded"]:
            L.append("| File | Scenario | Reasons | Frames | Slots on time % |")
            L.append("|---|---|---|---|---|")
            for r in s["discarded"]:
                L.append("| `%s` | %s | %s | %s | %s |" % (r["file"], r["scenario"], "; ".join(r["reasons"]), r.get("intervals", "n/a"), fnum(r.get("slots_on_time_pct"), 2)))
            L.append("")
        else:
            L.append("None.")
            L.append("")
    gc = result.get("git_cost")
    if gc and isinstance(gc.get("measurements"), dict):
        L.append("## Git cost (git-cost.json)")
        L.append("")
        L.append("git: %s, %s" % (gc.get("git_version"), gc.get("arch")))
        L.append("")
        L.append("| Measurement | n | p50 ms | p95 ms | p99 ms | max ms |")
        L.append("|---|---|---|---|---|---|")
        for name, v in gc["measurements"].items():
            L.append("| %s | %s | %s | %s | %s | %s |" % (name, v.get("count"), fnum(v.get("p50_ms"), 2), fnum(v.get("p95_ms"), 2), fnum(v.get("p99_ms"), 2), fnum(v.get("max_ms"), 2)))
        L.append("")
    return "\n".join(L) + "\n"


def to_jsonable(result):
    """Drop the heavy per-run data (raw arrays are never kept) and make the structure plain."""
    def clean_run(r):
        keep = {k: v for k, v in r.items() if k not in ("mem_samples", "idle_sample")}
        return keep

    out = {k: v for k, v in result.items() if k not in ("sets", "git_cost")}
    out["sets"] = []
    for s in result["sets"]:
        t = {"toolkit": s["toolkit"], "variant": s["variant"], "pass_marks": s["pass_marks"], "scenarios": {}}
        for name, e in s["scenarios"].items():
            te = {k: v for k, v in e.items() if k != "runs"}
            te["runs"] = [clean_run(r) for r in e["runs"]]
            t["scenarios"][name] = te
        t["discarded"] = [clean_run(r) for r in s["discarded"]]
        t["warmups"] = [clean_run(r) for r in s["warmups"]]
        out["sets"].append(t)
    return out


def main(argv):
    write = True
    dirs = []
    for a in argv:
        if a == "--no-write":
            write = False
        elif a in ("-h", "--help"):
            print(__doc__)
            return 0
        else:
            dirs.append(a)
    if not dirs:
        print(__doc__)
        return 2
    code = 0
    for d in dirs:
        if not os.path.isdir(d):
            print("not a folder: %s" % d, file=sys.stderr)
            code = 1
            continue
        result = analyse_dir(d)
        md = render_markdown(result)
        print(md)
        if write:
            with open(os.path.join(d, "summary.md"), "w", encoding="utf-8") as f:
                f.write(md)
            with open(os.path.join(d, "summary.json"), "w", encoding="utf-8") as f:
                json.dump(to_jsonable(result), f, indent=2, default=str)
            print("wrote %s and %s" % (os.path.join(d, "summary.md"), os.path.join(d, "summary.json")))
    return code


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
