#!/usr/bin/python3
"""Summarise one benchmark results folder, compare it with the previous result, apply the gates.

    /usr/bin/python3 tools/bench/analyze.py <results-folder> [--results-root DIR] [--no-index]

Standard library only, Python 3.9 syntax (the Mac's /usr/bin/python3). The definitions are in
docs/benchmarks/README.md. The folder holds machine.json, launches.jsonl (one line per launch,
written by bench-mac.sh) and runs/*.json (one result per launch, written by the product).

Writes summary.md and summary.json into the folder, and the results index in the README of the
results root. A gate that cannot be measured is reported as "NOT MEASURED" and never as a
pass. Figures and the comparison are keyed by scenario and dataset (`figure_key`): a result is only
compared with the same scenario on the same dataset, and results without a dataset (iteration 0)
compare with each other. Frame timing (`frame_ms` arrays) is summarised and compared, never gated.
"""
import glob
import json
import math
import os
import sys

from results_tables import BASELINES, COMPARISONS

SCHEMA_VERSION = 1

# The gates (docs/project/iteration-process.md, "Speed gates and the benchmark"). They apply only to results measured
# on this dataset: the synthetic 100,000-commit repository.
GATE_DATASET = "synthetic-100k"
# The same history with 500 branches, 500 tags, two remotes and stashes (tools/bench/add-refs.py). The
# measurements run on it too, but by the maintainer's decision of 2026-12-06 they are recorded and
# never gated.
REFS_DATASET = "synthetic-100k-refs"
# The refs data set holds 5 stashes. The product shows each stash as a row (its index and untracked
# helper commits stay hidden) and shows the commit that only a stash reaches, so a run on it reports
# 6 commits more than `rev-list --branches --remotes --tags HEAD`, which counts dataset.commits.
REFS_EXTRA_COMMITS = 6
RECORDED = "RECORDED"
RECORDED_VERDICT = "RECORDED, NOT GATED"
# The verdict of a run made with `bench-mac.sh --recorded-only`: no gate launch, no gate figure.
RECORDED_ONLY_VERDICT = "RECORDED MEASUREMENTS ONLY"
FIRST_ROWS_SCENARIO = "first-rows"
# The field the gate reads: launcher's clock to the first frame that shows commit rows. It is not
# `since_launch_ms`, which with a repository is the empty "loading" frame.
FIRST_ROWS_FIELD = "first_rows_since_launch_ms"
FIRST_ROWS_LIMIT_MS = 350.0  # 300 ms until 2026-12-10
IDLE_LIMIT_BYTES = 120000000  # 1 MB = 1,000,000 bytes; 100 MB until 2026-12-10
GROWTH_LIMIT_PCT = 10.0

# At most three attempts at the gates per iteration (docs/project/iteration-process.md, "Three attempts").
ATTEMPTS = (1, 3)

# Frame timing is recorded and compared, never gated. The Mac display is 120 Hz: one frame is 8.33 ms,
# and 16.67 ms is two. A frame is "over" a mark when it is strictly longer.
FRAME_FIELD = "frame_ms"
FRAME_MARKS = (8.33, 16.67)
# A frame interval this long is not a slow frame: the window stopped drawing (hidden, covered, another
# app in front). The memory samples of the run may have been taken in it, so the result is not official.
STALL_MS = 1000.0

# The diff measurements (crates/gitmedussa/src/bench/diff.rs) are recorded beside the gates and never
# gated: the launch is planned under its own key (`diff_plan` in machine.json, not `plan`), is kept out
# of every figure, group and problem of the rest, and has its own section in the summary.
DIFF_PLAN_NAME = "diff"
DIFF_DATASET = "synthetic-100k-diff"
DIFF_TIME_KEYS = (
    ("list_ms", "Selection to the changed-file list, fixture commit, read from Git"),
    ("counts_ms", "Selection to the final line counts, fixture commit, read from Git"),
    ("cached_list_ms", "Selection to the changed-file list, fixture commit, from the worker's cache"),
    ("cached_counts_ms", "Selection to the final line counts, fixture commit, from the worker's cache"),
    ("plain_list_ms", "Selection to the changed-file list, ordinary commit, read from Git"),
    ("plain_counts_ms", "Selection to the final line counts, ordinary commit, read from Git"),
    ("typical_first_lines_ms", "File click to first painted rows, typical file (about 300 lines)"),
    ("near_limit_first_lines_ms", "File click to first painted rows, file at the limit (20,000 lines, both sides)"),
    ("forced_toolarge_ms", "Forced file: click to the \"too large\" panel"),
    ("forced_first_lines_ms", "Forced file: \"Load anyway\" to first painted rows (200,000 lines a side)"),
)

# The three speed measurements of iteration 3 (crates/gitmedussa/src/bench/{change,ahead}.rs and the
# idle run with the watcher on) are recorded the same way, and never gated. Their launches have their
# own plan names, listed under `recorded_plan` in machine.json (not `plan`), and are kept out of every
# gate, figure, group, problem and the verdict of the rest. `idle-cpu` is the product's `idle` scenario
# on the dataset: only its plan name tells it from the idle gate's run.
CHANGE_PLAN_NAME = "change-to-view"
CPU_PLAN_NAME = "idle-cpu"
AHEAD_PLAN_NAME = "ahead-behind"
# Iteration 4 records three more figures the same way (crates/gitmedussa/src/bench/{search,tabs}.rs):
# the search time on the whole history, the idle memory with three tabs open, and the first rows with
# restored tabs. Own plan names, recorded beside the gates, never gated.
SEARCH_PLAN_NAME = "search"
TABS_PLAN_NAME = "idle-tabs"
RESTORED_PLAN_NAME = "first-rows-restored"
# Iteration 5 records the file history and the blame the same way (crates/gitmedussa/src/bench/history.rs,
# decision 13): four times and the idle memory with the history open. One plan name, recorded beside the
# gates, never gated. A result of an older iteration has no such launch and no such section.
HISTORY_PLAN_NAME = "history"
# Iteration 6 records the time of a hide, a solo and a show all of one branch and the idle memory while branches are
# hidden the same way (crates/gitmedussa/src/bench/hide_solo.rs). One plan name, recorded beside the gates, never gated.
HIDE_PLAN_NAME = "hide-solo"
# The four steps of a hide-solo launch, in the order they happen: the prefix of their result fields (`<step>_ms`: the call to
# the frame that shows the new rows; `<step>_call_ms`: the call alone).
HIDE_STEP_KEYS = ("hide", "solo", "show_all_after_hide", "show_all_after_solo")
RECORDED_SPEED_NAMES = (CHANGE_PLAN_NAME, CPU_PLAN_NAME, AHEAD_PLAN_NAME, SEARCH_PLAN_NAME, TABS_PLAN_NAME, RESTORED_PLAN_NAME, HISTORY_PLAN_NAME, HIDE_PLAN_NAME)
# The times of a history launch, in the order they happen: the key of the summary and the field of the result.
# The first two are from the request to open the screen, the last three from the request for the File side.
HISTORY_TIME_KEYS = (
    ("first_entry_ms", "history_first_entry_ms"),
    ("list_complete_ms", "history_list_complete_ms"),
    ("text_ms", "history_text_ms"),
    ("first_blame_ms", "history_first_blame_ms"),
    ("blame_complete_ms", "history_blame_complete_ms"),
)
# Fix round 0.6.1 (ADR-0131): beside the one 300-second scroll launch, which alone decides the memory growth gate, an
# official run makes five scroll launches of 90 seconds under their own plan name (`recorded_plan` in machine.json,
# never `plan`: the growth gate counts every launch planned as `scroll`, and a 90-second launch has no sample at
# 285 s). They give the frame timing: each figure is taken per launch and the median of the launches is reported, with
# the lowest and highest beside it. Recorded, never gated; a missing launch leaves the figure incomplete and changes no
# gate, verdict or official flag. A result of an older run has no such launch and no such section.
SCROLL_FRAMES_PLAN_NAME = "scroll-frames"
# The per-launch frame figures that are reported as a median of the launches, in the order they are shown.
SCROLL_FRAMES_KEYS = ("median", "p95", "p99", "max", "over_8_33_pct", "over_16_67_pct")
# The tabs of the tab measurements: the active one and two in the background.
TABS_EXPECTED = 3
# The words the search figure uses (bench/search.rs) match this share of the commits of the generated
# history, loosely: the common word about 28 in 100, the other none. Outside the range the figure is
# still recorded, with a warning.
SEARCH_COMMON_SHARE = (0.10, 0.50)
NOT_APPLICABLE = "NOT APPLICABLE"
# The two processor readings must lie inside the idle stretch, with this much room (milliseconds) at
# each end for the script's whole-second clock.
CPU_MARGIN_MS = 1000.0

# The window-buffer memory (decision 12 of iteration 5): the `IOSurface` category of `footprint`,
# read beside the idle footprint and recorded, never gated. A window drawable is the window's pixels
# times four bytes plus this much (docs/research/gpui-third-drawable.md: 2560 x 1600 x 4 + 262,144 =
# 16,646,144 bytes); the window holds two (the low level) or three (the high level).
DRAWABLE_PADDING_BYTES = 262144
# How far from a whole number of drawables the total may be and still count as that number.
DRAWABLE_TOLERANCE = 0.2
WINDOW_BUFFERS_TITLE = "Window buffers (IOSurface)"

PASS = "PASS"
FAIL = "FAIL"
NOT_YET = "NOT MEASURED"  # the input of a gate or figure is absent: never a pass

INDEX_START = "<!-- results-index:start -->"
INDEX_END = "<!-- results-index:end -->"
INDEX_LINK = "https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/"


# ---------------------------------------------------------------------------------------------
# Arithmetic.
# ---------------------------------------------------------------------------------------------
def median(values):
    ordered = sorted(values)
    n = len(ordered)
    if n == 0:
        return None
    middle = n // 2
    if n % 2:
        return ordered[middle]
    return (ordered[middle - 1] + ordered[middle]) / 2


def stats(values):
    """Count, median, minimum and maximum; None for no values."""
    values = list(values)
    if not values:
        return None
    return {"n": len(values), "median": median(values), "min": min(values), "max": max(values)}


def percentile(ordered, p):
    """The nearest-rank percentile of an ascending list: the smallest value with at least p percent
    of the values at or below it. It is always one of the values, so it is a real frame."""
    if not ordered:
        return None
    rank = max(1, int(math.ceil(p / 100.0 * len(ordered))))
    return ordered[min(rank, len(ordered)) - 1]


def frame_figures(values):
    """Count, median, p95, p99, max and the frames over 8.33 ms and over 16.67 ms; None for no frames."""
    ordered = sorted(values)
    n = len(ordered)
    if n == 0:
        return None
    figures = {
        "n": n,
        "median": median(ordered),
        "p95": percentile(ordered, 95),
        "p99": percentile(ordered, 99),
        "max": ordered[-1],
    }
    for mark, key in zip(FRAME_MARKS, ("over_8_33", "over_16_67")):
        over = len([v for v in ordered if v > mark])
        figures[key] = over
        figures[key + "_pct"] = 100.0 * over / n
    return figures


def figure_key(scenario, dataset):
    """The name of a group of figures: the scenario, and `@dataset` when it ran on one. Results
    without a dataset (iteration 0) keep the plain scenario name."""
    return scenario if not dataset else "%s@%s" % (scenario, dataset)


# ---------------------------------------------------------------------------------------------
# Loading.
# ---------------------------------------------------------------------------------------------
def read_json(path):
    with open(path, "r", encoding="utf-8") as f:
        return json.load(f)


def read_launches(folder):
    """The launches with their result: a list of dicts with a "result" key (None if missing)."""
    launches = []
    with open(os.path.join(folder, "launches.jsonl"), "r", encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue
            launch = json.loads(line)
            path = os.path.join(folder, *launch["file"].split("/"))
            launch["result"], launch["unreadable"] = None, False
            if os.path.exists(path):
                try:
                    launch["result"] = read_json(path)
                except (OSError, ValueError):
                    launch["unreadable"] = True  # for example the product was killed while writing
            launches.append(launch)
    return launches


def sample(launch, label):
    for item in launch.get("mem") or []:
        if item.get("label") == label:
            return item
    return None


def kind_of(launch):
    """The scenario a launch measured: the product's own `scenario` field. The launch's `scenario` is
    its name in the plan, which may be more specific (for example idle-repo)."""
    result = launch.get("result") or {}
    return result.get("scenario") or launch.get("scenario")


def invalid_reason(launch, needs_idle_sample=True):
    """Why a launch does not count, or None when it counts. The idle processor run is an `idle`
    scenario without the gate's memory sample (`needs_idle_sample` false)."""
    if launch.get("discarded"):
        return launch["discarded"]
    if launch.get("exit_code") != 0:
        return "exit code %s" % launch.get("exit_code")
    if launch.get("unreadable"):
        return "result file unreadable"
    result = launch.get("result")
    if result is None:
        return "no result file"
    if result.get("status") != "ok":
        return "result status %s" % result.get("status")
    if needs_idle_sample and kind_of(launch) == "idle" and sample(launch, "idle") is None:
        return "no memory sample"
    return None


# ---------------------------------------------------------------------------------------------
# The summary.
# ---------------------------------------------------------------------------------------------
def values(runs, key):
    return [r["result"][key] for r in runs if r["result"].get(key) is not None]


def runs_named(valid, name):
    """Valid launches of a plan entry, by the name it has in the plan."""
    return [r for r in valid if r["scenario"] == name]


def runs_of(valid, scenario, dataset=False, name=GATE_DATASET):
    """Valid launches that measured a scenario. With `dataset` true, only those run on the dataset
    `name` (the gate dataset unless a recorded-only dataset is being read)."""
    out = [r for r in valid if kind_of(r) == scenario]
    if dataset:
        out = [r for r in out if r["result"].get("dataset") == name]
    return out


def start_figures(runs):
    if not runs:
        return None
    hz = values(runs, "refresh_hz")
    return {
        "n": len(runs),
        "first_frame_ms": stats(values(runs, "first_frame_ms")),
        "since_launch_ms": stats(values(runs, "since_launch_ms")),
        "main_start_after_launch_ms": stats(values(runs, "main_start_after_launch_ms")),
        FIRST_ROWS_FIELD: stats(values(runs, FIRST_ROWS_FIELD)),
        "refresh_hz": median(hz) if hz else None,
    }


def window_problem_of(run):
    """The text of a run's `window_problem` (its window was not the pinned size, or a scroll ended
    with an inactive window), or None."""
    text = run["result"].get("window_problem")
    return text if isinstance(text, str) and text else None


def stall_problem_of(run):
    """The text of a stall in a run's `frame_ms` (its longest interval is a second or more), or None."""
    listed = run["result"].get(FRAME_FIELD)
    if not isinstance(listed, list):
        return None
    longest = max(
        (v for v in listed if isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v)),
        default=0.0,
    )
    if longest < STALL_MS:
        return None
    return "the window stopped drawing for %.1f s during the run (the memory samples may fall in it)" % (longest / 1000.0)


def frames_of(runs):
    """Every frame interval (ms) of the runs: the numbers of each result's `frame_ms` list. The frames of
    a run with a window problem are left out: a throttled or resized window makes them mean nothing."""
    out = []
    for run in runs:
        if window_problem_of(run):
            continue
        listed = run["result"].get(FRAME_FIELD)
        if isinstance(listed, list):
            out.extend(
                float(v)
                for v in listed
                if isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v)
            )
    return out


def idle_figures(runs):
    if not runs:
        return None
    foot = [sample(r, "idle").get("footprint_bytes") for r in runs]
    rss = [sample(r, "idle").get("rss_bytes") for r in runs]
    return {
        "n": len(runs),
        "sample_t_s": sample(runs[0], "idle").get("t_s"),
        "idle_seconds": median(values(runs, "idle_seconds")) if values(runs, "idle_seconds") else None,
        "footprint_bytes": stats([v for v in foot if v is not None]),
        "rss_bytes": stats([v for v in rss if v is not None]),
    }


def incomplete(runs, scenario, plan):
    """A reason, when fewer runs are valid than planned: a gate is never passed on part of its runs."""
    planned = sum(plan.get(name, 0) for name in set(r["scenario"] for r in runs))
    if len(runs) < planned:
        return "only %d of %d planned %s runs are valid" % (len(runs), planned, scenario)
    return None


def commit_count_problem(runs, expected):
    """Why these runs cannot be measured against the dataset, or None. A gate reads a run only when
    its `commits` is exactly the dataset's commit count from machine.json: a run that loaded another
    repository, or a truncated load, measures nothing. This outranks the figures."""
    if type(expected) is not int:
        return (
            "machine.json does not say how many commits the dataset has (dataset.commits), so the "
            "commits of the runs cannot be checked"
        )
    wrong = [r["result"].get("commits") for r in runs if type(r["result"].get("commits")) is not int or r["result"]["commits"] != expected]
    if wrong:
        return "%d of %d runs did not report the dataset's %d commits (commits in the results: %s)" % (
            len(wrong),
            len(runs),
            expected,
            ", ".join(sorted(set("none" if w is None else str(w) for w in wrong))),
        )
    return None


def gate_first_rows(valid, plan, expected_commits=None, name=GATE_DATASET):
    base = {"id": "first_rows", "title": "First rows drawn, warm start", "limit": "under %d ms from launch" % FIRST_ROWS_LIMIT_MS}
    runs = runs_of(valid, FIRST_ROWS_SCENARIO, dataset=True, name=name)
    if not runs:
        base.update(
            status=NOT_YET,
            value=None,
            reason="no first-rows run on the %s dataset (the 100,000-commit repository opened and its "
            "first rows drawn). The empty-window start-up figure is not this gate." % name,
        )
        return base
    problem = commit_count_problem(runs, expected_commits)
    if problem:
        base.update(status=NOT_YET, value=None, reason=problem)
        return base
    since = values(runs, FIRST_ROWS_FIELD)
    if not since:
        base.update(
            status=NOT_YET,
            value=None,
            reason="the runs have no %s (first rows drawn, ms since launch)" % FIRST_ROWS_FIELD,
        )
        return base
    top = max(since)
    short = incomplete(runs, FIRST_ROWS_SCENARIO, plan)
    if not short and len(since) < len(runs):
        short = "only %d of %d first-rows runs have %s" % (len(since), len(runs), FIRST_ROWS_FIELD)
    base.update(
        status=FAIL if top >= FIRST_ROWS_LIMIT_MS else NOT_YET if short else PASS,
        value="max %.0f ms, median %.0f ms, of %d runs" % (top, median(since), len(since)),
        reason=short or "every warm run must be under %d ms (ms since launch, first rows presented)" % FIRST_ROWS_LIMIT_MS,
    )
    return base


def gate_idle(valid, plan, expected_commits=None, name=GATE_DATASET):
    base = {"id": "idle_memory", "title": "Idle memory", "limit": "under %d MB (%s bytes)" % (IDLE_LIMIT_BYTES // 1000000, format(IDLE_LIMIT_BYTES, ","))}
    runs = runs_of(valid, "idle", dataset=True, name=name)
    if not runs:
        base.update(
            status=NOT_YET,
            value=None,
            reason="no idle run on the %s dataset (the 100,000-commit repository open); an idle run "
            "without a dataset is an empty window, recorded only." % name,
        )
        return base
    problem = commit_count_problem(runs, expected_commits)
    if problem:
        base.update(status=NOT_YET, value=None, reason=problem)
        return base
    foot = [sample(r, "idle").get("footprint_bytes") for r in runs]
    foot = [v for v in foot if v is not None]
    if not foot:
        base.update(status=NOT_YET, value=None, reason="no /usr/bin/footprint sample (the gate does not use ps)")
        return base
    top = max(foot)
    short = incomplete(runs, "idle", plan)
    if not short and len(foot) < len(runs):
        short = "only %d of %d idle runs have a footprint sample" % (len(foot), len(runs))
    base.update(
        status=FAIL if top >= IDLE_LIMIT_BYTES else NOT_YET if short else PASS,
        value="max %.1f MB, median %.1f MB, of %d runs" % (top / 1e6, median(foot) / 1e6, len(foot)),
        reason=short or "every idle run must be under %s bytes of physical footprint" % format(IDLE_LIMIT_BYTES, ","),
    )
    return base


def growth_of(run):
    """(start, end, percent) of one scroll run from its growth_start and growth_end samples, or None."""
    start, end = sample(run, "growth_start"), sample(run, "growth_end")
    if start and end and start.get("footprint_bytes") and end.get("footprint_bytes") is not None:
        a, b = start["footprint_bytes"], end["footprint_bytes"]
        return a, b, 100.0 * (b - a) / a
    return None


def gate_growth(valid, plan, expected_commits=None, name=GATE_DATASET):
    base = {"id": "memory_growth", "title": "Memory growth after five minutes of scrolling", "limit": "under 10%"}
    runs = runs_of(valid, "scroll", dataset=True, name=name)
    problem = commit_count_problem(runs, expected_commits) if runs else None
    if problem:
        base.update(status=NOT_YET, value=None, reason=problem)
        return base
    found = [g for g in (growth_of(r) for r in runs) if g is not None]
    if not found:
        base.update(
            status=NOT_YET,
            value=None,
            reason="no five-minute scroll run on the %s dataset (the 100,000-commit repository) with the "
            "growth_start and growth_end memory samples." % name,
        )
        return base
    # Every scroll run counts, and the worst growth decides.
    a, b, pct = max(found, key=lambda g: g[2])
    short = incomplete(runs, "scroll", plan)
    if not short and len(found) < len(runs):
        short = "only %d of %d scroll runs have the growth samples" % (len(found), len(runs))
    base.update(
        status=FAIL if pct >= GROWTH_LIMIT_PCT else NOT_YET if short else PASS,
        value="%.1f %% (%.1f MB to %.1f MB)" % (pct, a / 1e6, b / 1e6),
        reason=short or "(footprint at the end - footprint at the start) / at the start must be under 10%",
    )
    return base


def pooled(runs, key):
    """The numbers of a list field over the runs, in order; anything that is not a finite number is left out."""
    out = []
    for run in runs:
        listed = run["result"].get(key)
        if isinstance(listed, list):
            out.extend(float(v) for v in listed if isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v))
    return out


def percent_change(before, after):
    if not isinstance(before, (int, float)) or not isinstance(after, (int, float)) or not before:
        return None
    return 100.0 * (after - before) / before


def diff_memory(result, prefix):
    before = result.get(prefix + "_before_bytes")
    opened = list(result.get(prefix + "_open_bytes") or [])
    closed = list(result.get(prefix + "_closed_bytes") or [])
    return {
        "before": before,
        "open": opened,
        "closed": closed,
        # The first cycle against the last: does it keep growing? The closed figure may stay near the
        # open one: the allocator on this macOS does not give freed, grown buffers back.
        "open_growth_pct": percent_change(opened[0], opened[-1]) if len(opened) >= 2 else None,
        "closed_growth_pct": percent_change(closed[0], closed[-1]) if len(closed) >= 2 else None,
        "closed_vs_before_pct": percent_change(before, closed[-1]) if closed else None,
    }


def diff_section(launches, machine):
    """The diff measurements, recorded and never gated: from the launches of the diff scenario. A
    launch that failed or does not count leaves the section NOT MEASURED with the reason; it is never
    a problem of the run."""
    expected = (machine.get("diff_dataset") or {}).get("commits")
    section = {
        "id": "diff",
        "status": NOT_YET,
        "reason": None,
        "runs": 0,
        "dataset": machine.get("diff_dataset"),
        "times": None,
        "rows": None,
        "memory": None,
        "git": None,
        "reps": None,
        "cycles": None,
        "settle_ms": None,
    }
    if not launches:
        section["reason"] = "no diff run in this result (the diff scenario runs on the %s dataset, made with --diff-fixtures)" % DIFF_DATASET
        return section
    valid = [l for l in launches if invalid_reason(l) is None]
    if not valid:
        section["reason"] = "the diff run does not count: %s" % "; ".join(invalid_reason(l) for l in launches)
        return section
    if type(expected) is not int:
        section["reason"] = "machine.json does not say how many commits the diff dataset has (diff_dataset.commits), so the commits of the diff run cannot be checked"
        return section
    wrong = [r for r in valid if r["result"].get("dataset") != DIFF_DATASET or r["result"].get("commits") != expected]
    if wrong:
        section["reason"] = "the diff run did not report the %s dataset with its %d commits (dataset in the results: %s, commits: %s)" % (
            DIFF_DATASET, expected, wrong[0]["result"].get("dataset"), wrong[0]["result"].get("commits"))
        return section
    first = valid[0]["result"]
    section.update(
        status="RECORDED",
        reason="recorded beside the gates, never gated; the repetitions and cycles are inside one launch.",
        runs=len(valid),
        times=dict((key, stats(pooled(valid, key))) for key, _label in DIFF_TIME_KEYS),
        rows={"typical": first.get("typical_rows"), "near_limit": first.get("near_limit_rows"), "forced": first.get("forced_rows")},
        memory={"footprint": diff_memory(first, "footprint"), "rss": diff_memory(first, "rss")},
        git={"before": first.get("git_before"), "open": list(first.get("git_open") or []), "closed": list(first.get("git_closed") or [])},
        reps=first.get("diff_reps"),
        cycles=first.get("diff_cycles"),
        settle_ms=first.get("settle_ms"),
    )
    return section


def cpu_seconds(start, end):
    """The processor seconds used between two readings of `ps`'s TIME column, or None when one is
    unreadable or the second is the smaller (a different process, or a bad reading)."""
    a, b = parse_ps_time(start), parse_ps_time(end)
    if a is None or b is None or b < a:
        return None
    return b - a


def parse_ps_time(text):
    """The seconds in the TIME column of `ps` (`M:SS.cc`, `H:MM:SS.cc`, `D-H:MM:SS`), or None."""
    if not isinstance(text, str):
        return None
    text = text.strip()
    days = 0
    if "-" in text:
        head, text = text.split("-", 1)
        if not head.isdigit():
            return None
        days = int(head)
    parts = text.split(":")
    if len(parts) not in (2, 3) or not all(p.isdigit() for p in parts[:-1]):
        return None
    whole, _, fraction = parts[-1].partition(".")
    if not whole.isdigit() or len(whole) > 2 or (fraction and not fraction.isdigit()):
        return None
    seconds = float(parts[-1])
    if seconds >= 60 or (len(parts) == 3 and int(parts[1]) >= 60):
        return None
    hours = int(parts[0]) if len(parts) == 3 else 0
    minutes = int(parts[-2])
    return days * 86400 + hours * 3600 + minutes * 60 + seconds


def number(value):
    """A finite number that is not negative (and not a boolean), or None."""
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return None
    return float(value) if math.isfinite(value) and value >= 0 else None


def recorded_launches(launches, name, machine):
    """(counting, skipped) for the launches planned under `name`: the ones whose result is an object
    with status ok, on the dataset and the commit count of machine.json, and why each of the others
    does not count. Never raises on a malformed result."""
    counting, skipped = [], []
    dataset = machine.get("dataset") if isinstance(machine.get("dataset"), dict) else {}
    for launch in launches:
        if launch.get("scenario") != name or launch.get("warmup"):
            continue
        label = launch.get("file") or name
        reason = invalid_reason(launch, needs_idle_sample=False) if isinstance(launch.get("result"), dict) or launch.get("result") is None else "result file is not an object"
        if reason is None:
            result = launch["result"]
            # The same count the gates expect: the refs data set loads a few more than were prepared.
            wanted = dataset.get("commits")
            if dataset.get("name") == REFS_DATASET and type(wanted) is int:
                wanted += REFS_EXTRA_COMMITS
            if type(dataset.get("commits")) is not int or not dataset.get("name"):
                reason = "machine.json does not say which dataset was prepared and how many commits it has, so the run cannot be checked"
            elif result.get("dataset") != dataset["name"]:
                reason = "the run was on dataset %s, not on the prepared dataset %s" % (result.get("dataset"), dataset["name"])
            elif type(result.get("commits")) is not int or result["commits"] != wanted:
                reason = "the run did not report the dataset's %d commits (commits in the result: %s)" % (wanted, result.get("commits"))
        if reason is None:
            counting.append(launch)
        else:
            skipped.append("%s: %s" % (label, reason))
    return counting, skipped


def recorded_base(section_id, title, name, machine, found, skipped):
    plan = machine.get("recorded_plan") if isinstance(machine.get("recorded_plan"), dict) else {}
    return {
        "id": section_id,
        "title": title,
        "status": NOT_YET,
        "reason": None,
        "runs": len(found),
        "planned": plan.get(name) if type(plan.get(name)) is int else None,
        "skipped": skipped,
    }


def not_measured(section, reason):
    section.update(status=NOT_YET, reason=reason)
    return section


def change_to_view_section(launches, machine):
    found, skipped = recorded_launches(launches, CHANGE_PLAN_NAME, machine)
    section = recorded_base("change_to_view", "Change on disk to the view", CHANGE_PLAN_NAME, machine, found, skipped)
    section.update(view=None, state=None, dropped=0, reps=None, warmups=None, settle_ms=None)
    if not launches:
        return not_measured(section, "no change-to-view run in this result (the run changes a file in a throwaway copy of the data set and times the view)")
    if not found:
        return not_measured(section, "the change-to-view run does not count: %s" % "; ".join(skipped))
    results = [r["result"] for r in found]
    if any(r.get("automatic_refresh_off") is True for r in results):
        return not_measured(section, "the automatic refresh was off in the run, so no change was heard")
    view, state, dropped = [], [], 0
    for result in results:
        for key, out in (("change_to_view_ms", view), ("change_to_state_ms", state)):
            listed = result.get(key)
            for value in listed if isinstance(listed, list) else []:
                if number(value) is not None:
                    out.append(number(value))
                elif key == "change_to_view_ms":
                    dropped += 1
    if not view:
        return not_measured(section, "the run has no usable repetition (change_to_view_ms)")
    first = results[0]
    section.update(
        status="RECORDED",
        reason="recorded beside the gates, never gated; the repetitions are inside one launch.",
        view=stats(view),
        state=stats(state),
        dropped=dropped,
        reps=first.get("change_reps"),
        warmups=first.get("change_warmups"),
        settle_ms=first.get("change_settle_ms"),
    )
    return section


def idle_cpu_of(launch):
    """(figures, None) or (None, why not) for one idle processor run: the processor seconds between
    its two readings, the wall seconds between them, and the percent of one core."""
    result = launch["result"]
    readings = {}
    for item in launch.get("mem") or []:
        if isinstance(item, dict) and item.get("label") in ("cpu_start", "cpu_end"):
            readings[item["label"]] = item
    if len(readings) < 2:
        return None, "the two processor readings are missing"
    a, b = readings["cpu_start"], readings["cpu_end"]
    cpu = cpu_seconds(a.get("cpu_time"), b.get("cpu_time"))
    if cpu is None:
        return None, "the processor times are unreadable or go backwards"
    clocks = [number(item.get(k)) for item in (a, b) for k in ("epoch_ms_before", "epoch_ms_after")]
    if any(c is None for c in clocks):
        return None, "the clock readings of the samples are missing"
    wall = ((clocks[2] + clocks[3]) - (clocks[0] + clocks[1])) / 2000.0
    if wall <= 0:
        return None, "the clock readings of the samples go backwards"
    rows, rows_ms, loaded_ms, seconds = (number(result.get(k)) for k in ("first_rows_since_launch_ms", "first_rows_ms", "load_finished_ms", "idle_seconds"))
    t_a, t_b = number(a.get("t_s")), number(b.get("t_s"))
    if None in (rows, rows_ms, loaded_ms, seconds, t_a, t_b):
        return None, "the idle stretch cannot be placed (the result or the samples lack a time)"
    # The stretch begins when both the first rows are shown and the load is over; the load may end first.
    load_end = max(rows, rows + (loaded_ms - rows_ms))
    if t_a * 1000 < load_end + CPU_MARGIN_MS:
        return None, "the first reading was taken before the idle stretch began (the load had not ended)"
    if t_b * 1000 > load_end + seconds * 1000 - CPU_MARGIN_MS:
        return None, "the last reading was taken after the idle stretch ended"
    return {"cpu_s": cpu, "window_s": wall, "percent": 100.0 * cpu / wall, "idle_seconds": seconds}, None


def idle_cpu_section(launches, machine):
    found, skipped = recorded_launches(launches, CPU_PLAN_NAME, machine)
    section = recorded_base("idle_cpu", "Idle processor use, watcher on", CPU_PLAN_NAME, machine, [], skipped)
    section.update(cpu_s=None, window_s=None, percent=None, idle_seconds=None)
    if not launches:
        return not_measured(section, "no idle-cpu run in this result (the repository open, the watcher on, idle, the processor time read twice from outside)")
    figures = []
    for launch in found:
        figure, why = idle_cpu_of(launch)
        if figure is None:
            section["skipped"].append("%s: %s" % (launch.get("file"), why))
        else:
            figures.append(figure)
    section["runs"] = len(figures)
    if not figures:
        return not_measured(section, "the idle-cpu run does not count: %s" % "; ".join(section["skipped"]))
    section.update(
        status="RECORDED",
        reason="recorded beside the gates, never gated.",
        cpu_s=stats([f["cpu_s"] for f in figures]),
        window_s=stats([f["window_s"] for f in figures]),
        percent=stats([f["percent"] for f in figures]),
        idle_seconds=figures[0]["idle_seconds"],
    )
    return section


def ahead_behind_section(launches, machine):
    found, skipped = recorded_launches(launches, AHEAD_PLAN_NAME, machine)
    section = recorded_base("ahead_behind", "Ahead and behind counts", AHEAD_PLAN_NAME, machine, found, skipped)
    section.update(since_main_ms=None, since_launch_ms=None, step_ms=None, tracked_branches=None, modes=[])
    if not launches:
        return not_measured(section, "no ahead-behind run in this result (the repository opened and the counts of the tracking branches timed)")
    if not found:
        return not_measured(section, "the ahead-behind run does not count: %s" % "; ".join(skipped))
    usable = [r["result"] for r in found if number(r["result"].get("ahead_behind_ms")) is not None and type(r["result"].get("tracked_branches")) is int]
    if not usable:
        return not_measured(section, "the ahead-behind run has no ahead_behind_ms or tracked_branches")
    tracked = [r for r in usable if r["tracked_branches"] > 0]
    if not tracked:
        section.update(
            status=NOT_APPLICABLE,
            reason="no local branch has an upstream on this data set, so there are no ahead and behind counts to time",
            tracked_branches=0,
        )
        return section
    section.update(
        status="RECORDED",
        reason="recorded beside the gates, never gated.",
        runs=len(tracked),
        since_main_ms=stats([number(r["ahead_behind_ms"]) for r in tracked]),
        since_launch_ms=stats([number(r.get("ahead_behind_since_launch_ms")) for r in tracked if number(r.get("ahead_behind_since_launch_ms")) is not None]),
        step_ms=stats([number(r.get("tracking_elapsed_ms")) for r in tracked if number(r.get("tracking_elapsed_ms")) is not None]),
        tracked_branches=tracked[0]["tracked_branches"],
        modes=sorted(set(str(r.get("tracking_mode")) for r in tracked)),
    )
    return section


def pooled_numbers(results, key):
    """Every usable number of the list field `key` of each result, in order."""
    out = []
    for result in results:
        listed = result.get(key)
        for value in listed if isinstance(listed, list) else []:
            if number(value) is not None:
                out.append(number(value))
    return out


def search_section(launches, machine):
    found, skipped = recorded_launches(launches, SEARCH_PLAN_NAME, machine)
    section = recorded_base("search", "Search time on the whole history", SEARCH_PLAN_NAME, machine, found, skipped)
    section.update(rows=None, common=None, none=None, reps=None, warmups=None, warnings=[])
    if not launches:
        return not_measured(section, "no search run in this result (the product sets a query and times the search to the end of the loaded history)")
    if not found:
        return not_measured(section, "the search run does not count: %s" % "; ".join(skipped))
    commits = (machine.get("dataset") or {}).get("commits")
    usable = []
    for launch in found:
        result = launch["result"]
        if result.get("search_rows") != result.get("commits"):
            section["skipped"].append("%s: the search looked at %s rows, not at every one of the %s commits" % (launch.get("file"), result.get("search_rows"), result.get("commits")))
        elif not (pooled_numbers([result], "search_common_ms") and pooled_numbers([result], "search_none_ms")):
            section["skipped"].append("%s: a query has no usable time" % launch.get("file"))
        elif type(result.get("search_common_matches")) is not int or type(result.get("search_none_matches")) is not int:
            section["skipped"].append("%s: a query has no match count" % launch.get("file"))
        else:
            usable.append(result)
    section["runs"] = len(usable)
    if not usable:
        return not_measured(section, "the search run does not count: %s" % "; ".join(section["skipped"]))
    first = usable[0]
    rows = first["search_rows"]
    warnings = []
    for result in usable:
        if result["search_none_matches"] != 0:
            warnings.append("the query that should match nothing matched %d rows: the figure may not be a scan with no match" % result["search_none_matches"])
        low, high = SEARCH_COMMON_SHARE
        if not (low * rows <= result["search_common_matches"] <= high * rows):
            warnings.append("the common query matched %d of %d rows (expected %d%% to %d%%): the generated history may have changed" % (
                result["search_common_matches"], rows, round(low * 100), round(high * 100)))
    section.update(
        status="RECORDED",
        reason="recorded beside the gates, never gated; the repetitions are inside each launch.",
        rows=rows,
        reps=first.get("search_reps"),
        warmups=first.get("search_warmups"),
        common={
            "query": first.get("search_common_query"),
            "matches": first["search_common_matches"],
            "ms": stats(pooled_numbers(usable, "search_common_ms")),
            "heap_bytes": stats([number(r.get("search_common_heap_bytes")) for r in usable if number(r.get("search_common_heap_bytes")) is not None]),
            "slices": stats([number(r.get("search_common_slices")) for r in usable if number(r.get("search_common_slices")) is not None]),
        },
        none={
            "query": first.get("search_none_query"),
            "matches": first["search_none_matches"],
            "ms": stats(pooled_numbers(usable, "search_none_ms")),
            "heap_bytes": stats([number(r.get("search_none_heap_bytes")) for r in usable if number(r.get("search_none_heap_bytes")) is not None]),
            "slices": stats([number(r.get("search_none_slices")) for r in usable if number(r.get("search_none_slices")) is not None]),
        },
        warnings=sorted(set(warnings)),
    )
    return section


def history_time_problem(result, long_file):
    """Why the times of a history result do not count, or None. `long_file` is the dataset's long file
    from machine.json, or None."""
    times = [number(result.get(key)) for _, key in HISTORY_TIME_KEYS]
    if any(t is None for t in times):
        return "a time is missing or is not a number"
    first, complete, text, first_blame, blame_complete = times
    if not (first <= complete and text <= first_blame <= blame_complete):
        return "the times are out of order (first entry %s, list %s, text %s, first blame %s, blame %s ms)" % tuple(
            "%.1f" % t for t in times)
    lines, blamed, entries = result.get("history_file_lines"), result.get("history_blamed_lines"), result.get("history_entries")
    if type(lines) is not int or lines <= 0 or blamed != lines:
        return "only %s of the %s lines were blamed: a complete blame blames every line" % (blamed, lines)
    if type(entries) is not int or entries <= 0:
        return "the list has no entries"
    if long_file and result.get("history_file") != long_file.get("path"):
        return "the run was on %s, not on the dataset's long file %s" % (result.get("history_file"), long_file.get("path"))
    return None


def stretch_memory_problem(launch, started_key):
    """Why the idle sample of a launch is not the memory figure, or None: it must exist and lie inside the
    idle stretch, which starts when the product has finished what it does before it idles (the moment its
    result gives under `started_key`, from the first statement of `main`)."""
    result, idle = launch["result"], sample(launch, "idle")
    if idle is None or number(idle.get("footprint_bytes")) is None:
        return "no memory sample"
    started, seconds, t_s = number(result.get(started_key)), number(result.get("idle_seconds")), number(idle.get("t_s"))
    if started is None or seconds is None or t_s is None:
        return "the result does not say when the idle stretch began, so the memory sample cannot be placed in it"
    # The product's clock starts at `main`; the sample's clock at the launch.
    begin = started + (number(result.get("main_start_after_launch_ms")) or 0.0)
    if t_s * 1000.0 < begin + CPU_MARGIN_MS:
        return "the memory sample (%.0f s after launch) was taken before the idle stretch began (%.1f s after launch)" % (t_s, begin / 1000.0)
    if t_s * 1000.0 > begin + seconds * 1000.0 - CPU_MARGIN_MS:
        return "the memory sample (%.0f s after launch) was taken after the idle stretch ended (%.1f s after launch)" % (t_s, (begin / 1000.0) + seconds)
    return None


def history_memory_problem(launch):
    """The same for a history launch: its idle stretch starts when the list, the text and the blame are shown."""
    return stretch_memory_problem(launch, "history_idle_started_ms")


def history_section(launches, machine):
    found, skipped = recorded_launches(launches, HISTORY_PLAN_NAME, machine)
    section = recorded_base("history", "File history and blame", HISTORY_PLAN_NAME, machine, [], skipped)
    section.update(times=None, memory=None, memory_reason=None, file=None, entries=None, file_lines=None,
                   blame_settle_ms=None, warnings=[])
    if not launches:
        return not_measured(section, "no history run in this result (the product opens the file history of the dataset's long file, then the File side with the blame, and idles)")
    long_file = (machine.get("dataset") or {}).get("long_file") if isinstance(machine.get("dataset"), dict) else None
    long_file = long_file if isinstance(long_file, dict) and long_file.get("path") else None
    timed, memory_launches = [], []
    for launch in found:
        why = history_time_problem(launch["result"], long_file)
        if why is not None:
            section["skipped"].append("%s: %s" % (launch.get("file"), why))
        else:
            timed.append(launch)
    section["runs"] = len(timed)
    if not timed:
        return not_measured(section, "the history run does not count: %s" % "; ".join(section["skipped"]))
    problems = []
    for launch in timed:
        why = history_memory_problem(launch)
        if why is None:
            memory_launches.append(launch)
        else:
            problems.append("%s: %s" % (launch.get("file"), why))
    section["skipped"].extend(problems)
    first = timed[0]["result"]
    warnings = []
    if long_file and type(long_file.get("commits")) is int:
        for launch in timed:
            entries = launch["result"]["history_entries"]
            if entries != long_file["commits"]:
                warnings.append("the list has %s entries, the dataset's long file has %s commits: the dataset or the list may have changed" % (thousands(entries), thousands(long_file["commits"])))
    section.update(
        status="RECORDED",
        reason="recorded beside the gates, never gated; each launch gives one figure of each time.",
        times=dict((key, stats([number(l["result"][field]) for l in timed])) for key, field in HISTORY_TIME_KEYS),
        file=first.get("history_file"),
        entries=first.get("history_entries"),
        file_lines=first.get("history_file_lines"),
        blame_settle_ms=first.get("history_blame_settle_ms"),
        warnings=sorted(set(warnings)),
    )
    # Iteration 6: one full lane-colour lookup of the blamed commits, when the launches have it. A result of an
    # older iteration has none and the section has no such key.
    lanes = [l["result"] for l in timed if number(l["result"].get("history_lane_lookup_ms")) is not None
             and all(type(l["result"].get(key)) is int and l["result"][key] > 0
                     for key in ("history_lane_lookup_commits", "history_lane_lookup_rows"))
             and type(l["result"].get("history_lane_lookup_found")) is int and l["result"]["history_lane_lookup_found"] >= 0]
    if lanes:
        section["lane_lookup"] = {
            "ms": stats([number(r["history_lane_lookup_ms"]) for r in lanes]),
            "commits": lanes[0]["history_lane_lookup_commits"],
            "found": lanes[0]["history_lane_lookup_found"],
            "rows": lanes[0]["history_lane_lookup_rows"],
        }
    if memory_launches:
        section["memory"] = {
            "runs": len(memory_launches),
            "footprint_bytes": stats([number(sample(l, "idle")["footprint_bytes"]) for l in memory_launches]),
            "rss_bytes": stats([number(sample(l, "idle").get("rss_bytes")) for l in memory_launches if number(sample(l, "idle").get("rss_bytes")) is not None]),
            "sample_t_s": sample(memory_launches[0], "idle").get("t_s"),
            "idle_seconds": number(memory_launches[0]["result"].get("idle_seconds")),
        }
    else:
        section["memory_reason"] = "; ".join(problems)
    return section


def tab_count_problem(result, exact=TABS_EXPECTED):
    """Why a result of a tabs run does not show the tabs it should, or None. `exact` None: any
    count of at least two (the restored start takes its tab count as an argument)."""
    opened = result.get("tabs_open")
    if exact is None:
        if type(opened) is not int or opened < 2:
            return "%s tabs were open, fewer than two" % opened
    elif opened != exact:
        return "%s tabs were open, not %d" % (opened, exact)
    return None


def idle_tabs_section(launches, machine):
    found, skipped = recorded_launches(launches, TABS_PLAN_NAME, machine)
    section = recorded_base("idle_tabs", "Idle memory with three tabs open", TABS_PLAN_NAME, machine, [], skipped)
    section.update(footprint_bytes=None, rss_bytes=None, sample_t_s=None, idle_seconds=None, tabs_open=None, loaded_ms=None)
    if not launches:
        return not_measured(section, "no idle-tabs run in this result (three repositories open as tabs, all loaded, idle, the memory read from outside)")
    usable = []
    for launch in found:
        result, idle = launch["result"], sample(launch, "idle")
        why = tab_count_problem(result)
        if why is None and result.get("tabs_started") != TABS_EXPECTED:
            why = "%s of the tabs were loaded, not all %d" % (result.get("tabs_started"), TABS_EXPECTED)
        if why is None and (idle is None or number(idle.get("footprint_bytes")) is None):
            why = "no memory sample"
        if why is None:
            usable.append((result, idle))
        else:
            section["skipped"].append("%s: %s" % (launch.get("file"), why))
    section["runs"] = len(usable)
    if not usable:
        return not_measured(section, "the idle-tabs run does not count: %s" % "; ".join(section["skipped"]))
    section.update(
        status="RECORDED",
        reason="recorded beside the gates, never gated.",
        footprint_bytes=stats([number(i["footprint_bytes"]) for _, i in usable]),
        rss_bytes=stats([number(i.get("rss_bytes")) for _, i in usable if number(i.get("rss_bytes")) is not None]),
        sample_t_s=usable[0][1].get("t_s"),
        idle_seconds=number(usable[0][0].get("idle_seconds")),
        tabs_open=TABS_EXPECTED,
        loaded_ms=stats([number(r.get("tabs_loaded_ms")) for r, _ in usable if number(r.get("tabs_loaded_ms")) is not None]),
    )
    return section


def first_rows_restored_section(launches, machine):
    found, skipped = recorded_launches(launches, RESTORED_PLAN_NAME, machine)
    section = recorded_base("first_rows_restored", "First rows with restored tabs", RESTORED_PLAN_NAME, machine, [], skipped)
    section.update(since_launch_ms=None, since_main_ms=None, tabs_open=None, tabs_started=None, warnings=[])
    if not launches:
        return not_measured(section, "no first-rows-restored run in this result (the window starts from a saved session of three tabs)")
    usable = []
    for launch in found:
        result = launch["result"]
        why = tab_count_problem(result, exact=None)
        if why is None and number(result.get("first_rows_since_launch_ms")) is None:
            why = "no first_rows_since_launch_ms"
        if why is None:
            usable.append(result)
        else:
            section["skipped"].append("%s: %s" % (launch.get("file"), why))
    section["runs"] = len(usable)
    if not usable:
        return not_measured(section, "the first-rows-restored run does not count: %s" % "; ".join(section["skipped"]))
    warnings = []
    if any(r.get("tabs_started") != 1 for r in usable):
        warnings.append("more than the active tab was loaded at the first rows: the restored start should load only the tab that was active")
    section.update(
        status="RECORDED",
        reason="recorded beside the gates, never gated.",
        since_launch_ms=stats([number(r["first_rows_since_launch_ms"]) for r in usable]),
        since_main_ms=stats([number(r.get("first_rows_ms")) for r in usable if number(r.get("first_rows_ms")) is not None]),
        tabs_open=usable[0].get("tabs_open"),
        tabs_started=usable[0].get("tabs_started"),
        warnings=warnings,
    )
    return section


def drawable_bytes_of(result):
    """The bytes of one window drawable for the window the result reports, or None."""
    w, h, k = (number(result.get(key)) for key in ("window_width", "window_height", "scale_factor"))
    if not (w and h and k):
        return None
    return int(round(w * k)) * int(round(h * k)) * 4 + DRAWABLE_PADDING_BYTES


def level_of(drawables, drawable_bytes):
    if drawable_bytes is None:
        return "unknown"
    if drawables is None:
        return "unclear"
    return {2: "low", 3: "high"}.get(drawables, "%d drawables" % drawables)


def window_buffer_run(launch, mem_sample, fallback_bytes=None):
    """The IOSurface figure of one launch beside its footprint, or None when the sample has none (an
    older result, or a call of `footprint` that failed). Malformed fields never void the launch: they
    are left out. `fallback_bytes` is the drawable size to use when the result does not say what its
    window was (the idle run of the empty window does not)."""
    total = number(mem_sample.get("iosurface_bytes")) if mem_sample else None
    if total is None:
        return None
    result = launch.get("result") or {}
    per = drawable_bytes_of(result)
    source = "window" if per else None
    if per is None and fallback_bytes:
        per, source = fallback_bytes, "other runs"
    drawables = None
    if per:
        ratio = total / per
        if round(ratio) >= 1 and abs(ratio - round(ratio)) <= DRAWABLE_TOLERANCE:
            drawables = int(round(ratio))
    regions = number(mem_sample.get("iosurface_regions"))
    return {
        "name": os.path.splitext(os.path.basename(launch.get("file") or launch.get("scenario") or "?"))[0],
        "scenario": launch.get("scenario"),
        "dataset": result.get("dataset"),
        "footprint_bytes": number(mem_sample.get("footprint_bytes")),
        "iosurface_bytes": int(total),
        "iosurface_regions": None if regions is None else int(regions),
        "drawable_bytes": per,
        "drawable_bytes_from": source,
        "drawables": drawables,
        "level": level_of(drawables, per),
    }


def window_buffers_section(idle_launches, tab_launches, history_launches=(), hide_launches=()):
    """The window-buffer figure of every idle run that has one: the idle runs of the empty window and
    of the dataset (valid launches), the idle run with three tabs and the idle run with the history
    open (counted recorded launches)."""
    launches = list(idle_launches) + list(tab_launches) + list(history_launches) + list(hide_launches)
    # The product pins the window of every run to one size: a run that does not report its window takes
    # the size the other runs agree on, and none when they do not agree.
    known = set(drawable_bytes_of(l.get("result") or {}) for l in launches) - {None}
    fallback = known.pop() if len(known) == 1 else None
    runs = []
    for launch in launches:
        run = window_buffer_run(launch, sample(launch, "idle"), fallback)
        if run is not None:
            runs.append(run)
    if not runs:
        return {
            "id": "window_buffers",
            "title": WINDOW_BUFFERS_TITLE,
            "status": NOT_YET,
            "reason": "no idle run has an IOSurface figure (older results, or `footprint` gave none)",
            "runs": [],
        }
    return {
        "id": "window_buffers",
        "title": WINDOW_BUFFERS_TITLE,
        "status": RECORDED,
        "reason": "recorded beside the idle footprint, never gated.",
        "runs": runs,
    }


def number_list(value):
    """A list of at least one finite non-negative number (no booleans), as floats; None for anything else."""
    if not isinstance(value, list) or not value:
        return None
    numbers = [number(v) for v in value]
    return None if any(n is None for n in numbers) else numbers


def hide_problem(result):
    """Why a hide-solo result does not count, or None: its times must be there, one call time for each time to the
    frame, and the hide must have removed rows of the whole history."""
    for key in HIDE_STEP_KEYS:
        frame, call = number_list(result.get(key + "_ms")), number_list(result.get(key + "_call_ms"))
        if frame is None or call is None:
            return "the times of the %s step are missing or are not numbers" % key
        if len(frame) != len(call):
            return "the %s step has %d times to the frame and %d call times" % (key, len(frame), len(call))
    total, after, solo = result.get("hide_rows_total"), result.get("hide_rows_after_hide"), result.get("hide_rows_after_solo")
    if type(total) is not int or total <= 0 or total != result.get("commits"):
        return "the whole history is %s rows in the result, not its %s commits" % (
            thousands(total) if type(total) is int else "?", thousands(result["commits"]) if type(result.get("commits")) is int else "?")
    if type(after) is not int or after >= total:
        return "the hide removed no row (%s rows shown of %s)" % (thousands(after) if type(after) is int else "?", thousands(total))
    if type(solo) is not int or not 0 < solo <= total:
        return "the rows shown after the solo are missing or out of range"
    if not isinstance(result.get("hide_branch"), str) or not result["hide_branch"]:
        return "the result does not name the branch"
    return None


def hide_solo_section(launches, machine):
    found, skipped = recorded_launches(launches, HIDE_PLAN_NAME, machine)
    section = recorded_base("hide_solo", "Hide, solo and show all", HIDE_PLAN_NAME, machine, [], skipped)
    section.update(steps=None, memory=None, memory_reason=None, branch=None, candidates=None, rows_total=None,
                   rows_after_hide=None, rows_after_solo=None, rows_removed=None, reps=None, warmups=None, warnings=[])
    if not launches:
        return not_measured(section, "no hide-solo run in this result (the product hides, solos and shows all branches of the dataset and idles with a branch soloed)")
    timed, memory_launches, problems = [], [], []
    for launch in found:
        why = hide_problem(launch["result"])
        if why is not None:
            section["skipped"].append("%s: %s" % (launch.get("file"), why))
        else:
            timed.append(launch)
    section["runs"] = len(timed)
    if not timed:
        return not_measured(section, "the hide-solo run does not count: %s" % "; ".join(section["skipped"]))
    for launch in timed:
        why = stretch_memory_problem(launch, "hide_idle_started_ms")
        if why is None:
            memory_launches.append(launch)
        else:
            problems.append("%s: %s" % (launch.get("file"), why))
    section["skipped"].extend(problems)
    results = [l["result"] for l in timed]
    first = results[0]
    branches = sorted(set(r["hide_branch"] for r in results))
    warnings = []
    if len(branches) > 1:
        warnings.append("the launches chose different branches (%s): their times are pooled" % ", ".join(branches))
    section.update(
        status="RECORDED",
        reason="recorded beside the gates, never gated; the repetitions are inside each launch.",
        steps=dict((key, {"frame_ms": stats(pooled_numbers(results, key + "_ms")),
                          "call_ms": stats(pooled_numbers(results, key + "_call_ms"))}) for key in HIDE_STEP_KEYS),
        branch=first["hide_branch"],
        candidates=first.get("hide_candidates") if type(first.get("hide_candidates")) is int else None,
        rows_total=first["hide_rows_total"],
        rows_after_hide=first["hide_rows_after_hide"],
        rows_after_solo=first["hide_rows_after_solo"],
        rows_removed=first["hide_rows_total"] - first["hide_rows_after_hide"],
        reps=first.get("hide_reps"),
        warmups=first.get("hide_warmups"),
        warnings=warnings,
    )
    if memory_launches:
        first_memory = memory_launches[0]["result"]
        section["memory"] = {
            "runs": len(memory_launches),
            "footprint_bytes": stats([number(sample(l, "idle")["footprint_bytes"]) for l in memory_launches]),
            "rss_bytes": stats([number(sample(l, "idle").get("rss_bytes")) for l in memory_launches if number(sample(l, "idle").get("rss_bytes")) is not None]),
            "sample_t_s": sample(memory_launches[0], "idle").get("t_s"),
            "idle_seconds": number(first_memory.get("idle_seconds")),
            "rows_shown": first_memory.get("hide_idle_rows_shown") if type(first_memory.get("hide_idle_rows_shown")) is int else None,
            "hidden_branches": first_memory.get("hide_idle_hidden_branches") if type(first_memory.get("hide_idle_hidden_branches")) is int else None,
        }
    else:
        section["memory_reason"] = "; ".join(problems)
    return section


def recorded_sections(launches, machine):
    """The three speed measurements of iteration 3, recorded and never gated: from the launches of
    their own plan names. A launch that failed or does not count leaves its section NOT MEASURED with
    the reason; it is never a problem of the run."""
    sections = {
        "change_to_view": change_to_view_section(launches, machine),
        "idle_cpu": idle_cpu_section(launches, machine),
        "ahead_behind": ahead_behind_section(launches, machine),
        "search": search_section(launches, machine),
        "idle_tabs": idle_tabs_section(launches, machine),
        "first_rows_restored": first_rows_restored_section(launches, machine),
    }
    # Iteration 5: only a result that planned or ran the history launches has the section, so a result of
    # an older iteration renders as it always did.
    plan = machine.get("recorded_plan")
    if any(l.get("scenario") == HISTORY_PLAN_NAME for l in launches) or (isinstance(plan, dict) and HISTORY_PLAN_NAME in plan):
        sections["history"] = history_section(launches, machine)
    # Iteration 6: the same for the hide, solo and show all launch.
    if any(l.get("scenario") == HIDE_PLAN_NAME for l in launches) or (isinstance(plan, dict) and HIDE_PLAN_NAME in plan):
        sections["hide_solo"] = hide_solo_section(launches, machine)
    return sections


def is_gated(machine):
    """True when the gates apply to this result: it was measured on the gate dataset, or on none (the
    gates then say "not measured"). Any other dataset is recorded and never gated."""
    name = (machine.get("dataset") or {}).get("name")
    return name is None or name == GATE_DATASET


def recorded_only_gates(gates, name):
    """The gates of a result on a recorded-only dataset: the figures against the limits are kept as
    values, but nothing passes or fails."""
    out = []
    for g in gates:
        g = dict(g)
        if g["value"] is not None:
            g.update(
                status=RECORDED,
                reason="recorded, not gated: the data set is %s and the gates apply only to %s "
                "(the maintainer's decision of 2026-12-06). Limit for reference: %s." % (name, GATE_DATASET, g["limit"]),
            )
        out.append(g)
    return out


def verdict_of(gates):
    statuses = [g["status"] for g in gates]
    if FAIL in statuses:
        return "FAIL"
    if RECORDED in statuses:
        return RECORDED_VERDICT
    if all(s == NOT_YET for s in statuses):
        return "NOTHING GATED YET"
    if all(s == PASS for s in statuses):
        return "PASS"
    return "PASS SO FAR (some gates not measured)"


def figures_of(valid):
    """The figures of the valid runs, one group per scenario and dataset (see `figure_key`). The
    groups without a dataset, `startup` and `idle`, are always present (None when there is no run)."""
    groups = {}
    for run in valid:
        groups.setdefault((kind_of(run), run["result"].get("dataset")), []).append(run)
    figures = {"startup": None, "idle": None}
    for (scenario, dataset), runs in sorted(groups.items(), key=lambda item: (item[0][0], item[0][1] or "")):
        fig = idle_figures(runs) if scenario == "idle" else start_figures(runs)
        frames = frame_figures(frames_of(runs))
        if frames:
            fig["frame_ms"] = frames
        figures[figure_key(scenario, dataset)] = fig
    return figures


def machine_key(machine):
    return (machine.get("model_identifier"), machine.get("chip"), machine.get("memory_bytes"))


def scroll_frames_launch_problem(launch):
    """Why a launch of the five 90-second scroll launches gives no frame figures, or None when it does: the product's
    result is not a scroll result, its window had a problem, the window stopped drawing for a second or more (a stall
    makes the percentiles mean nothing), or it has no usable frame list."""
    result = launch["result"]
    if result.get("scenario") != "scroll":
        return "the result is of scenario %s, not scroll" % result.get("scenario")
    run = {"result": result}
    for text in (window_problem_of(run), stall_problem_of(run)):
        if text:
            return text
    if not frames_of([run]):
        return "no usable frame_ms list"
    return None


def scroll_frames_section(launches, machine):
    """The frame timing of the five 90-second scroll launches: per figure the median of the launches, with the lowest
    and the highest, and how many launches were valid of how many were planned. None when the run neither planned
    nor made such a launch. Recorded and never gated: a launch that does not count is listed under `skipped` and
    only makes the figure incomplete."""
    plan = machine.get("recorded_plan") if isinstance(machine.get("recorded_plan"), dict) else {}
    planned = plan.get(SCROLL_FRAMES_PLAN_NAME) if type(plan.get(SCROLL_FRAMES_PLAN_NAME)) is int else None
    mine = [l for l in launches if l.get("scenario") == SCROLL_FRAMES_PLAN_NAME and not l.get("warmup")]
    if not mine and SCROLL_FRAMES_PLAN_NAME not in plan:
        return None
    found, skipped = recorded_launches(mine, SCROLL_FRAMES_PLAN_NAME, machine)
    per_launch = []
    for launch in found:
        problem = scroll_frames_launch_problem(launch)
        if problem:
            skipped.append("%s: %s" % (launch.get("file") or SCROLL_FRAMES_PLAN_NAME, problem))
            continue
        figures = frame_figures(frames_of([{"result": launch["result"]}]))
        row = {"file": launch.get("file"), "n": figures["n"]}
        row.update((key, figures[key]) for key in SCROLL_FRAMES_KEYS)
        first_rows = launch["result"].get(FIRST_ROWS_FIELD)
        row[FIRST_ROWS_FIELD] = number(first_rows)
        per_launch.append(row)
    valid = len(per_launch)
    seconds = machine.get("scroll_frames_seconds") if type(machine.get("scroll_frames_seconds")) is int else None
    section = {
        "id": "scroll_frames",
        "title": "Frame timing, median of the %d-second scroll launches" % (seconds if seconds is not None else 90),
        "status": NOT_YET,
        "reason": None,
        "planned": planned,
        "valid": valid,
        "complete": None if planned is None else valid >= planned,
        "label": "median of %d of %d" % (valid, planned) if planned is not None else "median of %d launches" % valid,
        "seconds": seconds,
        "figures": None,
        "first_rows_since_launch_ms": None,
        "launches": per_launch,
        "skipped": skipped,
    }
    if not per_launch:
        section["reason"] = "no valid 90-second scroll launch (%s planned)" % (planned if planned is not None else "number not recorded")
        return section
    section["status"] = RECORDED
    section["figures"] = dict((key, stats([row[key] for row in per_launch])) for key in SCROLL_FRAMES_KEYS)
    section["first_rows_since_launch_ms"] = stats([row[FIRST_ROWS_FIELD] for row in per_launch if row[FIRST_ROWS_FIELD] is not None])
    return section


def summarise(folder):
    machine = read_json(os.path.join(folder, "machine.json"))
    launches = read_launches(folder)
    apart = (DIFF_PLAN_NAME, SCROLL_FRAMES_PLAN_NAME) + RECORDED_SPEED_NAMES
    measured = [l for l in launches if not l.get("warmup") and l.get("scenario") not in apart]
    diff_launches = [l for l in launches if not l.get("warmup") and l.get("scenario") == DIFF_PLAN_NAME]
    speed_launches = [l for l in launches if not l.get("warmup") and l.get("scenario") in RECORDED_SPEED_NAMES]
    frames_launches = [l for l in launches if not l.get("warmup") and l.get("scenario") == SCROLL_FRAMES_PLAN_NAME]
    valid, discarded = [], []
    for launch in measured:
        reason = invalid_reason(launch)
        if reason is None:
            valid.append(launch)
        else:
            discarded.append({"file": launch.get("file"), "scenario": launch.get("scenario"), "reason": reason})

    # A --recorded-only run has no gate launch: no gate, no gate attempt, no plan to count.
    recorded_only = bool(machine.get("recorded_only"))
    problems = []
    for scenario, planned in sorted(({} if recorded_only else (machine.get("plan") or {})).items()):
        # Neither is gated: the diff and the 90-second scroll launches are recorded figures. The script plans the second under
        # `recorded_plan` only, but a count of them that reached `plan` must not make a run unofficial.
        if scenario in (DIFF_PLAN_NAME, SCROLL_FRAMES_PLAN_NAME):
            continue
        got = len(runs_named(valid, scenario))
        if got < planned:
            problems.append("%s: only %d of %d planned runs are valid" % (scenario, got, planned))
    for run in valid:
        for text in (window_problem_of(run), stall_problem_of(run)):
            if text:
                problems.append("%s: %s" % (run.get("file"), text))
    if machine.get("quick"):
        problems.append("quick run: it tests the script, its figures are not results")
    if machine.get("forced"):
        problems.append("forced run: the run conditions were overridden (%s)" % ", ".join(machine.get("overridden") or ["?"]))
    if machine.get("tree_clean") is False:
        problems.append("the working tree was not clean when the run started")
    attempt = machine.get("attempt")
    if not recorded_only and not (isinstance(attempt, int) and ATTEMPTS[0] <= attempt <= ATTEMPTS[1]):
        problems.append("attempt %s is outside %d to %d" % (attempt, ATTEMPTS[0], ATTEMPTS[1]))
    official = not problems and not recorded_only

    plan = machine.get("plan") or {}
    expected = (machine.get("dataset") or {}).get("commits")
    dataset_name = (machine.get("dataset") or {}).get("name")
    if dataset_name == REFS_DATASET and type(expected) is int:
        expected += REFS_EXTRA_COMMITS
    gate_name = GATE_DATASET if is_gated(machine) else dataset_name
    gates = [
        gate_first_rows(valid, plan, expected, gate_name),
        gate_idle(valid, plan, expected, gate_name),
        gate_growth(valid, plan, expected, gate_name),
    ]
    if not is_gated(machine):
        gates = recorded_only_gates(gates, dataset_name)
    if recorded_only:
        gates = []
    figures = figures_of(valid)
    frames = dict((k, f["frame_ms"]) for k, f in figures.items() if f and f.get("frame_ms"))
    if frames:
        frame_timing = {
            "status": "RECORDED",
            "reason": "recorded and compared with the previous result, never gated. The comparison table "
            "shows a drop from the previous iteration; nothing flags it automatically, and it does not "
            "fail an iteration.",
            "figures": frames,
        }
    else:
        frame_timing = {
            "status": NOT_YET,
            "reason": "no result has a frame_ms list (the per-frame intervals of a scroll run). When "
            "one does, frame timing is recorded and compared with the previous result, but it does "
            "not fail an iteration.",
        }
    summary = {
        "schema_version": SCHEMA_VERSION,
        "id": "%s/%s" % (os.path.basename(os.path.dirname(os.path.abspath(folder))), os.path.basename(os.path.abspath(folder))),
        "label": machine.get("label"),
        "attempt": attempt,
        "dataset": machine.get("dataset"),
        "start_utc": machine.get("start_utc"),
        "quick": bool(machine.get("quick")),
        "forced": bool(machine.get("forced")),
        "official": official,
        "problems": problems,
        "machine": {
            "model_identifier": machine.get("model_identifier"),
            "model": machine.get("model"),
            "chip": machine.get("chip"),
            "memory_bytes": machine.get("memory_bytes"),
            "macos_version": machine.get("macos_version"),
            "display_mode": machine.get("display_mode"),
        },
        "conditions": {
            "power": machine.get("power"),
            "load_average_start": machine.get("load_average_start"),
            "load_average_end": machine.get("load_average_end"),
            "git_commit": machine.get("git_commit"),
            "tree_clean": machine.get("tree_clean"),
            "rustc": machine.get("rustc"),
            "memory_tool": machine.get("memory_tool"),
            "waited_s": machine.get("waited_s"),
        },
        "gates": gates,
        "verdict": RECORDED_ONLY_VERDICT if recorded_only else verdict_of(gates),
        "recorded_only": recorded_only,
        "frame_timing": frame_timing,
        "figures": figures,
        "diff": diff_section(diff_launches, machine),
        "recorded": recorded_sections(speed_launches, machine),
        "window_buffers": window_buffers_section(
            [l for l in valid if kind_of(l) == "idle"],
            recorded_launches(speed_launches, TABS_PLAN_NAME, machine)[0],
            recorded_launches(speed_launches, HISTORY_PLAN_NAME, machine)[0],
            recorded_launches(speed_launches, HIDE_PLAN_NAME, machine)[0],
        ),
        "discarded": discarded,
        "comparison": None,
    }
    # Only a result that planned or ran the 90-second launches has the section, so a result of an older run keeps
    # its summary as it always was.
    frames = None if recorded_only else scroll_frames_section(frames_launches, machine)
    if frames is not None:
        summary["scroll_frames"] = frames
    return summary


# ---------------------------------------------------------------------------------------------
# Comparison with the previous result.
# ---------------------------------------------------------------------------------------------
COMPARED_MS = ("first_frame_ms", "since_launch_ms", FIRST_ROWS_FIELD)
COMPARED_BYTES = ("footprint_bytes", "rss_bytes")


def compared_figures(summary):
    """(name, unit, value) for the figures that are compared between results. A figure is named
    after its group (scenario, and `@dataset`), so it is only ever compared with the same scenario
    on the same dataset; results without a dataset compare with each other."""
    out = []
    for key, fig in sorted(summary["figures"].items()):
        if not fig:
            continue
        for field, unit in [(f, "ms") for f in COMPARED_MS] + [(f, "bytes") for f in COMPARED_BYTES]:
            if fig.get(field):
                out.append(("%s %s (median)" % (key, field), unit, fig[field]["median"]))
        frames = fig.get("frame_ms")
        if frames:
            for name in ("median", "p95", "p99"):
                out.append(("%s frame_ms %s" % (key, name), "ms", frames[name]))
    # The median of the five 90-second launches, from the runs that have it; a run without it has no such rows.
    section = summary.get("scroll_frames")
    if section and section.get("figures"):
        for name in ("median", "p95", "p99"):
            key = figure_key(SCROLL_FRAMES_PLAN_NAME, (summary.get("dataset") or {}).get("name"))
            out.append(("%s frame_ms %s (median of launches)" % (key, name), "ms", section["figures"][name]["median"]))
    return out


def find_previous(summary, results_root):
    """The latest earlier official result of the same machine, from the committed summary.json files.
    A run of a comparison of two builds (`COMPARISONS`) is no version's result and is never taken. A baseline
    (`BASELINES`) is taken only for the label it was made for, and then before any other result."""
    best, baseline = None, None
    pattern = os.path.join(results_root, "*", "attempt-*", "summary.json")
    for path in glob.glob(pattern):
        try:
            other = read_json(path)
        except (OSError, ValueError):
            continue
        if other.get("id") == summary["id"] or not other.get("official"):
            continue
        if other.get("label") in COMPARISONS:
            continue
        if machine_key(other.get("machine") or {}) != machine_key(summary["machine"]):
            continue
        if not (other.get("start_utc") and other["start_utc"] < summary["start_utc"]):
            continue
        made_for = BASELINES.get(other.get("label"))
        if made_for is None:
            if best is None or other["start_utc"] > best["start_utc"]:
                best = other
        elif made_for == summary["label"] and (baseline is None or other["start_utc"] > baseline["start_utc"]):
            baseline = other
    return baseline or best


def missing_baseline(summary):
    """The warning for a round's run that was not compared with its baseline (`BASELINES`), else None."""
    wanted = sorted(label for label, of in BASELINES.items() if of == summary["label"])
    previous = (summary.get("comparison") or {}).get("previous") or {}
    if summary.get("recorded_only") or not wanted or previous.get("label") in wanted:
        return None
    return ("WARNING: the baseline of this run is missing. No official result labelled %s, of this machine and started "
            "before this run, is under the results folder. Add it there and run analyze.py on this run again."
            % " or ".join("`%s`" % label for label in wanted))


def compare(summary, previous):
    before = dict((name, value) for name, _unit, value in compared_figures(previous))
    rows = []
    for name, unit, value in compared_figures(summary):
        if name not in before or before[name] in (None, 0):
            continue
        delta = value - before[name]
        rows.append(
            {
                "name": name,
                "unit": unit,
                "previous": before[name],
                "current": value,
                "delta": delta,
                "delta_pct": 100.0 * delta / before[name],
            }
        )
    return {
        "previous": {"id": previous["id"], "label": previous["label"], "attempt": previous["attempt"], "start_utc": previous["start_utc"]},
        "figures": rows,
    }


# ---------------------------------------------------------------------------------------------
# Text.
# ---------------------------------------------------------------------------------------------
def ms(value):
    return "-" if value is None else "%.1f" % value


def mb(value):
    return "-" if value is None else "%.1f" % (value / 1e6)


def stat_row(label, st, fmt):
    if not st:
        return "| %s | - | - | - | 0 |" % label
    return "| %s | %s | %s | %s | %d |" % (label, fmt(st["median"]), fmt(st["min"]), fmt(st["max"]), st["n"])


def render_speed_section(s):
    """The lines of the section of the three speed measurements, recorded and never gated."""
    lines = []
    add = lines.append
    add("## Speed measurements (RECORDED, NOT GATED)")
    add("")
    add("The time from a change on disk to the view, the idle processor use with the watcher on, and the time for")
    add("the ahead and behind counts. Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict,")
    add("the exit code or whether the run is official. Each is read from launches planned under `recorded_plan`.")
    add("")
    rec = s["recorded"]
    c = rec["change_to_view"]
    add("### %s" % c["title"])
    add("")
    if c["status"] != "RECORDED":
        add("%s: %s" % (c["status"], c["reason"]))
    else:
        add("A new file is made in a throwaway copy of the data set by the script; the product has the repository open with")
        add("the watcher on. Milliseconds from the moment before the file was made to the state seen, and to the end of the")
        add("frame that drew it. %s timed repetitions after %s discarded (%d dropped as unusable)." % (c["reps"], c["warmups"], c["dropped"]))
        add("")
        add("| Figure | Median | Min | Max | Runs |")
        add("|---|---|---|---|---|")
        add(stat_row("Change to the view showing it", c["view"], ms))
        add(stat_row("Change to the state (before the frame)", c["state"], ms))
    add("")
    u = rec["idle_cpu"]
    add("### %s" % u["title"])
    add("")
    if u["status"] != "RECORDED":
        add("%s: %s" % (u["status"], u["reason"]))
    else:
        add("The repository open, the watcher on, nothing happening for %.0f s. The processor time of the product is read twice" % u["idle_seconds"])
        add("from outside with `ps` (resolution 10 ms), inside the idle stretch. One core is 100 %.")
        add("")
        add("| Figure | Median | Min | Max | Runs |")
        add("|---|---|---|---|---|")
        add(stat_row("Processor seconds over the stretch", u["cpu_s"], lambda v: "%.2f" % v))
        add(stat_row("Seconds between the two readings", u["window_s"], lambda v: "%.1f" % v))
        add(stat_row("Percent of one core", u["percent"], lambda v: "%.2f" % v))
    for why in u["skipped"]:
        add("- Not counted: %s" % why)
    add("")
    a = rec["ahead_behind"]
    add("### %s" % a["title"])
    add("")
    if a["status"] != "RECORDED":
        add("%s: %s" % (a["status"], a["reason"]))
    else:
        add("%s local branches have an upstream; the step ran in mode: %s. Milliseconds after the repository was opened." % (
            a["tracked_branches"], ", ".join(a["modes"])))
        add("")
        add("| Figure | Median | Min | Max | Runs |")
        add("|---|---|---|---|---|")
        add(stat_row("From the first statement of `main` to the counts", a["since_main_ms"], ms))
        add(stat_row("From the launcher's clock to the counts", a["since_launch_ms"], ms))
        add(stat_row("The step's own time (Git work)", a["step_ms"], ms))
    add("")
    lines.extend(render_iteration4_figures(rec))
    if rec.get("history"):
        lines.extend(render_iteration5_figures(rec["history"]))
    if rec.get("hide_solo"):
        lines.extend(render_iteration6_figures(rec["hide_solo"]))
    return lines


def thousands(value):
    return "{:,}".format(int(value))


def render_iteration4_figures(rec):
    """The three figures of iteration 4: recorded, not gated."""
    lines = []
    add = lines.append
    add("## Search, tabs and restored tabs (RECORDED, NOT GATED)")
    add("")
    add("Three figures the maintainer asked to record from iteration 4 without a gate (decision of 2026-12-10).")
    add("Nothing here changes a gate, the verdict, the exit code or whether the run is official. A figure that could")
    add("not be taken says NOT MEASURED with the reason, loudly, and is never a pass or a failure.")
    add("")
    q = rec["search"]
    add("### %s (RECORDED, NOT GATED)" % q["title"])
    add("")
    if q["status"] != "RECORDED":
        add("**%s**: %s" % (q["status"], q["reason"]))
    else:
        add("From the query being set to the search having caught up with all %s loaded commits, in the real window"
            " (the frames drive the search). %s timed repetitions after %s discarded, in each of %d launches, pooled."
            % (thousands(q["rows"]), q["reps"], q["warmups"], q["runs"]))
        add("")
        add("The time is paced by the frames: the search runs one slice of about half a millisecond in each frame, so the"
            " figure is mostly the number of slices times the frame interval. It is the time a user waits for the count"
            " to settle, not processor time. Slices: the median over the launches, of the last repetition of each.")
        add("")
        add("| Query | Matches | Median | Min | Max | Samples | Slices |")
        add("|---|---|---|---|---|---|---|")
        for label, part in (("common word", q["common"]), ("matches nothing", q["none"])):
            st = part["ms"]
            sl = part["slices"] and part["slices"]["median"]
            add("| `%s` (%s) | %s | %s | %s | %s | %d | %s |" % (part["query"], label, thousands(part["matches"]), ms(st["median"]), ms(st["min"]), ms(st["max"]), st["n"], "n/a" if sl is None else thousands(sl)))
        for w in q["warnings"]:
            add("- WARNING: %s" % w)
    for why in q["skipped"]:
        add("- Not counted: %s" % why)
    add("")
    t = rec["idle_tabs"]
    add("### %s (RECORDED, NOT GATED)" % t["title"])
    add("")
    if t["status"] != "RECORDED":
        add("**%s**: %s" % (t["status"], t["reason"]))
    else:
        add("Three repositories open as tabs (the active one and two in the background, all loaded, refresh paused),"
            " idle for %.0f s, the physical footprint read with `/usr/bin/footprint` %s s after launch. Megabytes"
            " (1 MB = 1,000,000 bytes)." % (t["idle_seconds"] or 0, t["sample_t_s"]))
        add("")
        add("| Figure | Median | Min | Max | Runs |")
        add("|---|---|---|---|---|")
        add(stat_row("Footprint", t["footprint_bytes"], mb))
        add(stat_row("Resident size", t["rss_bytes"], mb))
        add(stat_row("Time to open and load the two other tabs", t["loaded_ms"], ms))
    for why in t["skipped"]:
        add("- Not counted: %s" % why)
    add("")
    r = rec["first_rows_restored"]
    add("### %s (RECORDED, NOT GATED)" % r["title"])
    add("")
    if r["status"] != "RECORDED":
        add("**%s**: %s" % (r["status"], r["reason"]))
    else:
        add("The window starts from a saved session of %d tabs (copies of the data set) with the 100,000-commit repository as the active tab;"
            " measured as the first rows gate is (launcher's clock to the first frame with rows). %s tab(s) loaded at that point."
            % (r["tabs_open"], r["tabs_started"]))
        add("")
        add("| Figure | Median | Min | Max | Runs |")
        add("|---|---|---|---|---|")
        add(stat_row("First rows since launch", r["since_launch_ms"], ms))
        add(stat_row("First rows since the first statement of `main`", r["since_main_ms"], ms))
        for w in r["warnings"]:
            add("- WARNING: %s" % w)
    for why in r["skipped"]:
        add("- Not counted: %s" % why)
    add("")
    return lines


def render_iteration5_figures(h):
    """The file history and blame figures of iteration 5: recorded, not gated."""
    lines = []
    add = lines.append
    add("## %s (RECORDED, NOT GATED)" % h["title"])
    add("")
    add("Five figures the maintainer decided to record from iteration 5 without a gate (decision 13): four times and the idle")
    add("memory with the history open. Nothing here changes a gate, the verdict, the exit code or whether the run is official.")
    add("A figure that could not be taken says NOT MEASURED with the reason, loudly, and is never a pass or a failure.")
    add("")
    if h["status"] != RECORDED:
        add("**%s**: %s" % (h["status"], h["reason"]))
        for why in h["skipped"]:
            add("- Not counted: %s" % why)
        add("")
        return lines
    add("The file is `%s` of the dataset (%s entries in its history across the rename, %s lines). The product opens its history at"
        " the commit `HEAD` names, on the Diff side, then asks for the File side with \"Show blame\" on and both switches off,"
        " in the real window with the installed `git`. Milliseconds, from the request to the end of the frame that shows the point;"
        " %d launch(es), one figure of each in each." % (
            h["file"], thousands(h["entries"]) if type(h["entries"]) is int else "?",
            thousands(h["file_lines"]) if type(h["file_lines"]) is int else "?", h["runs"]))
    add("")
    add("| Figure | Median | Min | Max | Runs |")
    add("|---|---|---|---|---|")
    t = h["times"]
    add(stat_row("First history entry (open request to the first entry shown)", t["first_entry_ms"], ms))
    add(stat_row("Full history list (open request to the end of the list shown)", t["list_complete_ms"], ms))
    add(stat_row("Text of the file (File side request to the text shown)", t["text_ms"], ms))
    add(stat_row("First blame result (File side request to the first result shown)", t["first_blame_ms"], ms))
    add(stat_row("Complete blame (File side request to every line blamed and shown)", t["blame_complete_ms"], ms))
    add("")
    add("The first blame result includes the product's own wait of %s ms after a file is shown before it starts the blame"
        " (a selection settles first)." % ("?" if h["blame_settle_ms"] is None else h["blame_settle_ms"]))
    add("")
    lane = h.get("lane_lookup")
    if lane:
        add("### Lane-colour lookup of the blamed commits (RECORDED, NOT GATED)")
        add("")
        add("The File view colours the bands of its blame gutter with the lane the graph draws each blamed commit in. After the blame is")
        add("complete (and after the idle stretch, so that the figures above and the memory are what they were) the run times one full")
        add("lane-colour lookup: the call the view makes through its lane lookup (`GraphView::lane_colours_of`), asked once for the")
        add("%s distinct commits of the blame, over a graph of %s rows; the graph had a lane for %s of them. The view asks only when blame" % (
            thousands(lane["commits"]), thousands(lane["rows"]), thousands(lane["found"])))
        add("results arrive or the graph's rows change, never per frame. The blamed commits of the dataset's long file are all on the trunk, in a")
        add("graph that is branchy around them (topic branches open and merging all along it). Milliseconds, one call in each launch.")
        add("")
        add("| Figure | Median | Min | Max | Runs |")
        add("|---|---|---|---|---|")
        add(stat_row("Lane-colour lookup of the blamed commits (one full call)", lane["ms"], ms))
        add("")
    add("### Idle memory with the history open (RECORDED, NOT GATED)")
    add("")
    m = h["memory"]
    if m is None:
        add("**NOT MEASURED**: %s" % (h["memory_reason"] or "no memory sample"))
    else:
        add("The History screen open on the File side, the blame complete, nothing happening for %.0f s; the physical footprint"
            " read with `/usr/bin/footprint` %s s after launch, inside that stretch. Megabytes (1 MB = 1,000,000 bytes). The window-buffer"
            " (IOSurface) memory of the same run is in the table of window buffers." % (m["idle_seconds"] or 0, m["sample_t_s"]))
        add("")
        add("| Figure | Median | Min | Max | Runs |")
        add("|---|---|---|---|---|")
        add(stat_row("Footprint, History open (File side shown, blame complete)", m["footprint_bytes"], mb))
        add(stat_row("Resident size", m["rss_bytes"], mb))
    for w in h["warnings"]:
        add("- WARNING: %s" % w)
    for why in h["skipped"]:
        add("- Not counted: %s" % why)
    add("")
    return lines


def render_iteration6_figures(h):
    """The hide, solo and show all figures of iteration 6: recorded, not gated."""
    lines = []
    add = lines.append
    add("## %s (RECORDED, NOT GATED)" % h["title"])
    add("")
    add("Figures the maintainer decided to record from iteration 6 without a gate: the time of a hide, of a solo and of \"Show all\" of")
    add("one branch, and the idle memory while branches are hidden. Nothing here changes a gate, the verdict, the exit code or whether the")
    add("run is official. A figure that could not be taken says NOT MEASURED with the reason, loudly, and is never a pass or a failure.")
    add("")
    if h["status"] != RECORDED:
        add("**%s**: %s" % (h["status"], h["reason"]))
        for why in h["skipped"]:
            add("- Not counted: %s" % why)
        add("")
        return lines
    add("The branch is `%s`: of the %s local branches that are not checked out it is the one whose hide removes the most rows, found by" % (
        h["branch"], thousands(h["candidates"]) if type(h["candidates"]) is int else "?"))
    add("hiding each in turn (the first in name order when several remove as many). The steps, in the real window with the installed `git`:")
    add("hide it, show all, solo it, show all, %s timed repetition(s) after %s discarded in each of %d launch(es). Milliseconds, from just" % (
        h["reps"] if h["reps"] is not None else "?", h["warmups"] if h["warmups"] is not None else "?", h["runs"]))
    add("before the call to the end of the next frame presented with the new rows (the frame counts: at 120 Hz it is up to 8.3 ms), and,")
    add("below it, the call alone.")
    add("")
    add("| Figure | Median | Min | Max | Runs |")
    add("|---|---|---|---|---|")
    titles = (("hide", "Hide a branch"), ("solo", "Solo a branch"), ("show_all_after_hide", "Show all, after a hide"),
              ("show_all_after_solo", "Show all, after a solo"))
    for key, title in titles:
        add(stat_row("%s (call to the frame that shows the new rows)" % title, h["steps"][key]["frame_ms"], ms))
    for key, title in titles:
        add(stat_row("%s (the call alone)" % title, h["steps"][key]["call_ms"], ms))
    add("")
    total = h["rows_total"]
    add("Rows shown: %s with every branch shown; %s after the hide (%s rows removed, %.3f %%); %s after the solo (%s rows removed, %.3f %%). In this" % (
        thousands(total), thousands(h["rows_after_hide"]), thousands(h["rows_removed"]), 100.0 * h["rows_removed"] / total,
        thousands(h["rows_after_solo"]), thousands(total - h["rows_after_solo"]), 100.0 * (total - h["rows_after_solo"]) / total))
    add("history most commits are reached by `HEAD` or by a tag, which stay shown, so a hide or a solo removes few rows: the figures are the cost")
    add("of working out the rows shown again, not of drawing many fewer rows.")
    add("")
    add("### Idle memory while branches are hidden (RECORDED, NOT GATED)")
    add("")
    m = h["memory"]
    if m is None:
        add("**NOT MEASURED**: %s" % (h["memory_reason"] or "no memory sample"))
    else:
        add("The branch soloed (%s branches hidden, %s of %s rows shown), nothing happening for %.0f s; the physical footprint read with" % (
            thousands(m["hidden_branches"]) if m["hidden_branches"] is not None else "?",
            thousands(m["rows_shown"]) if m["rows_shown"] is not None else "?", thousands(total), m["idle_seconds"] or 0))
        add("`/usr/bin/footprint` %s s after launch, inside that stretch. Megabytes (1 MB = 1,000,000 bytes). The window-buffer (IOSurface)" % m["sample_t_s"])
        add("memory of the same run is in the table of window buffers. Compare with the idle gate's figure of the same run.")
        add("")
        add("| Figure | Median | Min | Max | Runs |")
        add("|---|---|---|---|---|")
        add(stat_row("Footprint, a branch soloed", m["footprint_bytes"], mb))
        add(stat_row("Resident size", m["rss_bytes"], mb))
    for w in h["warnings"]:
        add("- WARNING: %s" % w)
    for why in h["skipped"]:
        add("- Not counted: %s" % why)
    add("")
    return lines


def render_recorded_only(s):
    """The summary of a --recorded-only run: the speed measurements and the conditions, nothing of a gate."""
    c = s["conditions"]
    lines = ["# Recorded measurements only: %s" % s["label"], ""]
    lines.append("**This result holds recorded measurements only and no gate figures.** It is not a gate attempt and")
    lines.append("has no gate verdict: the gate launches were not run. The gates of this iteration are in its own result.")
    lines.append("")
    for problem in s["problems"]:
        lines.append("- Problem: %s" % problem)
    if s["problems"]:
        lines.append("")
    lines.append("Started %s (UTC), commit `%s`, working tree %s." % (
        s["start_utc"], (c.get("git_commit") or "?")[:10], "clean" if c.get("tree_clean") else "NOT clean"))
    lines.append("")
    lines.extend(render_speed_section(s))
    buffers = s.get("window_buffers") or {}
    if buffers.get("status") == RECORDED:
        lines.extend(render_window_buffers(buffers))
    d = s.get("dataset")
    lines.append("## Run conditions")
    lines.append("")
    if d:
        lines.append("- Dataset prepared: %s, %s commits, head `%s`." % (d.get("name"), d.get("commits"), (d.get("head") or "?")[:10]))
        if long_file_line(d):
            lines.append(long_file_line(d))
    lines.append("- Power: %s." % c.get("power"))
    lines.append("- Load average at start %s, at end %s." % (c.get("load_average_start"), c.get("load_average_end")))
    lines.append("- Toolchain: %s." % c.get("rustc"))
    if s["discarded"]:
        lines.append("")
        lines.append("## Discarded launches")
        lines.append("")
        for x in s["discarded"]:
            lines.append("- %s: %s" % (x["file"], x["reason"]))
    lines.append("")
    return "\n".join(lines)


def long_file_line(dataset):
    """The line that names the long file of the dataset (the blame benchmark's), or None when the
    dataset has none."""
    long_file = dataset.get("long_file") if isinstance(dataset, dict) else None
    if not (isinstance(long_file, dict) and long_file.get("path")):
        return None
    return "- Long file for blame: `%s` (moved from `%s`), %s lines, %s commits." % (
        long_file.get("path"), long_file.get("old_path"),
        thousands(long_file["lines"]) if type(long_file.get("lines")) is int else "?",
        thousands(long_file["commits"]) if type(long_file.get("commits")) is int else "?")


def render_window_buffers(section):
    """The window-buffer figure: one row per idle run, with the level it was on."""
    lines = ["### %s, recorded, not gated" % section["title"], ""]
    add = lines.append
    add("The part of the memory that is window drawables, read with `/usr/bin/footprint` (category `IOSurface`,")
    add("dirty bytes) just after the idle footprint of the same run. A window holds two drawables (the low level) or")
    add("three (the high level); one is the window's pixels times 4 bytes plus 262,144 bytes")
    add("(`docs/research/gpui-third-drawable.md`). So two runs can differ by one drawable")
    add("with no change in the program. The memory gate reads the footprint at either level. Megabytes (1 MB = 1,000,000 bytes).")
    add("")
    add("| Run | Footprint (MB) | IOSurface (MB) | Regions | Drawables | Level |")
    add("|---|---|---|---|---|---|")
    for run in section["runs"]:
        add("| %s | %s | %s | %s | %s | %s |" % (
            run["name"], mb(run["footprint_bytes"]), mb(run["iosurface_bytes"]),
            "-" if run["iosurface_regions"] is None else run["iosurface_regions"],
            "-" if run["drawables"] is None else run["drawables"], run["level"]))
    add("")
    borrowed = [r["name"] for r in section["runs"] if r.get("drawable_bytes_from") == "other runs"]
    if borrowed:
        add("%s reports no window size, so it takes the size the other runs report." % ", ".join(borrowed)
            if len(borrowed) == 1 else
            "%s report no window size, so they take the size the other runs report." % ", ".join(borrowed))
        add("")
    return lines


SCROLL_FRAMES_ROWS = (
    ("median", "Frame interval, median (ms)", ms),
    ("p95", "Frame interval, p95 (ms)", ms),
    ("p99", "Frame interval, p99 (ms)", ms),
    ("max", "Frame interval, longest (ms)", ms),
    ("over_8_33_pct", "Frames over 8.33 ms (%)", ms),
    ("over_16_67_pct", "Frames over 16.67 ms (%)", ms),
)


def render_scroll_frames(section, dataset, quick=False):
    """The lines of the frame timing of the 90-second scroll launches, under the frame timing of the 300-second one. A
    quick run makes shorter and fewer launches (its length is in the section): the text then names that length, does not
    name the official lengths, and says that the figures are not a result."""
    lines = []
    add = lines.append
    key = figure_key("scroll", (dataset or {}).get("name"))
    seconds = section["seconds"] if section["seconds"] is not None else 90
    long_launch = "the one scroll launch" if quick else "the one 300-second scroll launch"
    add("")
    add("### Frame timing of the %d-second scroll launches (%s)" % (seconds, section["label"]))
    add("")
    if quick:
        add("**Quick run: it tests the script, these figures are not a result.**")
        add("")
    add("Recorded, never gated (fix round 0.6.1, ADR-0131). The table above is %s (row `%s`):" % (long_launch, key))
    add("every frame of that launch pooled, the same figures as in the results of earlier runs, so older and newer runs can still")
    add("be compared like for like. This section is the %s scroll launches of %d seconds each that the run makes beside it. Each" % (
        "planned" if section["planned"] is None else str(section["planned"]), seconds))
    add("figure is taken per launch, and the table gives the **median of the launches**, with the lowest and the highest")
    add("beside it so that the spread is visible.")
    add("None of it changes a gate, the verdict or whether the run is official.")
    add("")
    if section["status"] == NOT_YET:
        add("%s: %s." % (NOT_YET, section["reason"]))
    else:
        if section["complete"] is False:
            add("**Incomplete: %s.** Launches that did not run or do not count are left out, so this median is of fewer launches" % section["label"])
            add("than were planned.")
            add("")
        add("| Figure | Median of launches | Lowest | Highest | Launches |")
        add("|---|---|---|---|---|")
        for field, label, fmt in SCROLL_FRAMES_ROWS:
            add(stat_row(label, section["figures"][field], fmt))
        add(stat_row("First rows since launch (ms)", section["first_rows_since_launch_ms"], ms))
    if section["skipped"]:
        add("")
        for text in section["skipped"]:
            add("- Left out: %s" % text)
    return lines


def render_markdown(s):
    lines = []
    add = lines.append
    if s.get("recorded_only"):
        return render_recorded_only(s)
    add("# Benchmark %s, attempt %s" % (s["label"], s["attempt"]))
    add("")
    add("**Result: %s.** %s" % (s["verdict"], "Official run." if s["official"] else "NOT an official run."))
    add("")
    for problem in s["problems"]:
        add("- Problem: %s" % problem)
    if s["problems"]:
        add("")
    m, c = s["machine"], s["conditions"]
    add("Started %s (UTC), commit `%s`, working tree %s." % (
        s["start_utc"], (c.get("git_commit") or "?")[:10], "clean" if c.get("tree_clean") else "NOT clean"))
    add("")
    add("## Gates")
    add("")
    add("| Gate | Limit | Status | Value | Why |")
    add("|---|---|---|---|---|")
    for g in s["gates"]:
        add("| %s | %s | %s | %s | %s |" % (g["title"], g["limit"], g["status"], g["value"] or "-", g["reason"]))
    add("")
    add("## Recorded figures (not gates)")
    add("")
    start = s["figures"].get("startup")
    add("### Start-up, empty window to first frame")
    add("")
    add("This is an empty window to first frame, warm: **not the gate's \"first rows\"**, which needs the")
    add("100,000-commit repository (see the gates above). Milliseconds; the first frame is the end of the")
    add("first frame GPUI presented.")
    add("")
    if start:
        add("| Figure | Median | Min | Max | Runs |")
        add("|---|---|---|---|---|")
        add(stat_row("From the first statement of `main`", start["first_frame_ms"], ms))
        add(stat_row("From the launcher's clock", start["since_launch_ms"], ms))
        add(stat_row("Launch to `main` (process start-up)", start["main_start_after_launch_ms"], ms))
        add("")
        add("Display refresh rate: %s Hz." % ("unknown" if start["refresh_hz"] is None else "%.0f" % start["refresh_hz"]))
    else:
        add("No valid start-up run.")
    add("")
    idle = s["figures"].get("idle")
    add("### Idle memory, empty window")
    add("")
    add("Empty window, no repository: recorded only; the memory gate reads the idle run on the dataset. Megabytes (1 MB = 1,000,000 bytes).")
    add("The gate figure is the physical footprint from `/usr/bin/footprint`; resident size from `ps` is recorded, not gated.")
    add("")
    if idle:
        add("| Figure | Median | Min | Max | Runs |")
        add("|---|---|---|---|---|")
        add(stat_row("Physical footprint (`footprint`)", idle["footprint_bytes"], mb))
        add(stat_row("Resident size (`ps`)", idle["rss_bytes"], mb))
        add("")
        add("Sampled %s s after launch, in a run idle for %s s." % (idle["sample_t_s"], "?" if idle["idle_seconds"] is None else "%.0f" % idle["idle_seconds"]))
    else:
        add("No valid idle run.")
    add("")
    extra = [(k, f) for k, f in sorted(s["figures"].items()) if k not in ("startup", "idle") and f]
    if extra:
        add("### Runs on a repository")
        add("")
        add("Milliseconds. Each group is a scenario on a dataset; it is compared only with the same group.")
        add("")
        add("| Group | Runs | First rows since launch, median | First frame, median | Idle footprint (MB), median |")
        add("|---|---|---|---|---|")
        for key, fig in extra:
            add("| %s | %d | %s | %s | %s |" % (
                key, fig["n"],
                ms((fig.get(FIRST_ROWS_FIELD) or {}).get("median")),
                ms((fig.get("first_frame_ms") or {}).get("median")),
                mb((fig.get("footprint_bytes") or {}).get("median"))))
        add("")
    buffers = s.get("window_buffers") or {}
    if buffers.get("status") == RECORDED:
        lines.extend(render_window_buffers(buffers))
    add("## Frame timing")
    add("")
    if s["frame_timing"]["status"] == NOT_YET:
        add("Not measured: %s" % s["frame_timing"]["reason"])
    else:
        add("Recorded, never gated. %s" % s["frame_timing"]["reason"])
        add("")
        add("Milliseconds per frame; p95 and p99 are nearest-rank (a real frame). The Mac display is 120 Hz,")
        add("so one frame is 8.33 ms; 'over' means strictly longer than the mark.")
        add("")
        add("| Group | Frames | Median | p95 | p99 | Max | Over 8.33 ms | Over 16.67 ms |")
        add("|---|---|---|---|---|---|---|---|")
        for key, fr in sorted(s["frame_timing"]["figures"].items()):
            add("| %s | %d | %s | %s | %s | %s | %d (%.1f %%) | %d (%.1f %%) |" % (
                key, fr["n"], ms(fr["median"]), ms(fr["p95"]), ms(fr["p99"]), ms(fr["max"]),
                fr["over_8_33"], fr["over_8_33_pct"], fr["over_16_67"], fr["over_16_67_pct"]))
    if s.get("scroll_frames"):
        lines.extend(render_scroll_frames(s["scroll_frames"], s["dataset"], quick=bool(s.get("quick"))))
    add("")
    add("## Diff measurements (recorded, not gated)")
    add("")
    d = s["diff"]
    if d["status"] == NOT_YET:
        add("Not measured: %s" % d["reason"])
    else:
        add("Recorded beside the gates, **never gated**: nothing here changes a gate, the verdict or whether the run is")
        add("official. The data is the diff dataset (`%s`: the 100,000-commit history with two commits of large files" % DIFF_DATASET)
        add("on top). %s timed repetitions after one discarded, %s open and close cycles; milliseconds. Times are taken by" % (d["reps"], d["cycles"]))
        add("polling every millisecond on a window that is drawn, so each is the end of its work plus about a millisecond;")
        add("the painted-rows figures also include up to one frame.")
        add("")
        add("| Figure | Median | Min | Max | Runs |")
        add("|---|---|---|---|---|")
        for key, label in DIFF_TIME_KEYS:
            add(stat_row(label, d["times"][key], ms))
        add("")
        rows = d["rows"]
        add("Rows of the layout painted: typical %s, at the limit %s, forced %s." % (rows["typical"], rows["near_limit"], rows["forced"]))
        add("")
        add("Process memory, megabytes (1 MB = 1,000,000 bytes), read after %s ms of rest in each state. The first cycle is the first diff the process opens." % (
            "?" if d["settle_ms"] is None else d["settle_ms"]))
        add("On this macOS the allocator does not give freed, grown buffers back to the system, so the footprint after closing can stay near the one with the diff open although the heap is freed.")
        add("")
        add("| Reading | Before any diff | Open (each cycle) | Closed (each cycle) | Open, last vs first | Closed, last vs first | Closed vs before |")
        add("|---|---|---|---|---|---|---|")
        for label, key in (("Footprint (`footprint`)", "footprint"), ("Resident size (`ps`)", "rss")):
            mem = d["memory"][key]
            pct = lambda v: "-" if v is None else "%+.1f %%" % v
            add("| %s | %s | %s | %s | %s | %s | %s |" % (
                label, mb(mem["before"]), ", ".join(mb(v) for v in mem["open"]) or "-", ", ".join(mb(v) for v in mem["closed"]) or "-",
                pct(mem["open_growth_pct"]), pct(mem["closed_growth_pct"]), pct(mem["closed_vs_before_pct"])))
        add("")
        g = d["git"]
        add("`git` child processes of the product: %s before any diff; with the diff open %s; after closing %s." % (
            "-" if g["before"] is None else g["before"],
            ", ".join("-" if v is None else str(v) for v in g["open"]) or "-",
            ", ".join("-" if v is None else str(v) for v in g["closed"]) or "-"))
        add("The file reader adds two while a diff is open. Live heap is not recorded: the product has no counting allocator.")
        add("A figure shown as - was not readable on the machine.")
    add("")
    lines.extend(render_speed_section(s))
    add("## Compared with the previous result")
    add("")
    warning = missing_baseline(s)
    if warning:
        add("**%s**" % warning)
        add("")
    comparison = s["comparison"]
    if comparison is None:
        add("There is no earlier official result for this machine, so there is nothing to compare with.")
    else:
        p = comparison["previous"]
        what = "the latest earlier official result of this machine"
        if BASELINES.get(p["label"]) == s["label"]:
            what = "the baseline of this run, a run of the previous version made for it"
        add("Previous: `%s` (%s, attempt %s, started %s UTC): %s." % (
            p["id"], p["label"], p["attempt"], p["start_utc"], what))
        add("")
        if not comparison["figures"]:
            add("The two results have no figure in common (figures are compared only for the same scenario")
            add("and the same dataset).")
        else:
            add("| Figure | Previous | Now | Change | Change % |")
            add("|---|---|---|---|---|")
        for r in comparison["figures"]:
            fmt = mb if r["unit"] == "bytes" else ms
            add("| %s (%s) | %s | %s | %s | %+.1f %% |" % (
                r["name"], "MB" if r["unit"] == "bytes" else "ms", fmt(r["previous"]), fmt(r["current"]),
                ("%+.1f" % (r["delta"] / 1e6 if r["unit"] == "bytes" else r["delta"])), r["delta_pct"]))
    add("")
    add("## Run conditions")
    add("")
    add("- Machine: %s (%s), %s, %.0f GB, macOS %s, display %s." % (
        m.get("model"), m.get("model_identifier"), m.get("chip"), (m.get("memory_bytes") or 0) / 2 ** 30,
        m.get("macos_version"), m.get("display_mode")))
    d = s.get("dataset")
    if d:
        add("- Dataset prepared: %s, %s commits, head `%s`, commit-graph %s." % (
            d.get("name"), d.get("commits"), (d.get("head") or "?")[:10], "present" if d.get("commit_graph") else "MISSING"))
        line = long_file_line(d)
        if line:
            add(line)
    else:
        add("- Dataset prepared: none (empty-window runs only).")
    add("- Power: %s." % c.get("power"))
    add("- Load average at start %s, at end %s." % (c.get("load_average_start"), c.get("load_average_end")))
    add("- Waited for the conditions: %s s." % (c.get("waited_s") if c.get("waited_s") is not None else "0"))
    add("- Toolchain: %s. Memory tool: %s." % (c.get("rustc"), c.get("memory_tool")))
    if s["discarded"]:
        add("")
        add("## Discarded launches")
        add("")
        for d in s["discarded"]:
            add("- %s: %s" % (d["file"], d["reason"]))
    add("")
    return "\n".join(lines)


# ---------------------------------------------------------------------------------------------
# Entry points.
# ---------------------------------------------------------------------------------------------
def analyze_folder(folder, results_root=None, write=True):
    """Summarises a results folder and compares it with the previous result. Returns the summary."""
    if results_root is None:
        results_root = os.path.dirname(os.path.dirname(os.path.abspath(folder)))
    summary = summarise(folder)
    previous = find_previous(summary, results_root)
    if previous is not None and not summary.get("recorded_only"):
        summary["comparison"] = compare(summary, previous)
    if write:
        with open(os.path.join(folder, "summary.json"), "w", encoding="utf-8") as f:
            json.dump(summary, f, indent=2)
            f.write("\n")
        with open(os.path.join(folder, "summary.md"), "w", encoding="utf-8") as f:
            f.write(render_markdown(summary))
    return summary


def index_table(results_root):
    rows = []
    for path in glob.glob(os.path.join(results_root, "*", "attempt-*", "summary.json")):
        try:
            rows.append(read_json(path))
        except (OSError, ValueError):
            continue
    rows.sort(key=lambda s: (s.get("start_utc") or "", s.get("id") or ""))
    lines = [
        "| Result | Label | Attempt | Started (UTC) | Kind | Verdict | Empty window to first frame, median (ms) | Idle footprint, median (MB) |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for s in rows:
        kind = "quick" if s.get("quick") else "forced" if s.get("forced") else "recorded only" if s.get("recorded_only") else "official" if s.get("official") else "incomplete"
        start = (s.get("figures") or {}).get("startup")
        idle = (s.get("figures") or {}).get("idle")
        lines.append("| [%s](%s%s/summary.md) | %s | %s | %s | %s | %s | %s | %s |" % (
            s["id"], INDEX_LINK, s["id"], s.get("label"), s.get("attempt"), s.get("start_utc"), kind, s.get("verdict"),
            ms(start["first_frame_ms"]["median"]) if start and start.get("first_frame_ms") else "-",
            mb(idle["footprint_bytes"]["median"]) if idle and idle.get("footprint_bytes") else "-"))
    if not rows:
        lines.append("| (no results yet) | | | | | | | |")
    return "\n".join(lines)


def update_index(results_root):
    """Rewrites the results index between the markers of README.md. False if there is no README."""
    path = os.path.join(results_root, "README.md")
    if not os.path.exists(path):
        return False
    with open(path, "r", encoding="utf-8") as f:
        text = f.read()
    start, end = text.find(INDEX_START), text.find(INDEX_END)
    if start < 0 or end < start:
        return False
    new = text[: start + len(INDEX_START)] + "\n" + index_table(results_root) + "\n" + text[end:]
    if new != text:
        with open(path, "w", encoding="utf-8") as f:
            f.write(new)
    return True


def main(argv):
    folder, root, index = None, None, True
    args = list(argv)
    while args:
        arg = args.pop(0)
        if arg == "--results-root" and args:
            root = args.pop(0)
        elif arg == "--no-index":
            index = False
        elif folder is None and not arg.startswith("--"):
            folder = arg
        else:
            sys.stderr.write("usage: analyze.py <results-folder> [--results-root DIR] [--no-index]\n")
            return 2
    if folder is None:
        sys.stderr.write("usage: analyze.py <results-folder> [--results-root DIR] [--no-index]\n")
        return 2
    if not (os.path.exists(os.path.join(folder, "machine.json")) and os.path.exists(os.path.join(folder, "launches.jsonl"))):
        sys.stderr.write("analyze.py: %s has no machine.json and launches.jsonl\n" % os.path.basename(os.path.abspath(folder)))
        return 2
    summary = analyze_folder(folder, root, write=True)
    if index:
        update_index(root or os.path.dirname(os.path.dirname(os.path.abspath(folder))))
    sys.stdout.write(render_markdown(summary))
    warning = missing_baseline(summary)
    if warning:
        sys.stderr.write("analyze.py: %s\n" % warning)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
