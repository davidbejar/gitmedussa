#!/usr/bin/python3
"""Turns the committed benchmark summaries into the tables and charts of docs/performance/results.md.

    tools/bench/results_tables.py                 rewrite the generated parts of docs/performance/results.md
                                                  and docs/performance/gates.md (the gate history)
    tools/bench/results_tables.py --check         change nothing; exit 1 if the page is out of date
    tools/bench/results_tables.py --stdout        print the generated part

It reads `docs/benchmarks/<label>/attempt-<n>-<stamp>/summary.json` (and `launches.jsonl`, for the
memory-growth samples) and writes only the text between the two markers of the page. Every figure is
taken from those files; before it writes, it checks each summary's own gate text ("max 242 ms, median
217 ms") against the figures it is about to print, and stops when they differ.

Standard library only, Python 3.9 syntax (the Mac's /usr/bin/python3). Tested by test_results_tables.py.
"""
import argparse
import json
import math
import os
import re
import statistics
import sys

PAGE_START = "<!-- results-tables:start -->"
PAGE_END = "<!-- results-tables:end -->"
GATES_START = "<!-- gate-history:start -->"
GATES_END = "<!-- gate-history:end -->"
GITHUB = "https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/"

ONE_RUN = ("Each point is one run on one machine. Differences between neighbouring points are not proven "
           "changes: a second run of the same build can differ by as much.")

# label of a results folder -> (name in the tables, short name in the charts)
NAMES = {
    "iteration-0": ("Iteration 0", "it0"),
    "iteration-1": ("Iteration 1", "it1"),
    "iteration-2": ("Iteration 2", "it2"),
    "iteration-2-fixes": ("Iteration 2 fix round", "it2 fix"),
    "iteration-3": ("0.3.0 (iteration 3)", "0.3.0"),
    "iteration-3-refs": ("0.3.0, refs data set", "0.3.0 refs"),
    "iteration-3-recorded": ("0.3.0, recorded only", "0.3.0 rec"),
    "iteration-3-recorded-refs": ("0.3.0, recorded only, refs data set", "0.3.0 rec refs"),
    "iteration-4": ("0.4.0 (iteration 4)", "0.4.0"),
    "iteration-4-fixes": ("0.4.1 (iteration 4 fix round)", "0.4.1"),
    "iteration-5": ("0.5.0 (iteration 5)", "0.5.0"),
    "iteration-5-fixes": ("0.5.1 (iteration 5 fix round)", "0.5.1"),
    "iteration-6": ("0.6.0 (iteration 6)", "0.6.0"),
    "iteration-6-fixes": ("0.6.1 (iteration 6 fix round)", "0.6.1"),
    "iteration-6.2-baseline": ("0.6.1, baseline of round 0.6.2", "0.6.1 base"),
    "iteration-6.2": ("0.6.2", "0.6.2"),
    "iteration-7-baseline": ("0.6.2, baseline of iteration 7", "0.6.2 base"),
    "iteration-7": ("0.7.0 (iteration 7)", "0.7.0"),
    "shaders-runtime": ("0.6.2, shaders compiled at run time (comparison)", "shaders rt"),
    "shaders-aot": ("Shaders compiled ahead of time (comparison)", "shaders aot"),
}

# Labels of runs made to compare two builds, not to record a version's result: they stay in the index
# (kind "comparison") and are in no table or chart. The shaders comparison of 2026-12-31
# (docs/benchmarks/shaders-comparison.md).
COMPARISONS = ("shaders-runtime", "shaders-aot")


# A baseline: a run of the previous version made for one round, on the same day as the round's own run, and compared with
# it on medians (the maintainer's decision of 2027-01-01, for rounds after 0.6.2). Label of the baseline -> label of the
# round's own run. It has its own rows in the tables; it is not the release's recorded result, and analyze.py takes it as
# the previous result of that one label and of no other.
BASELINES = {"iteration-7-baseline": "iteration-7"}


# A label with several official runs: the folder that is its recorded result. The other runs of the label
# stay in the index (kind "extra") and are in no table or chart. Iteration 6: the first official run, on the
# commit 0db89f31. Two later official runs were made on the left panel cache, which was then reverted; the
# product code now on the iteration branch is not the code of those two (see docs/project/iterations/iteration-6.md).
PINNED = {
    "iteration-6": "iteration-6/attempt-1-20261215T200551Z",
}


# (label of a results folder, gate id) -> a note on that figure of that run: its row is marked, and the note is written
# under the figure's table and in the caption of its chart. The maintainer asked on 2027-01-01 for one on 0.6.2's idle
# memory (docs/project/iterations/round-0-6-2.md).
NOTES = {
    ("iteration-6.2", "idle_memory"): (
        "the rise from about 80 to 94 MB is a third window drawable (one more window buffer, 16.6 MB), held in every idle "
        "reading with a repository loaded; this figure's runs of 0.6.1 held two. The worst run is 94.0 MB against 80.1 MB "
        "in 0.6.1, and 44.1 against 46.8 MB without the window buffers. The cause of the third drawable is not established; "
        "see [round 0.6.2](../project/iterations/round-0-6-2.md)."),
}
NOTE_FIGURES = ("first_rows", "idle_memory", "memory_growth")  # the gate figures: each has a table and a chart
MARKS = ("\u2020", "\u2021", "\u00a7", "\u00b6")  # one for each noted run of a figure, in the order of the runs


class UnknownLabel(Exception):
    """A results folder has a label that NAMES does not know."""


class PageError(Exception):
    """The page cannot be updated."""


# ---------------------------------------------------------------------------------------------------
# Reading the results
# ---------------------------------------------------------------------------------------------------

def get(data, *keys):
    """data[k1][k2]... or None when any step is missing or not a dict."""
    for key in keys:
        if not isinstance(data, dict) or key not in data:
            return None
        data = data[key]
    return data


def kind_of(summary):
    if summary.get("recorded_only"):
        return "recorded-only"
    if not summary.get("official"):
        return "unofficial"
    name = get(summary, "dataset", "name")
    if name is None:
        return "empty-window"
    if name == "synthetic-100k":
        return "gated"
    return "refs"


def load_runs(root, pinned=None):
    """Every results folder under root, oldest start first (not folder name: iteration-2-fixes sorts
    before iteration-2 by name and after it by time)."""
    runs = []
    for label in sorted(os.listdir(root)):
        base = os.path.join(root, label)
        if not os.path.isdir(base):
            continue
        for attempt in sorted(os.listdir(base)):
            path = os.path.join(base, attempt, "summary.json")
            if not os.path.isfile(path):
                continue
            with open(path) as f:
                summary = json.load(f)
            launches = []
            lpath = os.path.join(base, attempt, "launches.jsonl")
            if os.path.isfile(lpath):
                with open(lpath) as f:
                    launches = [json.loads(line) for line in f if line.strip()]
            runs.append({
                "id": "%s/%s" % (label, attempt),
                "label": summary.get("label", label),
                "attempt": summary.get("attempt", 1),
                "start_utc": summary["start_utc"],
                "kind": kind_of(summary),
                "dataset": get(summary, "dataset", "name"),
                "summary": summary,
                "launches": launches,
            })
    if pinned is None:
        pinned = PINNED
    for r in runs:
        pin = pinned.get(r["label"])
        if pin and r["kind"] == "gated" and r["id"] != pin and any(o["id"] == pin for o in runs):
            r["kind"] = "extra"
    for r in runs:
        if r["label"] in COMPARISONS:
            r["kind"] = "comparison"
    for r in runs:
        if r["label"] not in NAMES:
            raise UnknownLabel("the results folder %s has the label %r, which NAMES in tools/bench/results_tables.py "
                               "does not know: add its name and its short chart label there" % (r["id"], r["label"]))
        r["folders_in_label"] = len([o for o in runs if o["label"] == r["label"] and o["kind"] != "extra"])
    runs.sort(key=lambda r: r["start_utc"])
    return runs


def summary_url(run):
    return GITHUB + run["id"] + "/summary.md"


def json_url(run):
    return GITHUB + run["id"] + "/summary.json"


def row_label(run):
    name = NAMES[run["label"]][0]
    if run["kind"] == "extra":
        name += ", extra run of %s" % run["start_utc"][:10]
    elif run.get("folders_in_label", 1) > 1:
        name += ", attempt %d" % run["attempt"]
    return name


def short_label(run):
    name = NAMES[run["label"]][1]
    if run.get("folders_in_label", 1) > 1:
        name += " a%d" % run["attempt"]
    return name


def run_cell(run):
    return "[%s](%s)" % (row_label(run), summary_url(run))


def date_of(run):
    return run["start_utc"][:10]


def of_kind(runs, *kinds):
    return [r for r in runs if r["kind"] in kinds]


def gated(runs):
    return of_kind(runs, "gated")


def dataset_key(run):
    return run["dataset"] or "synthetic-100k"


def first_rows_stat(run):
    return get(run["summary"], "figures", "first-rows@%s" % dataset_key(run), "first_rows_since_launch_ms")


def idle_stat(run):
    return get(run["summary"], "figures", "idle@%s" % dataset_key(run), "footprint_bytes")


def frame_stat(run):
    return get(run["summary"], "figures", "scroll@%s" % dataset_key(run), "frame_ms")


def gate(run, gate_id):
    for g in run["summary"].get("gates") or []:
        if g.get("id") == gate_id:
            return g
    return None


def limit_of(run, gate_id):
    """The limit of this run's own summary, as a number (300 or 350 ms; 100 or 120 MB; 10 per cent)."""
    g = gate(run, gate_id)
    match = re.search(r"under (\d+)", (g or {}).get("limit", ""))
    return int(match.group(1)) if match else None


def gate_status(run, gate_id):
    g = gate(run, gate_id)
    return g["status"] if g else "-"


def growth_of(run):
    """(start bytes, end bytes, percent) from the growth samples of the valid scroll launch, or None."""
    valid = [l for l in run["launches"]
             if l.get("scenario") == "scroll" and not l.get("warmup") and l.get("discarded") is None]
    if not valid:
        return None
    samples = dict((s.get("label"), s.get("footprint_bytes")) for s in valid[-1].get("mem", []))
    start, end = samples.get("growth_start"), samples.get("growth_end")
    if not start or end is None:
        return None
    return start, end, (end - start) / float(start) * 100.0


# ---------------------------------------------------------------------------------------------------
# Formatting
# ---------------------------------------------------------------------------------------------------

def f0(x):
    return "-" if x is None else "%.0f" % x


def f1(x):
    return "-" if x is None else "%.1f" % x


def f2(x):
    return "-" if x is None else "%.2f" % x


def mb(x):
    return "-" if x is None else "%.1f" % (x / 1e6)


def spread(stat, fmt=f1, scale=1.0):
    """'median (min to max)', or '-'."""
    if not stat:
        return "-"
    parts = [fmt(stat[k] / scale) for k in ("median", "min", "max")]
    return "%s (%s to %s)" % tuple(parts)


def median_of(stat, scale=1.0):
    return None if not stat else stat["median"] / scale


def thousands(n):
    return "-" if n is None else "{:,}".format(int(n))


def table(header, rows):
    out = ["| " + " | ".join(header) + " |", "|" + "|".join("---" for _ in header) + "|"]
    for row in rows:
        out.append("| " + " | ".join(row) + " |")
    return "\n".join(out)


# ---------------------------------------------------------------------------------------------------
# Tables
# ---------------------------------------------------------------------------------------------------

def load_at_start(summary):
    """The one-minute load average at the start of the run, as the summary has it, or '-'."""
    match = re.search(r"[\d.]+", get(summary, "conditions", "load_average_start") or "")
    return match.group(0) if match else "-"


def index_table(runs):
    rows = []
    for r in runs:
        s = r["summary"]
        kind = {"gated": "gates, 100,000-commit data set", "empty-window": "empty window (no repository yet)",
                "refs": "refs data set, recorded not gated", "recorded-only": "recorded measurements only",
                "unofficial": "not an official run (left out of the tables below)",
                "comparison": "official run of a comparison of two builds, not a version's result (left out of the tables below)",
                "extra": "gates, 100,000-commit data set; official run of the same label, not the recorded result (left out of the tables below)"}[r["kind"]]
        if r["kind"] == "recorded-only" and r["dataset"] == "synthetic-100k-refs":
            kind = "recorded measurements only, refs data set"
        rows.append([run_cell(r), date_of(r), "`%s`" % s["conditions"]["git_commit"][:7], kind,
                     "yes" if s.get("official") else "no", load_at_start(s), s["verdict"],
                     "[summary.json](%s)" % json_url(r)])
    return table(["Run (summary)", "Date (UTC)", "Commit", "What it is", "Official", "Load average at start (1 min)",
                  "Verdict", "Raw data"], rows)


def noted(runs, figure, notes=None):
    """{label: (mark, note text)} of the gate runs that have a note on this figure."""
    notes = NOTES if notes is None else notes
    unknown = sorted(set(key[1] for key in notes) - set(NOTE_FIGURES))
    if unknown:
        raise PageError("NOTES has a note on %s, which no table shows: use one of %s" % (", ".join(unknown), ", ".join(NOTE_FIGURES)))
    labels = []
    for r in gated(runs):
        if (r["label"], figure) in notes and r["label"] not in labels:
            labels.append(r["label"])
    if len(labels) > len(MARKS):
        raise PageError("%d runs have a note on %s and MARKS has %d marks: add one" % (len(labels), figure, len(MARKS)))
    return dict((label, (MARKS[i], notes[(label, figure)])) for i, label in enumerate(labels))


def note_lines(runs, figure, notes=None):
    """'MARK name: note' for each noted run, oldest first."""
    found = noted(runs, figure, notes)
    return ["%s %s: %s" % (mark, NAMES[label][0], text)
            for label, (mark, text) in sorted(found.items(), key=lambda item: MARKS.index(item[1][0]))]


def marked(text, run, marks):
    """The text with the run's mark behind it, or as it is."""
    return "%s %s" % (text, marks[run["label"]][0]) if run["label"] in marks else text


def scroll_median(run, figure):
    """The median over the 90-second launches of one frame figure, or None."""
    return median_of(get(run["summary"], "scroll_frames", "figures", figure))


# (name, the run's figure as a median, how it is printed) of the comparison with a baseline
BASELINE_FIGURES = (
    ("First rows, warm start (ms)", lambda r: median_of(first_rows_stat(r)), f0),
    ("Idle memory, repository open (MB)", lambda r: median_of(idle_stat(r), 1e6), f1),
    ("Scroll frames p95, median of the launches (ms)", lambda r: scroll_median(r, "p95"), f1),
    ("Scroll frames p99, median of the launches (ms)", lambda r: scroll_median(r, "p99"), f1),
)


def baseline_pairs(runs):
    """(run, baseline) for each gate run that has a baseline: the latest one started before it, as analyze.py takes it."""
    out = []
    for r in gated(runs):
        bases = [b for b in gated(runs) if BASELINES.get(b["label"]) == r["label"] and b["start_utc"] < r["start_utc"]]
        if bases:
            out.append((r, bases[-1]))
    return out


def baseline_table(runs):
    """Each round's run beside its baseline, figure by figure on medians; the empty string when there is no pair."""
    rows = []
    for run, base in baseline_pairs(runs):
        for name, figure, fmt in BASELINE_FIGURES:
            before, now = figure(base), figure(run)
            change = "%+.1f %%" % ((now - before) / before * 100.0) if before and now is not None else "-"
            rows.append([run_cell(run), run_cell(base), name, fmt(before), fmt(now), change])
    if not rows:
        return ""
    return table(["Run", "Baseline", "Figure", "Median of the baseline", "Median of the run", "Change"], rows)


def first_rows_table(runs, notes=None):
    rows = []
    marks = noted(runs, "first_rows", notes)
    for r in gated(runs):
        st = first_rows_stat(r)
        limit = limit_of(r, "first_rows")
        rows.append([run_cell(r), date_of(r), "under %s ms" % limit if limit else "-",
                     f0(median_of(st)), f0(st["max"] if st else None),
                     marked(gate_status(r, "first_rows"), r, marks)])
    return table(["Run", "Date", "Limit then", "Median (ms)", "Worst of 10 (ms)", "Gate"], rows)


def level_of(run):
    runs = get(run["summary"], "window_buffers", "runs") or []
    levels = sorted(set(w["level"] for w in runs if w.get("scenario") == "idle-repo" and w.get("level")))
    return "/".join(levels) if levels else "not recorded"


def idle_table(runs, notes=None):
    rows = []
    marks = noted(runs, "idle_memory", notes)
    for r in gated(runs):
        st = idle_stat(r)
        limit = limit_of(r, "idle_memory")
        rows.append([run_cell(r), date_of(r), "under %s MB" % limit if limit else "-",
                     mb(median_of(st)), mb(st["max"] if st else None), level_of(r),
                     marked(gate_status(r, "idle_memory"), r, marks)])
    return table(["Run", "Date", "Limit then", "Median (MB)", "Worst of 3 (MB)", "Window buffer level", "Gate"], rows)


def growth_table(runs, notes=None):
    rows = []
    marks = noted(runs, "memory_growth", notes)
    for r in gated(runs):
        g = growth_of(r)
        limit = limit_of(r, "memory_growth")
        rows.append([run_cell(r), date_of(r), mb(g[0] if g else None), mb(g[1] if g else None),
                     "%.1f %%" % g[2] if g else "-", "under %s %%" % limit if limit else "-",
                     marked(gate_status(r, "memory_growth"), r, marks)])
    return table(["Run", "Date", "At 15 s (MB)", "At 285 s (MB)", "Growth", "Limit then", "Gate"], rows)


def startup_table(runs):
    rows = []
    for r in of_kind(runs, "empty-window", "gated"):
        s = r["summary"]
        rows.append([run_cell(r), date_of(r), spread(get(s, "figures", "startup", "first_frame_ms")),
                     spread(get(s, "figures", "idle", "footprint_bytes"), mb_fmt)])
    return table(["Run", "Date", "Empty window to first frame, from `main`: median (min to max), ms",
                  "Idle footprint of the empty window: median (min to max), MB"], rows)


def mb_fmt(x):
    return "-" if x is None else "%.1f" % (x / 1e6)


def frames_table(runs):
    rows = []
    for r in gated(runs):
        fr = frame_stat(r)
        if fr:
            rows.append([run_cell(r), date_of(r), thousands(fr["n"]), f1(fr["median"]), f1(fr["p95"]), f1(fr["p99"]),
                         f1(fr["max"]), "%s (%.1f %%)" % (thousands(fr["over_16_67"]), fr["over_16_67_pct"])])
        else:
            rows.append([run_cell(r), date_of(r)] + ["-"] * 6)
    return table(["Run", "Date", "Frames", "Median (ms)", "p95 (ms)", "p99 (ms)", "Longest (ms)", "Over 16.67 ms"], rows)


def frames_median_table(runs):
    """The frame timing of the five 90-second scroll launches (fix round 0.6.1, ADR-0131): per figure the median of the
    launches and the lowest and highest. Only the runs that have it get a row; the empty string when none does, so the
    page of a set of results from before it is exactly what it was."""
    rows = []
    for r in gated(runs):
        sec = get(r["summary"], "scroll_frames")
        figures = sec.get("figures") if isinstance(sec, dict) and sec.get("status") == "RECORDED" else None
        if not figures:
            continue
        launches = "%s of %s" % (sec.get("valid"), sec.get("planned") if sec.get("planned") is not None else "?")
        if sec.get("complete") is False:
            launches += " (incomplete)"
        rows.append([run_cell(r), date_of(r), launches] + [spread(figures.get(k)) for k in
                    ("median", "p95", "p99", "max", "over_8_33_pct", "over_16_67_pct")])
    if not rows:
        return ""
    return table(["Run", "Date", "Launches that count", "Median (ms)", "p95 (ms)", "p99 (ms)", "Longest (ms)",
                  "Over 8.33 ms (%)", "Over 16.67 ms (%)"], rows)


def frames_median_blocks(runs):
    """The paragraph and the table of the median of the 90-second launches, or nothing when no run has them."""
    text = frames_median_table(runs)
    if not text:
        return []
    return ["From 0.6.1 a run also makes five scroll launches of 90 s, for the frame timing, because one launch varies by more "
            "than the effects being measured. Each figure below is taken per launch and shown as the median of the launches "
            "with the lowest and the highest in brackets. The table above stays the one 300 s launch, so that older and "
            "newer runs can be compared like for like, but not across the GPUI move of 0.6.2: the scroll-frame series starts again "
            "there, so the figures of 0.6.1 and earlier are not comparable with those of 0.6.2 and later (the maintainer's "
            "decision of 2027-01-01). A run's first median of the launches has no like-for-like figure "
            "before it: the 0.6.0 figures come from one launch. Runs that did not make the launches have no row here. "
            "\"Over 8.33 ms\" is a share of frames, and a perfect 120 Hz interval prints as 8.333 and counts as over the mark.",
            text]


def diff_table(runs):
    rows = []
    for r in of_kind(runs, "gated"):
        t = get(r["summary"], "diff", "times")
        if not t:
            rows.append([run_cell(r), date_of(r)] + ["-"] * 7)
            continue
        m = lambda k: f1(median_of(t.get(k)))
        rows.append([run_cell(r), date_of(r), m("list_ms"), m("counts_ms"), m("cached_list_ms"), m("typical_first_lines_ms"),
                     m("near_limit_first_lines_ms"), m("forced_toolarge_ms"), m("forced_first_lines_ms")])
    return table(["Run", "Date", "Changed-file list, from Git (ms)", "Line counts, from Git (ms)", "List, from the cache (ms)",
                  "Click to rows, typical file (ms)", "Click to rows, file at the limit (ms)",
                  "Click to \"too large\" panel (ms)", "\"Load anyway\" to rows, 200,000 lines (ms)"], rows)


def diff_memory_table(runs):
    rows = []
    for r in of_kind(runs, "gated"):
        m = get(r["summary"], "diff", "memory", "footprint")
        if not m:
            rows.append([run_cell(r), date_of(r)] + ["-"] * 5)
            continue
        opened, closed = m["open"], m["closed"]
        growth = (opened[-1] - opened[0]) / float(opened[0]) * 100.0
        rows.append([run_cell(r), date_of(r), mb(m["before"]), "%s to %s" % (mb(opened[0]), mb(opened[-1])),
                     "%s to %s" % (mb(closed[0]), mb(closed[-1])), "%+.1f %%" % growth,
                     "%+.1f %%" % ((closed[-1] - m["before"]) / float(m["before"]) * 100.0)])
    return table(["Run", "Date", "Before any diff (MB)", "Diff open, first to last of 5 cycles (MB)",
                  "Diff closed, first to last of 5 cycles (MB)", "Open, last against first", "Closed, last against before"], rows)


def refresh_table(runs):
    rows = []
    for r in of_kind(runs, "gated", "recorded-only"):
        if r["dataset"] != "synthetic-100k":
            continue
        rec = get(r["summary"], "recorded") or {}
        view = get(rec, "change_to_view", "view")
        state = get(rec, "change_to_view", "state")
        cpu = get(rec, "idle_cpu", "percent")
        rows.append([run_cell(r), date_of(r), spread(view), f1(median_of(state)), f2(median_of(cpu))])
    return table(["Run", "Date", "Change on disk to the view: median (min to max), ms", "To the state, median (ms)",
                  "Idle processor, watcher on, median (% of one core)"], rows)


def search_table(runs):
    rows = []
    for r in gated(runs):
        s = get(r["summary"], "recorded", "search")
        if not s:
            rows.append([run_cell(r), date_of(r), "-", "-", "-", "-"])
            continue
        rows.append([run_cell(r), date_of(r), spread(get(s, "common", "ms")), thousands(get(s, "common", "matches")),
                     f1(median_of(get(s, "none", "ms"))), f0(median_of(get(s, "common", "slices")))])
    return table(["Run", "Date", "\"the\": median (min to max), ms", "Matches of \"the\"", "\"zzqx\" (no match), median (ms)",
                  "Slices for \"the\""], rows)


def tabs_table(runs):
    rows = []
    for r in gated(runs):
        rec = get(r["summary"], "recorded") or {}
        tabs = get(rec, "idle_tabs", "footprint_bytes")
        restored = get(rec, "first_rows_restored", "since_launch_ms")
        rows.append([run_cell(r), date_of(r), mb(median_of(tabs)), mb(tabs["max"] if tabs else None),
                     f1(median_of(get(rec, "idle_tabs", "loaded_ms"))), spread(restored)])
    return table(["Run", "Date", "Three tabs idle: median (MB)", "Worst of 3 (MB)", "Opening the two other tabs, median (ms)",
                  "First rows with three restored tabs: median (min to max), ms"], rows)


def history_table(runs):
    rows = []
    for r in gated(runs):
        h = get(r["summary"], "recorded", "history")
        if not h:
            rows.append([run_cell(r), date_of(r)] + ["-"] * 7)
            continue
        t = h["times"]
        mem = get(h, "memory", "footprint_bytes")
        rows.append([run_cell(r), date_of(r), f1(median_of(t["first_entry_ms"])), f1(median_of(t["list_complete_ms"])),
                     f1(median_of(t["text_ms"])), f1(median_of(t["first_blame_ms"])), f1(median_of(t["blame_complete_ms"])),
                     spread(mem, mb_fmt), spread(get(h, "lane_lookup", "ms"))])
    return table(["Run", "Date", "First history entry (ms)", "Full history list (ms)", "Text of the file (ms)",
                  "First blame result (ms)", "Complete blame (ms)", "Idle with history open: median (min to max), MB",
                  "Lane-colour lookup of the blamed commits: median (min to max), ms"], rows)


def hide_table(runs):
    rows = []
    for r in gated(runs):
        steps = get(r["summary"], "recorded", "hide_solo", "steps")
        if not steps:
            rows.append([run_cell(r), date_of(r)] + ["-"] * 4)
            continue
        rows.append([run_cell(r), date_of(r)] + [spread(get(steps, key, "frame_ms")) for key in
                                                 ("hide", "solo", "show_all_after_hide", "show_all_after_solo")])
    return table(["Run", "Date", "Hide: median (min to max), ms", "Solo: median (min to max), ms",
                  "Show all after a hide: median (min to max), ms", "Show all after a solo: median (min to max), ms"], rows)


def hide_memory_table(runs):
    rows = []
    for r in gated(runs):
        h = get(r["summary"], "recorded", "hide_solo")
        if not h or h.get("status") != "RECORDED":
            rows.append([run_cell(r), date_of(r)] + ["-"] * 5)
            continue
        mem = h.get("memory") or {}
        rows.append([run_cell(r), date_of(r), "`%s`" % h["branch"], thousands(h.get("rows_removed")),
                     thousands(mem.get("rows_shown")), thousands(h.get("rows_total")), spread(mem.get("footprint_bytes"), mb_fmt)])
    return table(["Run", "Date", "Branch", "Rows removed by its hide", "Rows shown, a branch soloed", "Rows in all",
                  "Idle with a branch soloed: median (min to max), MB"], rows)


GROUPS = (("idle", "Idle, empty window"), ("idle-repo", "Idle, 100,000-commit repository (the memory gate)"),
          ("idle-tabs", "Idle, three tabs"), ("history", "Idle, history and blame open"),
          ("hide-solo", "Idle, a branch soloed"))


def window_buffer_table(runs):
    rows = []
    for r in gated(runs):
        wb = get(r["summary"], "window_buffers", "runs")
        if not wb:
            continue
        for scenario, title in GROUPS:
            members = [w for w in wb if w.get("scenario") == scenario]
            if not members:
                continue
            foot = statistics.median([w["footprint_bytes"] for w in members])
            surf = sorted(set(w["iosurface_bytes"] for w in members))
            drawables = sorted(set(str(w["drawables"]) for w in members))
            levels = sorted(set(w["level"] for w in members))
            rows.append([run_cell(r), title, mb(foot), "/".join(mb(s) for s in surf), "/".join(drawables), "/".join(levels)])
    return table(["Run", "Group of runs", "Footprint, median (MB)", "IOSurface (MB)", "Drawables", "Level"], rows)


def refs_table(runs):
    rows = []
    for r in of_kind(runs, "refs"):
        st, idle = first_rows_stat(r), idle_stat(r)
        g = growth_of(r)
        rows.append([run_cell(r), date_of(r), f0(median_of(st)), f0(st["max"] if st else None), mb(median_of(idle)),
                     mb(idle["max"] if idle else None), "%.1f %%" % g[2] if g else "-"])
    return table(["Run", "Date", "First rows, median (ms)", "Worst (ms)", "Idle, median (MB)", "Worst (MB)", "Growth after 5 min"], rows)


def ahead_table(runs):
    rows = []
    for r in of_kind(runs, "recorded-only"):
        a = get(r["summary"], "recorded", "ahead_behind")
        if not a:
            continue
        tracked = a.get("tracked_branches")
        if a.get("status") == "NOT APPLICABLE":
            rows.append([run_cell(r), date_of(r), thousands(tracked), "not applicable (no branch has an upstream)", "-"])
        else:
            rows.append([run_cell(r), date_of(r), thousands(tracked), f1(median_of(a.get("step_ms"))),
                         ", ".join(a.get("modes") or []) or "-"])
    return table(["Run", "Date", "Local branches with an upstream", "Step time, median (ms)", "Mode"], rows)


def gate_cell(run, gate_id):
    """'PASS: worst 242 ms of under 350 ms', or just the status when the run has no figure."""
    status = gate_status(run, gate_id)
    limit = limit_of(run, gate_id)
    if limit is None or status not in ("PASS", "FAIL", "RECORDED"):
        return status
    if gate_id == "first_rows":
        st = first_rows_stat(run)
        figure = "worst %s ms of under %d ms" % (f0(st["max"]), limit) if st else None
    elif gate_id == "idle_memory":
        st = idle_stat(run)
        figure = "worst %s MB of under %d MB" % (mb(st["max"]), limit) if st else None
    else:
        g = growth_of(run)
        figure = "%.1f %% of under %d %%" % (g[2], limit) if g else None
    return "%s: %s" % (status, figure) if figure else status


def gate_history_table(runs):
    rows = []
    for r in of_kind(runs, "empty-window", "gated", "refs"):
        s = r["summary"]
        rows.append([run_cell(r), date_of(r), str(r["attempt"]), gate_cell(r, "first_rows"), gate_cell(r, "idle_memory"),
                     gate_cell(r, "memory_growth"), s["verdict"]])
    return table(["Run", "Date", "Attempt", "First rows", "Idle memory", "Growth", "Verdict"], rows)


# ---------------------------------------------------------------------------------------------------
# Charts (Mermaid xychart-beta; the site vendors Mermaid 11.17.2, which has it)
# ---------------------------------------------------------------------------------------------------

def nice_bounds(values):
    lo, hi = min(values), max(values)
    pad = max((hi - lo) * 0.15, 1.0)
    return int(math.floor(lo - pad)), int(math.ceil(hi + pad))


def chart(title, ylabel, categories, series, zero=False):
    """A Mermaid line chart: one `line` for each list of numbers, in the order given. With `zero` the
    vertical axis starts at 0."""
    flat = [v for s in series for v in s]
    lo, hi = nice_bounds(flat)
    if zero:
        lo = 0
    for s in series:
        assert len(s) == len(categories), "a series has %d points for %d categories" % (len(s), len(categories))
    lines = ["```mermaid", "xychart-beta", '    title "%s"' % title,
             "    x-axis [%s]" % ", ".join('"%s"' % c for c in categories),
             '    y-axis "%s" %d --> %d' % (ylabel, lo, hi)]
    for s in series:
        lines.append("    line [%s]" % ", ".join("%.1f" % v for v in s))
    lines.append("```")
    return "\n".join(lines) + "\n"


def axis_note(block):
    """The sentence a chart's caption needs when its vertical axis does not start at zero, else ''."""
    match = re.search(r'y-axis "[^"]*" (-?\d+)', block)
    if match and int(match.group(1)) != 0:
        return "The vertical axis of this chart does not start at zero."
    return ""


def with_limit(rows, limit_series, gate_id):
    """The limit of each run's own summary as one more series, or nothing when any run has none."""
    limits = [limit_of(r, gate_id) for r in rows]
    if any(l is None for l in limits):
        return limit_series
    return limit_series + [[float(l) for l in limits]]


def charts(runs, notes=None):
    out = {}
    g = gated(runs)

    def categories(figure, rows):
        marks = noted(runs, figure, notes)
        return [marked(short_label(r), r, marks) for r in rows]
    rows = [r for r in g if first_rows_stat(r)]
    cats = categories("first_rows", rows)
    out["first_rows"] = chart("First rows drawn, warm start (ms)", "ms", cats, with_limit(rows, [
        [median_of(first_rows_stat(r)) for r in rows], [first_rows_stat(r)["max"] for r in rows]], "first_rows"), zero=True)
    rows = [r for r in g if idle_stat(r)]
    cats = categories("idle_memory", rows)
    out["idle"] = chart("Idle memory with the repository open (MB)", "MB", cats, with_limit(rows, [
        [median_of(idle_stat(r), 1e6) for r in rows], [idle_stat(r)["max"] / 1e6 for r in rows]], "idle_memory"), zero=True)
    rows = [r for r in g if growth_of(r)]
    cats = categories("memory_growth", rows)
    out["growth"] = chart("Memory growth during five minutes of scrolling (%)", "%", cats, with_limit(rows, [
        [growth_of(r)[2] for r in rows]], "memory_growth"))
    rows = [r for r in g if frame_stat(r)]
    cats = [short_label(r) for r in rows]
    out["frames"] = chart("Frame time while scrolling (ms)", "ms", cats, [
        [frame_stat(r)["median"] for r in rows], [frame_stat(r)["p95"] for r in rows], [frame_stat(r)["p99"] for r in rows]])
    return out


# ---------------------------------------------------------------------------------------------------
# The self-check
# ---------------------------------------------------------------------------------------------------

def self_check(runs):
    """Problems found by comparing each summary's gate text with the figures this script prints."""
    problems = []
    for r in runs:
        who = r["id"]
        g = gate(r, "first_rows")
        if g and g.get("value"):
            m = re.match(r"max (\d+) ms, median (\d+) ms", g["value"])
            st = first_rows_stat(r)
            if not m or not st:
                problems.append("%s: first rows: gate text %r cannot be compared" % (who, g["value"]))
            else:
                if abs(st["max"] - int(m.group(1))) > 0.5001:
                    problems.append("%s: first rows worst %s differs from gate text %r" % (who, st["max"], g["value"]))
                if abs(st["median"] - int(m.group(2))) > 0.5001:
                    problems.append("%s: first rows median %s differs from gate text %r" % (who, st["median"], g["value"]))
        g = gate(r, "idle_memory")
        if g and g.get("value"):
            m = re.match(r"max ([\d.]+) MB, median ([\d.]+) MB", g["value"])
            st = idle_stat(r)
            if not m or not st:
                problems.append("%s: idle memory: gate text %r cannot be compared" % (who, g["value"]))
            else:
                if abs(st["max"] / 1e6 - float(m.group(1))) > 0.0501:
                    problems.append("%s: idle memory worst %s differs from gate text %r" % (who, st["max"], g["value"]))
                if abs(st["median"] / 1e6 - float(m.group(2))) > 0.0501:
                    problems.append("%s: idle memory median %s differs from gate text %r" % (who, st["median"], g["value"]))
        g = gate(r, "memory_growth")
        if g and g.get("value"):
            m = re.match(r"(-?[\d.]+) % \(([\d.]+) MB to ([\d.]+) MB\)", g["value"])
            grow = growth_of(r)
            if not m or not grow:
                problems.append("%s: memory growth: gate text %r cannot be compared" % (who, g["value"]))
            else:
                if abs(grow[2] - float(m.group(1))) > 0.0501:
                    problems.append("%s: memory growth %.2f %% differs from gate text %r" % (who, grow[2], g["value"]))
                if abs(grow[0] / 1e6 - float(m.group(2))) > 0.0501 or abs(grow[1] / 1e6 - float(m.group(3))) > 0.0501:
                    problems.append("%s: memory growth samples differ from gate text %r" % (who, g["value"]))
    return problems


# ---------------------------------------------------------------------------------------------------
# The page
# ---------------------------------------------------------------------------------------------------

def limit_history(runs, gate_id, unit):
    """One sentence on how the limit of a gate changed over the gate runs, read from each run's own summary."""
    steps = []
    for r in gated(runs):
        limit = limit_of(r, gate_id)
        if limit is None:
            continue
        if not steps or steps[-1][0] != limit:
            steps.append([limit, date_of(r), date_of(r)])
        else:
            steps[-1][2] = date_of(r)
    if len(steps) < 2:
        return "The limit is %d %s in every gate run." % (steps[0][0], unit) if steps else ""
    parts = ["%d %s in the runs from %s to %s" % (v, unit, first, last) for v, first, last in steps[:-1]]
    return "The limit was %s, and is %d %s in the runs from %s." % (", then ".join(parts), steps[-1][0], unit, steps[-1][1])


def launch_count(runs, stat):
    """The number of launches behind the latest gate run's figure."""
    for r in reversed(gated(runs)):
        st = stat(r)
        if st and st.get("n"):
            return st["n"]
    return None


def extra_note(runs):
    extra = [r for r in runs if r["kind"] == "extra"]
    if not extra:
        return ""
    return (" A run marked \"official run of the same label, not the recorded result\" is an official run that is listed here "
            "and left out of every table and chart below, because the label has one recorded result, fixed in `PINNED` in "
            "`tools/bench/results_tables.py`. For 0.6.0 (iteration 6) that is the first run, of 2026-12-15. The two later "
            "runs of 2026-12-16 were made on a build with the left panel cache, which was reverted; see "
            "[the outcome of iteration 6](../project/iterations/iteration-6.md).")


def comparison_note(runs):
    if not any(r["kind"] == "comparison" for r in runs):
        return ""
    return (" A run marked \"official run of a comparison of two builds\" was made to compare two builds, is no version's "
            "result and is left out of every table and chart below; see "
            "[the shaders comparison](../benchmarks/shaders-comparison.md).")


def render_page(runs, notes=None):
    c = charts(runs, notes)
    first_notes, idle_notes, growth_notes = [note_lines(runs, figure, notes) for figure in NOTE_FIGURES]
    n_first = launch_count(runs, first_rows_stat)
    n_idle = launch_count(runs, idle_stat)
    growth_limit = next((limit_of(r, "memory_growth") for r in reversed(gated(runs)) if limit_of(r, "memory_growth")), None)
    parts = []

    def section(heading, intro, *blocks):
        parts.append("## %s\n\n%s\n" % (heading, intro))
        for block in blocks:
            parts.append(block.rstrip() + "\n")

    section("Index of the results folders", "All %d results folders under `docs/benchmarks/`, oldest first. The Run column links to the "
            "run's `summary.md` on GitHub; the last column links to its `summary.json`. Iteration 3 has three more folders "
            "besides its gate run: two with recorded measurements only (no gate launches), and one on the refs data set. "
            "Only the runs marked \"gates, 100,000-commit data set\" (and iteration 0) are gate runs; they are the rows of the "
            "gate tables below. A run marked \"no\" under Official is not an official run: the two recorded-only runs of "
            "0.3.0 are of that kind.%s%s" % (len(runs), extra_note(runs), comparison_note(runs)),
            index_table(runs))
    section("Gate 1: first rows drawn, warm start",
            "Launcher's clock to the end of the first frame that shows commit rows, on the 100,000-commit data set. The gate "
            "passes only if every one of the %s warm launches of the latest run is under the limit, so the worst launch is the "
            "number that decides; the median is shown beside it. %s Each row shows the limit of its own summary. Iteration 0 "
            "had no repository to open and is not in this table." % (n_first, limit_history(runs, "first_rows", "ms")),
            first_rows_table(runs, notes), *first_notes, c["first_rows"],
            "Lines in the chart, in order: median, worst of %s, limit at the time. %s %s" % (n_first, ONE_RUN, axis_note(c["first_rows"])),
            *first_notes)
    section("Gate 2: idle memory with the repository open",
            "Physical footprint from `/usr/bin/footprint`, read 25 s after launch, %s launches in the latest run; the worst "
            "launch decides. %s The window buffer column says which level of window buffer the runs were on (see "
            "[Lessons](lessons.md)); earlier summaries did not record it." % (n_idle, limit_history(runs, "idle_memory", "MB")),
            idle_table(runs, notes), *idle_notes, c["idle"],
            "Lines in the chart, in order: median, worst of %s, limit at the time. %s The 0.4.1 median and the two iteration 2 "
            "fix round worst launches sit about 16.6 MB higher, which fits a third drawing buffer. Before 0.5.0 "
            "the level was not recorded, so that reading is an inference (see [Lessons](lessons.md)), not a measurement. %s"
            % (n_idle, ONE_RUN, axis_note(c["idle"])), *idle_notes)
    section("Gate 3: memory growth during five minutes of scrolling",
            "Footprint at 15 s and at 285 s of one 300 s scroll; growth is the difference as a share of the first. The "
            "samples are read from the valid scroll launch in each run's `launches.jsonl` (a discarded launch is never "
            "used). With only two samples, one swing of the footprint can decide the figure.",
            growth_table(runs, notes), *growth_notes, c["growth"],
            "Lines in the chart, in order: growth, limit (%s %%). %s %s" % (growth_limit, ONE_RUN, axis_note(c["growth"])),
            *growth_notes)
    pairs = baseline_table(runs)
    if pairs:
        section("Against the same-day baseline",
                "A round that could change performance also runs the previous version on the same day, and the two runs are "
                "compared on medians (the maintainer's decision of 2027-01-01, for rounds after 0.6.2). The gates do not change: "
                "they are applied to the round's own run, first rows and idle memory on the worst run. Nothing in this table is "
                "a gate or a verdict. The baseline also has its own rows in the other tables.",
                pairs)
    section("Empty window",
            "Not a gate. The window with no repository: time to the first frame and idle footprint. Iteration 0 is the only "
            "run where this was all there was to measure.",
            startup_table(runs), "The empty-window figures are medians of the launches of each run. " + ONE_RUN)
    section("Frame times while scrolling",
            "Recorded and never gated. Every frame interval of the 300 s scroll, pooled; percentiles are nearest rank, so each "
            "is a real frame. The display is 120 Hz, so one frame is 8.33 ms and 16.67 ms is two. A share of frames \"over "
            "8.33 ms\" is not shown here: a perfect 120 Hz interval prints as 8.333 and counts as over the mark.",
            frames_table(runs), c["frames"],
            "Lines in the chart, in order: median, p95, p99. %s %s" % (ONE_RUN, axis_note(c["frames"])),
            *frames_median_blocks(runs))
    section("Diff", "Recorded and never gated. Data set `synthetic-100k-diff`; five repetitions after one discarded. Medians. "
            "Runs from before the diff existed show a dash.",
            diff_table(runs),
            "Memory around a large diff (200,000 lines a side opened and closed five times; `footprint` read after a "
            "2 s rest). On this macOS the allocator does not return freed buffers, so the footprint after closing stays near "
            "the footprint with the diff open; see [Lessons](lessons.md).",
            diff_memory_table(runs))
    section("Automatic refresh", "Recorded and never gated. Iteration 3 ran these in a separate recorded-only run after its "
            "gate run, so that row links to that run.",
            refresh_table(runs),
            "The ahead and behind counts (not applicable on the plain data set, which has no upstream branches) are in the "
            "refs data set table below.")
    section("Search, tabs and restored tabs", "Recorded and never gated; from iteration 4. Search time is paced by the frames "
            "(one slice of about half a millisecond per frame), so it is the time a user waits, not processor time. The "
            "three tabs are three full 100,000-commit histories, the worst case.",
            search_table(runs), tabs_table(runs))
    section("File history and blame", "Recorded and never gated; from iteration 5. The long file `src/graph/layout.rs` "
            "(4,985 lines, 2,040 commits). The first blame result includes a deliberate 200 ms wait before blame starts. "
            "The blame runs alone, after the history list is complete.",
            history_table(runs))
    section("Hide, solo and show all", "Recorded and never gated; from iteration 6. One local branch of the 100,000-commit "
            "dataset (the one whose hide removes the most rows), each step timed from the call to the end of the next frame "
            "presented with the new rows. Few rows leave the graph: most commits are reached by `HEAD` or a tag, which stay "
            "shown, so the figures are the cost of working out the rows shown again.",
            hide_table(runs), hide_memory_table(runs))
    section("Window buffers", "Recorded and never gated; from iteration 5. IOSurface is the part of the footprint that holds "
            "the window's drawables: 33.3 MB is two drawables (low level), 49.9 MB is three (high level). A run can sit on "
            "either level with no change in the program.",
            window_buffer_table(runs))
    section("The refs data set (recorded, not gated)", "The same 100,000 commits with 500 local branches, 500 tags, two remotes "
            "and 5 stashes. Its gates show the status RECORDED, so it never counts as a gate attempt.",
            refs_table(runs), ahead_table(runs))
    return "\n".join(parts)


def update_page(path, text, start_marker=PAGE_START, end_marker=PAGE_END):
    """Replaces the text between the markers of the page; True if the file changed."""
    with open(path) as f:
        page = f.read()
    start, end = page.find(start_marker), page.find(end_marker)
    if start < 0 or end < 0 or end < start:
        raise PageError("%s has no %s ... %s markers" % (path, start_marker, end_marker))
    new = page[:start + len(start_marker)] + "\n" + text.strip("\n") + "\n" + page[end:]
    if new == page:
        return False
    with open(path, "w") as f:
        f.write(new)
    return True


def main(argv=None):
    here = os.path.dirname(os.path.abspath(__file__))
    repo = os.path.normpath(os.path.join(here, "..", ".."))
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--root", default=os.path.join(repo, "docs", "benchmarks"))
    ap.add_argument("--page", default=os.path.join(repo, "docs", "performance", "results.md"))
    ap.add_argument("--gates-page", default=os.path.join(repo, "docs", "performance", "gates.md"))
    ap.add_argument("--check", action="store_true", help="change nothing; exit 1 if a page is out of date")
    ap.add_argument("--stdout", action="store_true", help="print the generated text instead of writing the pages")
    args = ap.parse_args(argv)
    runs = load_runs(args.root)
    problems = self_check(runs)
    if problems:
        for p in problems:
            print("SELF-CHECK: " + p, file=sys.stderr)
        return 1
    targets = [(args.page, PAGE_START, PAGE_END, render_page(runs)),
               (args.gates_page, GATES_START, GATES_END, gate_history_table(runs))]
    if args.stdout:
        for _, _, _, text in targets:
            print(text)
        return 0
    status = 0
    for path, start_marker, end_marker, text in targets:
        if args.check:
            with open(path) as f:
                page = f.read()
            start, end = page.find(start_marker), page.find(end_marker)
            if start < 0 or end < start:
                print("%s has no markers" % path, file=sys.stderr)
                status = 1
            elif page[start + len(start_marker):end].strip("\n") != text.strip("\n"):
                print("%s is out of date: run tools/bench/results_tables.py" % path, file=sys.stderr)
                status = 1
        else:
            changed = update_page(path, text, start_marker, end_marker)
            print("%s %s (%d results folders)" % (os.path.basename(path), "updated" if changed else "already up to date", len(runs)))
    return status


if __name__ == "__main__":
    sys.exit(main())
