#!/usr/bin/env python3
"""Makes the documentation's pictures: stills and short animations of the gitMedussa window.

    capture.py plan                      what would be done, nothing launched, nothing captured
    capture.py dry-run [--out DIR]       plan, plus the post-processing on synthetic images
    capture.py run --binary PATH --repo DIR [--only NAME ...] [--out DIR]   the real run (phase 2)
    capture.py check-permission          says whether window pictures may be read; captures nothing

The real run launches the screenshot example (`crates/gitmedussa/examples/screenshot-scenes`,
built with `cargo build --release -p gitmedussa --example screenshot-scenes`) on the invented
demo repository (`tools/demo-repo/make-demo-repo.py`), once per picture, with a settings folder
of its own for that launch (`GITMEDUSSA_SETTINGS_DIR`: the maintainer's real settings are never
read or written). It finds the window of THAT process by its process id and captures that one
window with `screencapture -l <id> -o -x`; it never captures the screen. It then covers the
start of the status-bar path (CLAUDE.md: published screenshots hide the start of the path), and
writes PNG, WebP or GIF files. Only processes this script started are ever stopped.

Needs Pillow, and pyobjc-framework-Quartz for the real run. See tools/screenshots/shots.md.
Python 3.9 or later.
"""
import argparse
import json
import os
import re
import selectors
import shutil
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import shotlib  # noqa: E402

DEMO_SCRIPT = os.path.join(os.path.dirname(HERE), "demo-repo", "make-demo-repo.py")
LONG_FILE = "firmware/src/sampling.c"
# Where the right-click goes, in points: from the left edge of the right panel and from the top of
# the window content. A guess to be corrected by looking at the first picture (`--menu-at X,Y`
# gives the point in window points instead).
RIGHT_CLICK_OFFSET = (60.0, 577.0)
MENU_ITEM_OFFSET = (0.0, -300.0)  # from the click point to a quiet spot (the commit message) where the pointer waits, off every file row
# 1300 x 880 and not 1440 x 900: on the maintainer's Mac (1512 x 982 points) a centred 1440 wide window
# covers the pointer's resting place, and the rig never moves the pointer. 1300 keeps the left edge clear.
HERO_SIZE = (1300, 880)
STANDARD_SIZE = (1280, 800)
ANIMATION_SIZE = (1280, 800)
PLAYBACK_FPS = 15
MAX_ANIMATION_BYTES = 1_500_000
CAPTURE_WIDTH_FOR_ANIMATION = 1280  # frames are shrunk to this at once, so memory stays small

# --------------------------------------------------------------------------------------------
# Picks from the demo repository, by property, so the shots do not depend on a commit id.
# --------------------------------------------------------------------------------------------


def git(repo, *args):
    env = dict(os.environ, GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1")
    out = subprocess.run(["git", "-C", repo] + list(args), env=env, stdout=subprocess.PIPE,
                         stderr=subprocess.PIPE, universal_newlines=True, check=True)
    return out.stdout


HUNK_LINES = (10, 30)  # the changed lines (added plus removed) of the diff that is shown
HUNK_MIN_ADDED, HUNK_MIN_REMOVED = 3, 2
CONSTANT_LINE = re.compile(r"\s*(#define\b|const\s+\w+\s*=|\w+\s*=\s*-?\d+\b)")


def reindented_share(signed_lines):
    """The share of removed lines that come back as an added line with only the indentation changed.
    A hunk of mostly re-indented code shows blocks of empty "changes" in the word marks."""
    added = {l[1:].strip() for l in signed_lines if l[0] == "+"}
    removed = [l[1:].strip() for l in signed_lines if l[0] == "-" and l[1:].strip()]
    if not removed:
        return 0.0
    return sum(1 for r in removed if r in added) / float(len(removed))


def find_hunk_commit(repo, limit=400):
    """A commit whose diff is worth showing in the split view: one code file (C, Python or
    JavaScript) changed by 10 to 30 lines, with at least 3 added and 2 removed, and at least six
    of those lines real code (not constants), so that the old and new sides and the word marks
    show something. Of the candidates the most balanced (most lines on the thinner side) wins, the
    newest first among equals. None when there is none."""
    current, files, candidates = None, [], []

    def close():
        if current and len(files) == 1:
            added, removed, path = files[0]
            if path.endswith((".c", ".py", ".js")) and added >= HUNK_MIN_ADDED and removed >= HUNK_MIN_REMOVED \
                    and HUNK_LINES[0] <= added + removed <= HUNK_LINES[1]:
                candidates.append((current, added, removed))

    for line in git(repo, "log", "--branches", "--no-merges", "-n", str(limit), "--numstat", "--format=@%H").split("\n"):
        if line.startswith("@"):
            close()
            current, files = line[1:], []
        elif line.strip():
            added, deleted, path = (line.split("\t") + ["", "", ""])[:3]
            files.append((int(added) if added.isdigit() else 0, int(deleted) if deleted.isdigit() else 0, path))
    close()
    best, best_score = None, -1
    for sha, added, removed in candidates:
        signed = [l for l in git(repo, "show", "--format=", "-U0", sha).split("\n")
                  if l and l[0] in "+-" and l[:3] not in ("+++", "---")]
        code = [l[1:] for l in signed if l[1:].strip() and not CONSTANT_LINE.match(l[1:])]
        if len(code) >= 6 and reindented_share(signed) <= 0.5 and min(added, removed) > best_score:
            best, best_score = sha, min(added, removed)
    return best


def find_labelled_commit(repo, limit=150):
    """A commit near the top of the history that carries branch labels and changes at least three
    files (compared with its first parent), so that the details panel shows its row of label chips
    and a file list. Of the candidates the one with the most labels (up to three) wins, then the one
    with the most files, the newest first among equals. None when there is none (or no repository)."""
    try:
        recent = git(repo, "rev-list", "--all", "--date-order", "-n", str(limit)).split()
        refs = git(repo, "for-each-ref", "--format=%(objectname)", "refs/heads", "refs/remotes").split()
    except (subprocess.CalledProcessError, OSError):
        return None
    labels = {}
    for sha in refs:
        labels[sha] = labels.get(sha, 0) + 1
    best, best_key = None, None
    for rank, sha in enumerate(recent):
        if sha not in labels:
            continue
        files = [f for f in git(repo, "show", "--first-parent", "-m", "--name-only", "--format=", sha).split("\n") if f.strip()]
        if len(files) < 3:
            continue
        key = (min(labels[sha], 3), len(files), -rank)
        if best_key is None or key > best_key:
            best, best_key = sha, key
    return best


ROW_MENU_WINDOW = 40  # the commits looked at from the top of the history (the demo repository has its two-branch commit at 20)
BRANCH_REFS = ("refs/heads", "refs/remotes")


def branches_at(repo, sha):
    """The local and remote-tracking branches that point at `sha` (what the row menu offers), as ref names."""
    out = git(repo, "for-each-ref", "--points-at", sha, "--format=%(refname)", *BRANCH_REFS).split()
    return [r for r in out if not r.endswith("/HEAD")]


def find_branch_count_commit(repo, count, limit=ROW_MENU_WINDOW):
    """The newest commit among the top `limit` of the history that carries exactly `count` branches
    (local or remote-tracking, `HEAD` of a remote left out), or None."""
    try:
        recent = git(repo, "rev-list", "--branches", "--tags", "--remotes", "--date-order", "-n", str(limit)).split()
        for sha in recent:
            if len(branches_at(repo, sha)) == count:
                return sha
    except (subprocess.CalledProcessError, OSError):
        pass
    return None


def find_unlabelled_commit(repo, limit=ROW_MENU_WINDOW):
    """The newest ordinary commit (one parent) among the top `limit` of the history that no branch, tag,
    `HEAD` or stash points at: the row menu there says "This commit has no branch"."""
    try:
        recent = git(repo, "rev-list", "--branches", "--tags", "--remotes", "--date-order", "--parents", "-n", str(limit)).split("\n")
        head = git(repo, "rev-parse", "HEAD").strip()
        for line in recent:
            parts = line.split()
            if len(parts) != 2 or parts[0] == head:
                continue
            if not git(repo, "for-each-ref", "--points-at", parts[0], "--format=%(refname)").strip():
                return parts[0]
    except (subprocess.CalledProcessError, OSError):
        pass
    return None


# What the copy of the demo repository for the submenu picture gets: refs on one commit near the top, in
# this order, until it carries five branches (local and remote-tracking: the submenu form of the row
# menu starts at five). The second name is long on purpose: the menu cuts it in the middle (past 40 characters).
EXTRA_BRANCHES = (
    "refs/heads/release/2.5",
    "refs/remotes/origin/feature/battery-calibration-offsets-per-station",
    "refs/remotes/origin/release/2.5",
    "refs/heads/hotfix/gateway-timeout",
    "refs/remotes/origin/hotfix/gateway-timeout",
)
FIVE_BRANCHES = 5


def add_extra_branches(repo, sha, wanted=FIVE_BRANCHES, names=EXTRA_BRANCHES):
    """Makes `sha` carry `wanted` branches by adding refs from `names` (skipping any that exist). Returns
    the branches it carries, or raises ValueError when the names are not enough."""
    have = branches_at(repo, sha)
    for ref in names:
        if len(have) >= wanted:
            break
        if ref in have or git(repo, "for-each-ref", ref).strip():
            continue
        git(repo, "update-ref", ref, sha)
        have.append(ref)
    if len(have) != wanted:
        raise ValueError("%s carries %d branches, not %d" % (sha, len(have), wanted))
    return have


def find_few_branches_commit(repo, limit=12):
    """The newest ordinary commit among the top `limit` with at most two branches and not `HEAD`'s: the
    commit that gets the extra refs of the submenu picture."""
    recent = git(repo, "rev-list", "--branches", "--tags", "--remotes", "--date-order", "--parents", "-n", str(limit)).split("\n")
    head = git(repo, "rev-parse", "HEAD").strip()
    for line in recent:
        parts = line.split()
        if len(parts) == 2 and parts[0] != head and 1 <= len(branches_at(repo, parts[0])) <= 2:
            return parts[0]
    return None


VARIANTS = {"five-branches": "a copy of the demo repository where one commit near the top carries five branches"}


def make_variant(repo, name, work):
    """Copies the demo repository (same folder name, so the status bar reads the same) to a new folder
    under `work` and changes the copy as `name` says. Returns (the copy's folder, the extra picks). The
    demo repository itself and every other picture stay as they were."""
    if name not in VARIANTS:
        raise ValueError("unknown variant %r" % name)
    parent = os.path.join(work, "variant-" + name)
    folder = os.path.join(parent, os.path.basename(repo.rstrip("/")))
    shutil.copytree(repo, folder, symlinks=True)
    sha = find_few_branches_commit(folder)
    if not sha:
        raise ValueError("no commit near the top to give five branches")
    add_extra_branches(folder, sha)
    return folder, {"five": sha}



def resolve_picks(repo):
    """The commit ids the shots refer to, found in the repository. Missing ones are left out."""
    picks = {}
    picks["head"] = git(repo, "rev-parse", "HEAD").strip()
    # the newest merge that changes at least two files compared with its first parent
    for merge in git(repo, "rev-list", "--merges", "--date-order", "-n", "80", "--branches").split():
        if git(repo, "diff", "--numstat", merge + "^1", merge).count("\n") >= 2:
            picks["merge"] = merge
            break
    picks.setdefault("merge", picks["head"])
    # the commit of the first-parent history of main with the most changed files
    best, best_count, current, count = None, 0, None, 0
    for line in git(repo, "log", "main", "--first-parent", "-m", "-n", "200", "--name-only", "--format=@%H").split("\n"):
        if line.startswith("@"):
            if current and count > best_count:
                best, best_count = current, count
            current, count = line[1:], 0
        elif line:
            count += 1
    if current and count > best_count:
        best = current
    if best:
        picks["multi"] = best
    picks["diffc"] = find_hunk_commit(repo) or picks["head"]
    picks["labelled"] = find_labelled_commit(repo) or picks.get("multi") or picks["head"]
    for name, found in (("two", find_branch_count_commit(repo, 2)), ("nobranch", find_unlabelled_commit(repo))):
        if found:
            picks[name] = found
    stash_parent = git(repo, "rev-parse", "--verify", "-q", "stash@{0}^1").strip() if git(repo, "stash", "list").strip() else ""
    if stash_parent:
        picks["stash_parent"] = stash_parent
    return picks


# --------------------------------------------------------------------------------------------
# What a picture is.
# --------------------------------------------------------------------------------------------


class Shot(object):
    def __init__(self, name, kind, size, uses, setup=(), settings=None, tabs=0, settle=0.8,
                 steps=None, extra_redactions=(), note="", expect=None, post_expect=None,
                 crop=None, guide_only=False, caption="", no_repo=False, callouts=(), gif=True, variant=None):
        self.name = name
        self.kind = kind  # "still" or "animation"
        self.size = size
        self.uses = uses
        self.setup = list(setup)
        self.settings = settings or {}
        self.tabs = tabs  # how many companion repositories are opened as extra tabs
        self.settle = settle
        self.steps = steps  # animations: function(context) -> [(commands, settle seconds, hold ms)]
        self.extra_redactions = list(extra_redactions)  # (left, top, right, bottom) in points
        self.note = note
        self.expect = expect or {}  # what `state` must say before the picture is taken
        # What `state` must say right after the capture: if it does not, the picture is refused and
        # not saved (the finder: no row may show the path of an open tab or a recent repository).
        self.post_expect = post_expect or {}
        self.crop = crop  # (left, top, right, bottom) in points, applied after the redactions
        self.guide_only = guide_only  # never for the README
        self.caption = caption  # required text under a guide-only animation; {count} is the commit count
        self.no_repo = no_repo  # the welcome screen: no repository, no tab, an empty recent list; no path to measure
        self.callouts = list(callouts)  # (number, x, y) in points, drawn after the redactions
        self.gif = gif  # an animation also gets a GIF (the README's fallback) unless this says no
        self.variant = variant  # None, or the name of a copy of the demo repository with extra refs (VARIANTS)


def scroll_steps(context):
    """Fast scroll of the graph: about 75 frames, a push and a glide, 15 frames a second."""
    import math

    frames = 75
    steps = [(["scroll-row 0"], 0.6, 600)]
    for i in range(frames):
        pixels = int(300 * math.sin(math.pi * (i + 0.5) / frames))
        steps.append((["scroll %d" % max(pixels, 1)], 0.05, int(1000 / PLAYBACK_FPS)))
    steps.append((["scroll 0"], 0.2, 900))
    return steps


def open_diff_steps(context):
    """Opens a commit and its diff: select, read, click a file."""
    return [
        (["scroll-row 0"], 0.6, 700),
        (["row 3"], 0.7, 900),
        (["row 6"], 0.7, 900),
        (["commit {diffc}"], 1.0, 1200),
        (["file 0"], 1.2, 2600),
        (["close-diff"], 0.5, 900),
    ]


def panel_steps(context):
    """Drags the left divider in and out, then collapses and opens both panels."""
    # the divider's hit area is 6 points wide and lies inside the left panel (crates/gitmedussa/src/shell/divider),
    # so the drag takes hold 3 points left of the panel's right edge, not on the edge itself
    left = context.get("left_w", 260.0) - 3.0
    y = 420
    steps = [(["layout"], 0.3, 700), (["mouse move %f %d" % (left, y)], 0.1, 100), (["mouse down %f %d" % (left, y)], 0.1, 100)]
    path = [left - 16 * i for i in range(1, 7)] + [left - 96 + 24 * i for i in range(1, 10)] + [left + 120 - 20 * i for i in range(1, 7)]
    for x in path:
        steps.append((["mouse move %f %d held" % (x, y)], 0.06, 100))
    steps.append((["mouse up %f %d" % (path[-1], y)], 0.2, 700))
    steps += [(["left off"], 0.5, 1000), (["left on"], 0.5, 900), (["right off"], 0.5, 1000), (["right on"], 0.5, 900)]
    return steps


# What the numbers mean (shots.md): 1 the tabs, 2 the toolbar and search box, 3 the left panel (refs),
# 4 the graph, 5 the details panel, 6 the status bar. Points in the window image (1300 x 912, title bar
# included), read off the first capture of `overview`; corrected with `--callout N=X,Y` if the window changes.
OVERVIEW_CALLOUTS = [(1, 600.0, 55.0), (2, 905.0, 103.0), (3, 150.0, 250.0), (4, 700.0, 395.0),
                     (5, 1285.0, 340.0), (6, 962.0, 899.0)]
# Where the filter box of the left panel is, in window points: the middle of the box as the window draws
# it at the 0.6.0 defaults (x 10 to 173, y 110 to 140; tests/screenshot_scenes.rs reads these off the
# drawn layout on GPUI's test platform). Corrects with nothing: look at the first picture of `left-panel`.
FILTER_POINT = (90.0, 125.0)
# The two branches hidden for `hide-and-solo`: two local-only branches of the demo repository whose hiding
# removes 9 commits from the graph, 4 of them in the top 40 rows (checked on 2026-12-16 on the real window:
# feature/lora-mesh and feature/ota-updates have remote branches that keep their commits in the graph, so
# hiding them changed no row).
HIDDEN_BRANCHES = ("docs/protocol-v3", "chore/ci-cache")
# How wide the one-column graph is dragged for `one-column-labels`: the strip (44 points) and a labels
# column of 256 points, which holds a branch chip and a tag chip. The rig's one-line `narrow-edge` does
# the drag; it waits for the window to draw before its first pointer event and after each (about 0.75 s).
NARROW_EDGE_WIDTH = 300
SCROLL_CAPTION = ("A scripted scroll through the {count}-commit demo repository, captured one frame at a time and "
                  "played back at 15 frames per second. It shows the layout while scrolling, not the application's speed.")
# A query that no repository name can match: none of "aurora-station", "aurora-dashboard" and
# "aurora-gateway" has an m, so the finder's repository rows cannot match it; it finds the branch
# feature/lora-mesh and the stash "WIP: mesh neighbour table" (the STASHES group). The code does not
# rely on that: it saves the picture only if `state` reports no repository row (finder_repos=0).
FINDER_QUERY = "mesh"
# Where the blame gutter (author, age, commit, colour bar, line numbers) is in the file-history
# window, in points: a measured guess from the earlier screenshots. Check the first picture;
# `--crop blame-gutter=L,T,R,B` corrects it without editing the code.
TAB_BAR_CROP = (0.0, 0.0, 560.0, 76.0)
# Measured on the 0.6.0 window (2026-12-16): the gutter starts at 514 points (its avatars start at 524; the 0.5.1 value 546 cut
# them off) and the bottom edge falls between the third colour band (lines 14 to 21, blue) and the fourth, at 677 points.
BLAME_GUTTER_CROP = (514.0, 250.0, 1000.0, 677.0)


def shots():
    """The twenty-two stills and three animations of the plan (tools/screenshots/shots.md)."""
    return [
        Shot("overview", "still", HERO_SIZE, "README hero; user guide: the main window",
             tabs=2, settle=1.5, note="three tabs, nothing selected, the uncommitted row at the top of the graph"),
        Shot("overview-callouts", "still", HERO_SIZE, "user guide: the main window with numbered callouts 1 to 6",
             tabs=2, settle=1.5, callouts=OVERVIEW_CALLOUTS,
             note="the same window as `overview` with numbered circles; the positions are a guess to be corrected "
                  "after the first capture (--callout N=X,Y); see shots.md for what each number points at"),
        Shot("graph-lanes", "still", STANDARD_SIZE, "README close-up; user guide: lanes and labels in the graph",
             setup=["scroll-row 0", "left off", "right off"], settle=1.5,
             note="both panels collapsed so the graph has the width: lanes, merges, branch and tag labels at the top of the history"),
        Shot("details", "still", STANDARD_SIZE, "README features; user guide: commit details",
             setup=["commit {labelled}"], settings={"details.layout": "tree"}, settle=1.5,
             expect={"details": "true", "files": lambda v: int(v) >= 3},
             note="a commit that carries branch labels: the details show their row of chips with the hide and solo icons under the message"),
        Shot("diff-split", "still", STANDARD_SIZE, "README features; user guide: the diff",
             setup=["left off", "commit {diffc}", "file 0"], settings={"diff.mode": "split", "diff.word": "on"}, settle=1.8,
             expect={"diff": "true"}),
        Shot("diff-unified", "still", STANDARD_SIZE, "user guide: the diff, unified layout",
             setup=["left off", "commit {diffc}", "file 0"], settings={"diff.mode": "unified", "diff.word": "on"}, settle=1.8,
             expect={"diff": "true"}),
        Shot("diff-inline", "still", STANDARD_SIZE, "user guide: the diff, inline layout",
             setup=["left off", "commit {diffc}", "file 0"], settings={"diff.mode": "inline", "diff.word": "on"}, settle=1.8,
             expect={"diff": "true"}),
        Shot("uncommitted", "still", STANDARD_SIZE, "user guide: uncommitted changes",
             setup=["scroll-row 0", "wip"], settle=1.5),
        Shot("stash-row", "still", STANDARD_SIZE, "user guide: stashes in the graph",
             setup=["scroll-row 0", "row 0"], settle=1.5,
             note="the newest stash (On main) selected, with its parent commit on main in view in the lane below"),
        Shot("compare", "still", STANDARD_SIZE, "README: compare two commits; user guide: the graph",
             setup=["scroll-row 0", "pick 3 9"], settle=1.5, expect={"picked": "2"},
             note="two commits picked with a Cmd-click: both rows washed, the details panel reads Comparing 2 commits with the two ends and the files"),
        Shot("hide-and-solo", "still", STANDARD_SIZE, "README: show only the branches you need; user guide: hide and solo",
             setup=["scroll -100000", "hide " + " ".join(HIDDEN_BRANCHES)], settle=1.5, expect={"hidden": "2"},
             note="two branches hidden: dimmed rows with the closed eye in the left panel, the Show all row under the filter box, the note in the status bar"),
        Shot("one-column-labels", "still", STANDARD_SIZE, "user guide: the graph (the one-column graph with its labels column)",
             setup=["left off", "commit {diffc}", "file 0", "scroll -100000", "narrow-edge %d" % NARROW_EDGE_WIDTH],
             settings={"diff.mode": "split", "diff.word": "on"}, settle=1.8, expect={"diff": "true", "narrow": "true"},
             note="a diff open beside the one-column graph, its edge dragged out so that the labels column shows the chips; the history is scrolled to the top where the labels are"),
        Shot("search", "still", STANDARD_SIZE, "user guide: searching the graph",
             setup=["search wind", "wait 1.0", "search-step 2"], settle=2.0,
             note="the search with the second match current: the counter reads 2/N"),
        Shot("finder", "still", STANDARD_SIZE, "user guide: the finder",
             setup=["commit {merge}", "finder", "type " + FINDER_QUERY], settle=1.0,
             expect={"finder": "true", "finder_repos": "0"}, post_expect={"finder": "true", "finder_repos": "0"},
             note="the rule is in code: the picture is saved only if `state` reports finder_repos=0, "
                  "that is no row of the repositories group (the rows that show an open tab's or a recent repository's path)"),
        Shot("history-blame", "still", STANDARD_SIZE, "README features; user guide: file history and blame",
             setup=["history {head} " + LONG_FILE + " blame"], settle=1.0,
             expect={"history": "true", "blame": "Done"}),
        Shot("blame-gutter", "still", STANDARD_SIZE, "README close-up; user guide: the blame gutter",
             setup=["history {head} " + LONG_FILE + " blame"], settle=1.0,
             expect={"history": "true", "blame": "Done"}, crop=BLAME_GUTTER_CROP,
             note="a crop of the history-blame window (redaction first, crop after); the rectangle is a guess: check it"),
        Shot("context-menu", "still", STANDARD_SIZE, "user guide: the right-click menu on a file",
             setup=["commit {multi}", "wait 2", "mouse move {menu_x} {menu_y}", "mouse down {menu_x} {menu_y} right",
                    "mouse up {menu_x} {menu_y} right", "mouse move {item_x} {item_y}"], settle=1.0, expect={"menu": "true"},
             note="the pointer position of the file row is a guess (RIGHT_CLICK_OFFSET): look at the first picture and pass --menu-at X,Y"),
        Shot("row-menu", "still", STANDARD_SIZE, "user guide: the right-click menu on a commit row with two branches (flat)",
             setup=["commit {two}", "@scroll-to-selected", "wait 0.6", "@right-click-selected"], settle=1.0,
             expect={"menu": "true", "menu_items": flat_row_menu}, post_expect={"menu": "true"},
             note="a commit with two branches, right-clicked: Hide and Solo for each branch in one flat list, then Show all (greyed out while nothing is hidden)"),
        Shot("row-menu-submenu", "still", STANDARD_SIZE, "user guide: the right-click menu on a commit row with five branches (submenus)",
             setup=["commit {five}", "@scroll-to-selected", "wait 0.6", "@right-click-selected", "wait 0.5", "@hover-menu-line 1", "wait 0.6"],
             settle=1.0, variant="five-branches",
             expect={"menu": "true", "menu_items": submenu_row_menu, "menu_submenu": "1", "menu_children": lambda v: menu_lines(v)[:2] == ["Hide", "Solo"]},
             post_expect={"menu": "true", "menu_submenu": "1"},
             note="a commit with five branches, in a copy of the demo repository: one line per branch, the second one's submenu (Hide, Solo) open"),
        Shot("row-menu-no-branch", "still", STANDARD_SIZE, "user guide: the right-click menu on a commit with no branch",
             setup=["commit {nobranch}", "@scroll-to-selected", "wait 0.6", "@right-click-selected"], settle=1.0,
             expect={"menu": "true", "menu_items": no_branch_row_menu}, post_expect={"menu": "true"},
             note="a commit that no branch points at: Hide and Solo greyed out, the line This commit has no branch"),
        Shot("details-no-branch", "still", STANDARD_SIZE, "user guide: the details panel of a commit with no branch",
             setup=["commit {nobranch}"], settings={"details.layout": "tree"}, settle=1.5, expect={"details": "true", "files": lambda v: int(v) >= 1},
             note="the dimmed eye and viewfinder where the label chips would be; their tooltip is not captured (the pointer stays away)"),
        Shot("panels-collapsed", "still", STANDARD_SIZE, "user guide: the panels",
             setup=["commit {merge}", "left off", "right off"], settle=1.0),
        Shot("left-panel", "still", STANDARD_SIZE, "user guide: the left panel",
             setup=["commit {merge}", "mouse move {filter_x} {filter_y}", "mouse down {filter_x} {filter_y}",
                    "mouse up {filter_x} {filter_y}", "type feat"], settle=1.0,
             note="clicks the filter box at a guessed position (filter_x, filter_y in run_shot); check the first picture"),
        Shot("command-palette", "still", STANDARD_SIZE, "user guide: the command palette",
             setup=["commands"], settle=1.0, expect={"finder": "true", "finder_repos": "0"},
             post_expect={"finder": "true", "finder_repos": "0"},
             note="the greyed-out write commands show what is not built yet; saved only if no repository row is listed"),
        Shot("welcome", "still", STANDARD_SIZE, "user guide: the welcome screen (no repository open)",
             no_repo=True, settle=1.0, expect={"tabs": "0"}, post_expect={"tabs": "0"},
             note="no repository, no tab and an empty recent list (a fresh settings folder), so no path shows; "
                  "the status bar has no repository path, so there is nothing to measure"),
        Shot("tab-bar", "still", STANDARD_SIZE, "user guide: the tabs (a close-up)", tabs=2, settle=1.0,
             crop=TAB_BAR_CROP, note="three tabs, cropped to the title bar and the tab strip; the pointer guard keeps a tooltip away"),
        Shot("scroll", "animation", ANIMATION_SIZE, "user guide only (never the README): the graph while scrolling",
             steps=scroll_steps, setup=["commit {merge}"], guide_only=True, caption=SCROLL_CAPTION,
             note="GUIDE ONLY. Not for the README and never a proof of speed; the caption is required"),
        Shot("open-commit-diff", "animation", ANIMATION_SIZE, "README; user guide: commit details and diff",
             steps=open_diff_steps),
        Shot("panels", "animation", ANIMATION_SIZE, "user guide: the panels", steps=panel_steps,
             setup=["commit {merge}"], gif=False),  # the 640 px GIF that fits the cap is unreadable: WebP only
    ]


def spare_shots():
    """Extra stills made only when asked for with --only."""
    return [
        Shot("about", "still", STANDARD_SIZE, "user guide: the About card with the version", setup=["about"], settle=0.8, expect={"about": "true"},
             note="spare: never written into docs/assets/screens (about_refusal); built with GITMEDUSSA_COMMIT set to the short commit of the build, the card reads Version 0.6.0 (and that commit)"),
        Shot("history-diff", "still", STANDARD_SIZE, "user guide: file history, diff side",
             setup=["history {head} " + LONG_FILE], settle=1.5, expect={"history": "true"}),
    ]


def about_refusal(chosen, out):
    """The error text when the About card (about.png shows the repository address with an account name)
    would be written into the published pictures folder, else None."""
    if "about" not in [shot.name for shot in chosen]:
        return None
    parts = [part.lower() for part in os.path.realpath(out).replace(os.sep, "/").split("/")]
    for i in range(len(parts) - 2):
        if parts[i:i + 3] == ["docs", "assets", "screens"]:
            return ("refusing to write about.png into a folder named docs/assets/screens: the About card shows the "
                    "repository address with an account name and is never published; use another --out folder")
    return None


def chosen_shots(only):
    """The shots to make: the main list, or the named ones (spares included). An unknown name
    raises ValueError, so a typo is not a silent empty run."""
    everything = shots() + spare_shots()
    if not only:
        return shots()
    known = {s.name for s in everything}
    unknown = [name for name in only if name not in known]
    if unknown:
        raise ValueError("unknown picture name(s): %s. Known: %s" % (", ".join(unknown), ", ".join(sorted(known))))
    return [s for s in everything if s.name in only]


# --------------------------------------------------------------------------------------------
# One launch.
# --------------------------------------------------------------------------------------------


def settings_text(tab_paths, extra):
    lines = ["gitmedussa-settings 1", "# Written for one launch of the picture rig."]
    for path in tab_paths:
        lines.append("tab = " + path)
    lines.append("active = 0")
    for key, value in sorted(extra.items()):
        lines.append("%s = %s" % (key, value))
    return "\n".join(lines) + "\n"


def launch_plan(shot, binary, repo, companions, work):
    """What one launch is: the program, its arguments, its environment and its settings folder
    (a fresh one, inside `work`). Pure, so a test can check it without launching anything."""
    settings_dir = os.path.join(work, "settings-" + shot.name)
    tab_paths = [repo] + list(companions[:shot.tabs])
    if shot.tabs == 0:
        tab_paths = []
    argv = [binary, "--size", "%dx%d" % (shot.size[0], shot.size[1])]
    if shot.tabs == 0 and not shot.no_repo:
        argv.append(repo)
    env_extra = {"GITMEDUSSA_SETTINGS_DIR": settings_dir}
    return {
        "argv": argv,
        "env_extra": env_extra,
        "settings_dir": settings_dir,
        "settings_text": settings_text(tab_paths, shot.settings),
    }


class Rig(object):
    """A running screenshot example: send a line, read the answer line."""

    def __init__(self, plan, popen=subprocess.Popen):
        env = dict(os.environ)
        env.update(plan["env_extra"])
        os.makedirs(plan["settings_dir"], exist_ok=True)
        with open(os.path.join(plan["settings_dir"], "settings.txt"), "w", encoding="utf-8") as f:
            f.write(plan["settings_text"])
        self.process = popen(plan["argv"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                             stderr=subprocess.DEVNULL, env=env, universal_newlines=True, bufsize=1)
        self.selector = selectors.DefaultSelector()
        self.selector.register(self.process.stdout, selectors.EVENT_READ)

    @property
    def pid(self):
        return self.process.pid

    def read_line(self, timeout):
        end = time.time() + timeout
        while time.time() < end:
            if self.process.poll() is not None and not self.selector.select(0):
                raise RuntimeError("the rig ended with exit code %r" % self.process.returncode)
            if self.selector.select(0.2):
                line = self.process.stdout.readline()
                if line:
                    return line.strip()
        raise RuntimeError("the rig did not answer in %d s" % timeout)

    def wait_ready(self, timeout=120):
        while True:
            if self.read_line(timeout) == "READY":
                return

    def send(self, command, timeout=60):
        self.process.stdin.write(command + "\n")
        self.process.stdin.flush()
        reply = self.read_line(timeout)
        if not reply.startswith("OK"):
            raise RuntimeError("`%s` was answered with `%s`" % (command, reply))
        return reply[3:]

    def close(self):
        """Ends the process this rig started, and only that one."""
        try:
            if self.process.poll() is None:
                try:
                    self.process.stdin.write("quit\n")
                    self.process.stdin.flush()
                    self.process.wait(timeout=8)
                except Exception:
                    pass
            if self.process.poll() is None:
                self.process.terminate()
                try:
                    self.process.wait(timeout=5)
                except Exception:
                    self.process.kill()
        finally:
            self.selector.close()
            for pipe in (self.process.stdin, self.process.stdout):
                try:
                    pipe.close()
                except Exception:
                    pass


def send_retrying(rig, command, seconds=15.0):
    """Sends a command; an ERR answer is tried again for a few seconds (the commit list or the
    changed-file list may not have arrived yet). Raises the last error."""
    end = time.time() + seconds
    while True:
        try:
            return rig.send(command)
        except RuntimeError as error:
            if "was answered with `ERR" not in str(error) or time.time() > end:
                raise
            time.sleep(0.3)


def wait_for_state(rig, expect, seconds=30.0):
    """Waits until `state` says what the picture needs (for example the diff is open, the blame
    is done). `expect` maps a key to the wanted text or to a function of the text."""
    end = time.time() + seconds
    seen = {}
    while time.time() < end:
        seen = parse_kv(rig.send("state"))
        if all((want(seen.get(key, "")) if callable(want) else seen.get(key) == want) for key, want in expect.items()):
            return seen
        time.sleep(0.25)
    raise RuntimeError("the window did not reach the state %r: last state %r" % (sorted(expect), seen))


def fill(command, picks, context):
    values = dict(picks)
    values.update(context)
    return command.format(**values)


def parse_kv(reply):
    out = {}
    for part in reply.split():
        if "=" in part:
            key, value = part.split("=", 1)
            out[key] = value
    return out


class PictureRefused(Exception):
    """A picture was taken but must not be saved: the window showed something it must not."""


def state_matches(seen, expect):
    return all((want(seen.get(key, "")) if callable(want) else seen.get(key) == want) for key, want in expect.items())


def take_picture(shot, rig, window_id, window_w, measured, raw_path, callouts=None, pointer_timeout=30.0,
                 settle=0.0, clear_seconds=1.0):
    """One guarded picture of the window with id `window_id` (the window of `rig`'s process):

    1. the window of the process is looked up again and must still have this id (O1);
    2. the pointer is polled through the settle time (`settle` seconds) and must have been outside the
       window for one second in a row (`clear_seconds`) immediately before the capture; a pointer seen
       inside restarts the wait, bounded at 30 s, then the picture fails: a hover text such as a tab's
       tooltip shows a full path outside the redacted box;
    3. the window is captured, the raw capture is deleted at once, and the pointer is checked again;
    4. `shot.post_expect` is read from `state` right after the capture; if the window does not say
       it, the picture is refused and never reaches the disk (the finder: no row of the repositories
       group, whose rows show paths);
    5. the measured start of the folder name is compared with the picture, the start of the status-bar
       path and the extra rectangles are covered, then the callouts are drawn and the crop is made.
    Returns the finished image (a pure function of the capture, so a test can run it on stubs)."""

    def locate():
        return shotlib.window_bounds(rig.pid)

    shotlib.wait_for_clear_pointer(window_id, locate, shotlib.pointer_position, timeout=pointer_timeout,
                                   settle=settle, clear_seconds=clear_seconds)
    try:
        image = shotlib.capture_window(window_id, raw_path)
    finally:
        try:
            os.remove(raw_path)  # the raw capture shows the whole path: it does not stay on disk
        except OSError:
            pass
    found = locate()
    if not found or found[0] != window_id:
        raise shotlib.PointerError("the window changed during the capture")
    if shotlib.pointer_over(found[1], shotlib.pointer_position()):
        raise shotlib.PointerError("the pointer moved over the window during the capture")
    if shot.post_expect:
        seen = parse_kv(rig.send("state"))
        if not state_matches(seen, shot.post_expect):
            raise PictureRefused("%s: the window says %r after the capture, not %r: not saved"
                                 % (shot.name, {k: seen.get(k) for k in shot.post_expect}, sorted(shot.post_expect)))
    scale = shotlib.scale_of(image.width, window_w)
    image = shotlib.to_srgb(image)  # colour-managed, no display profile left in the file
    corners = shotlib.window_alpha(image)  # the window's rounded corners, put back after the boxes
    boxes = []
    if shot.no_repo:
        # No repository: the status bar has no path. Whatever text is found at its left is covered whole.
        try:
            boxes.append(shotlib.redact_status_path(image, scale, None))
        except shotlib.RedactionError:
            pass
    else:
        shotlib.check_measurement(image, scale, float(measured["status_text_end"]))
        boxes.append(shotlib.redact_status_path(image, scale, float(measured["status_prefix_end"])))
    boxes += shotlib.redact_rects(image, shot.extra_redactions, scale)
    marks = callouts if callouts is not None else shot.callouts
    if marks:
        shotlib.annotate(image, marks, scale, avoid=boxes)
    shotlib.restore_window_alpha(image, corners)
    if shot.crop:
        image = shotlib.crop_points(image, shot.crop, scale)
    return image


# The menu opens with its top left corner at the right-click. Its lines are 28 points high (`ITEM_HEIGHT` in
# crates/gitmedussa/src/overlay/menu_view.rs) inside 5 points of padding and a 1 point border, so the middle of
# the first line is 20 points below the click; 40 points in is on its text. Worked out from the code, NOT yet
# checked on a capture: the state's `menu_submenu` says whether the submenu opened. `@hover-menu-line K` rests
# the pointer on line K (0 is the first; a line with a separator above it, such as the last one, is a little lower).
MENU_FIRST_LINE = (40.0, 20.0)
MENU_LINE_H = 28.0
MENU_ROOM_BELOW = 220.0  # points under the clicked row that the menu needs inside the window


def menu_lines(value):
    """The lines of `menu_items` or `menu_children` of the rig's `state`: `_` stands for a space, `|` separates lines."""
    return [] if value in ("", "-") else value.replace("_", " ").split("|")


def flat_row_menu(value):
    """True when `menu_items` is the flat menu of a commit with two branches: Hide and Solo for each (named), then Show all."""
    lines = menu_lines(value)
    return (len(lines) == 5 and lines[0].startswith("Hide ") and lines[1].startswith("Solo ")
            and lines[2].startswith("Hide ") and lines[3].startswith("Solo ") and lines[4] == "Show all")


def submenu_row_menu(value):
    """True when `menu_items` is the menu of a commit with five branches: one line for each and Show all, none of them a Hide or Solo."""
    lines = menu_lines(value)
    return len(lines) == 6 and lines[-1] == "Show all" and not any(l.startswith(("Hide", "Solo")) for l in lines)


def no_branch_row_menu(value):
    """True when `menu_items` holds the note of a commit with no branch, between greyed Hide and Solo and Show all."""
    lines = menu_lines(value)
    return "This commit has no branch" in lines and lines[-1] == "Show all" and lines[0] == "Hide" and lines[1] == "Solo"


def selected_row_point(state_text, window_h):
    """Where to right-click the selected commit row, from the rig's `state` text: (x, y) in window points.
    Raises ValueError when no commit row is selected or the row is not where a menu has room to open."""
    seen = parse_kv(state_text)
    # the message column, not the first column: a right-click on a label chip opens that branch's own menu
    row, x, y = int(seen.get("selected_row", "-1")), float(seen.get("message_x", "-1")), float(seen.get("row_y", "-1"))
    if row >= 0 and x < 0:
        raise ValueError("the window reports no message column")
    if row < 0:
        raise ValueError("no commit row is selected")
    if y < 140.0 or y > window_h - MENU_ROOM_BELOW:
        raise ValueError("the selected row is drawn at y=%s, where the menu would not fit (window height %s)" % (y, window_h))
    return x, y


def row_menu_commands(x, y):
    """The pointer commands of a right-click on the row at (x, y): the move first, so that the window has
    the pointer over the row, then the press and the release of the right button."""
    return ["mouse move %s %s" % (x, y), "mouse down %s %s right" % (x, y), "mouse up %s %s right" % (x, y)]


def menu_line_point(click, line):
    """Where the pointer rests to open the submenu of line `line` of a row menu opened at `click`."""
    return click[0] + MENU_FIRST_LINE[0], click[1] + MENU_FIRST_LINE[1] + MENU_LINE_H * line


def run_setup_command(rig, command, picks, context):
    """One line of a shot's setup: a `wait N`, a rig command (ERR is tried again for a while), or one of the
    `@` steps that need the window's answer first (`@scroll-to-selected`, `@right-click-selected`,
    `@hover-menu-line K`)."""
    if command.startswith("wait "):
        time.sleep(float(command.split()[1]))
    elif command == "@scroll-to-selected":
        # the selected row a few rows from the top of the list, so that the menu has room below it
        row = int(parse_kv(rig.send("state")).get("selected_row", "-1"))
        if row < 0:
            raise RuntimeError("no commit row is selected")
        send_retrying(rig, "scroll-row %d" % max(0, row - 3))
    elif command == "@right-click-selected":
        x, y = selected_row_point(rig.send("state"), context["window_h"])
        context["click"] = (x, y)
        for line in row_menu_commands(x, y):
            send_retrying(rig, line)
            time.sleep(0.3)
    elif command.startswith("@hover-menu-line "):
        x, y = menu_line_point(context["click"], int(command.split()[1]))
        send_retrying(rig, "mouse move %s %s" % (x, y))
    else:
        send_retrying(rig, fill(command, picks, context))


def run_shot(shot, binary, repo, companions, picks, work, out_dir, menu_at=None, callouts=None):
    """The real thing for one picture. Captures only the window of the process started here."""
    if shot.variant:
        repo, extra = make_variant(repo, shot.variant, work)
        picks = dict(resolve_picks(repo), **extra)
    plan = launch_plan(shot, binary, repo, companions, work)
    rig = Rig(plan)
    try:
        rig.wait_ready()
        found = None
        for _ in range(60):
            found = shotlib.find_window(rig.pid)
            if found:
                break
            time.sleep(0.25)
        if not found:
            raise RuntimeError("the window of process %d was not found" % rig.pid)
        window_id, _ = found
        layout = parse_kv(rig.send("layout"))
        window_w = float(layout["window"].split("x")[0])
        context = {"left_w": float(layout.get("left", 260)), "right_w": float(layout.get("right", 340)),
                   "window_h": float(layout["window"].split("x")[1]),
                   "filter_x": FILTER_POINT[0], "filter_y": FILTER_POINT[1]}
        if menu_at:
            context["menu_x"], context["menu_y"] = menu_at
        else:
            context["menu_x"] = window_w - context["right_w"] + RIGHT_CLICK_OFFSET[0]
            context["menu_y"] = RIGHT_CLICK_OFFSET[1]
        # the pointer moves to a quiet spot above the file list, so the hover text of a file row
        # (its full path) does not sit on top of the menu
        context["item_x"] = context["menu_x"] + MENU_ITEM_OFFSET[0]
        context["item_y"] = context["menu_y"] + MENU_ITEM_OFFSET[1]
        for command in shot.setup:
            run_setup_command(rig, command, picks, context)
        if shot.expect:
            wait_for_state(rig, shot.expect)
        measured = {} if shot.no_repo else parse_kv(rig.send("measure"))
        raw_path = os.path.join(work, shot.name + "-raw.png")
        os.makedirs(out_dir, exist_ok=True)

        def grab(settle=0.0, clear_seconds=1.0):
            return take_picture(shot, rig, window_id, window_w, measured, raw_path, callouts,
                                settle=settle, clear_seconds=clear_seconds)

        if shot.kind == "still":
            image = grab(settle=shot.settle)
            target = os.path.join(out_dir, shot.name + ".png")
            size = shotlib.optimise_png(image, target)
            return {"file": target, "bytes": size}
        frames, holds = [], []
        for commands, settle, hold in shot.steps(context):
            for command in commands:
                send_retrying(rig, fill(command, picks, context))
            # the first frame needs a second of clear pointer; the later ones are checked before and after
            image = grab(settle=settle, clear_seconds=1.0 if not frames else 0.0)
            frames.append(shotlib.resized(image, CAPTURE_WIDTH_FOR_ANIMATION))
            holds.append(hold)
        frames, holds = shotlib.drop_repeats(frames, holds)
        target = os.path.join(out_dir, shot.name + ".webp")
        size, width, quality = shotlib.fit_animation(frames, holds, target, MAX_ANIMATION_BYTES, "webp")
        result = {"file": target, "bytes": size, "frames": len(frames), "width": width, "quality": quality}
        if shot.gif and not shot.guide_only:  # the GIF is the README's fallback; a guide-only animation has no README use
            gif = os.path.join(out_dir, shot.name + ".gif")
            gif_size, gif_width, _ = shotlib.fit_animation(frames, holds, gif, MAX_ANIMATION_BYTES, "gif", widths=(960, 800, 720, 640, 560))
            result["gif"] = gif
            result["gif_bytes"] = gif_size
        if shot.caption:
            count = parse_kv(rig.send("state")).get("commits", "?")
            caption = shot.caption.format(count=count)
            caption_file = os.path.join(out_dir, shot.name + ".caption.txt")
            with open(caption_file, "w", encoding="utf-8") as f:
                f.write(caption + "\n")
            result["caption_file"] = caption_file
            result["guide_only"] = shot.guide_only
        return result
    finally:
        rig.close()


# --------------------------------------------------------------------------------------------
# Commands.
# --------------------------------------------------------------------------------------------


def synthetic_self_check(out_dir):
    """The post-processing on made-up images: proves the box and the animation code run here."""
    from PIL import Image, ImageDraw

    scale = 2.0
    image = Image.new("RGB", (1280 * 2, 800 * 2), (30, 33, 40))
    draw = ImageDraw.Draw(image)
    bar_top = 800 * 2 - 26 * 2
    draw.rectangle([0, bar_top, 1280 * 2, 800 * 2], fill=(22, 24, 29))
    draw.rectangle([24, bar_top + 14, 700, bar_top + 30], fill=(154, 163, 178))  # the path text
    rect = shotlib.redact_status_path(image, scale, 330.0)
    frames = [Image.new("RGB", (640, 400), (i * 20, 40, 60)) for i in range(5)]
    path = os.path.join(out_dir, "selfcheck.webp")
    size = shotlib.assemble_animation(frames, 66, path, "webp")
    return {"redaction_rect_px": rect, "animation_bytes": size}


def command_plan(args):
    work = tempfile.mkdtemp(prefix="shots-plan-")
    try:
        repo = args.repo or "<demo>/aurora-station"
        companions = ["<demo>/aurora-dashboard", "<demo>/aurora-gateway"]
        for shot in chosen_shots(getattr(args, "only", None)):
            plan = launch_plan(shot, args.binary or "<screenshot-scenes>", repo, companions, work)
            print("%s (%s, %dx%d points): %s" % (shot.name, shot.kind, shot.size[0], shot.size[1], shot.uses))
            print("  launch: %s" % " ".join(plan["argv"]))
            print("  settings: GITMEDUSSA_SETTINGS_DIR=<fresh folder> (%d lines)" % len(plan["settings_text"].splitlines()))
            for command in shot.setup:
                print("  command: %s" % command)
            if shot.steps:
                steps = shot.steps({})
                print("  animation: %d steps, playback %d fps" % (len(steps), PLAYBACK_FPS))
            if shot.guide_only:
                print("  GUIDE ONLY, never the README. Required caption: %s" % shot.caption)
            if shot.crop:
                print("  crop (points): %s" % (shot.crop,))
            if shot.callouts:
                print("  callouts: %s" % (shot.callouts,))
            if shot.post_expect:
                print("  saved only if, right after the capture, state says: %s" % sorted(shot.post_expect.items()))
            if shot.note:
                print("  note: %s" % shot.note)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    return 0


def command_dry_run(args):
    command_plan(args)
    out = args.out or tempfile.mkdtemp(prefix="shots-dry-")
    os.makedirs(out, exist_ok=True)
    print(json.dumps(synthetic_self_check(out), sort_keys=True))
    print("dry run: nothing was launched and nothing was captured")
    return 0


# Derived stills: a crop of a picture that was already taken (no new capture). (name, source, crop in points of
# the window image). `graph-lanes-crop` is the graph alone for the README: no side strips, no toolbar, no status
# bar; the edges fall between two rows and cut no text.
GRAPH_LANES_CROP = (32.0, 133.0, 932.0, 778.0)
DERIVED_STILLS = [("graph-lanes-crop", "graph-lanes", GRAPH_LANES_CROP)]


def derive_still(source_path, out_path, crop_pt, window_w_pt=1280.0):
    """Writes the crop `crop_pt` (points) of the picture at `source_path` to `out_path`. The scale is the
    picture's width over the window's. A crop that reaches the status bar is refused: the box rule is
    applied by the capture, not here, so a derived picture stays above the bar."""
    from PIL import Image

    with Image.open(source_path) as source:
        source.load()
        scale = source.width / float(window_w_pt)
        if crop_pt[3] > source.height / scale - shotlib.STATUS_BAR_HEIGHT_PT:
            raise ValueError("the crop reaches the status bar")
        image = shotlib.crop_points(source, crop_pt, scale)
    return shotlib.optimise_png(image, out_path)


def command_derive(args):
    for name, source, crop in DERIVED_STILLS:
        src = os.path.join(args.out, source + ".png")
        target = os.path.join(args.out, name + ".png")
        print("%s: %d bytes" % (target, derive_still(src, target, crop)))
    return 0


def command_check_permission(args):
    print("window pictures may be read: %s" % shotlib.screen_capture_allowed())
    return 0


def parse_point_list(text, count):
    values = [float(v) for v in text.split(",")]
    if len(values) != count:
        raise ValueError("`%s` needs %d numbers separated by commas" % (text, count))
    return values


def apply_overrides(chosen, args):
    """`--crop NAME=L,T,R,B` and `--callout N=X,Y` correct the guessed rectangles and positions
    after a look at the first capture, without editing the code. Raises ValueError on a mistake."""
    for item in args.crop or []:
        name, _, rect = item.partition("=")
        match = [s for s in chosen if s.name == name and s.crop]
        if not match:
            raise ValueError("--crop %s: no such picture with a crop among the chosen ones" % name)
        match[0].crop = tuple(parse_point_list(rect, 4))
    hero = getattr(args, "hero_size", None)
    if hero:
        size = tuple(parse_point_list(hero, 2))
        for shot in chosen:
            if shot.size == HERO_SIZE:
                shot.size = size
    marks = {}
    for item in args.callout or []:
        number, _, point = item.partition("=")
        x, y = parse_point_list(point, 2)
        marks[int(number)] = (int(number), x, y)
    if marks:
        for shot in chosen:
            if shot.callouts:
                shot.callouts = [marks.get(n, (n, x, y)) for n, x, y in shot.callouts]


def command_run(args):
    if not args.repo or not args.out:
        print("capture.py: run needs --repo and --out", file=sys.stderr)
        return 2
    try:
        chosen = chosen_shots(args.only)
        apply_overrides(chosen, args)
        menu_at = tuple(parse_point_list(args.menu_at, 2)) if args.menu_at else None
    except ValueError as error:
        print("capture.py: %s" % error, file=sys.stderr)
        return 2
    refusal = about_refusal(chosen, args.out)
    if refusal:
        print("capture.py: %s" % refusal, file=sys.stderr)
        return 2
    if not args.binary or not os.path.exists(args.binary):
        print("capture.py: --binary must be the built screenshot-scenes example", file=sys.stderr)
        return 2
    if not shotlib.screen_capture_allowed():
        print("capture.py: this program may not read window pictures (Screen Recording permission)", file=sys.stderr)
        return 2
    work = tempfile.mkdtemp(prefix="shots-run-")
    try:  # whatever happens, even an interruption, the work folder (raw captures included) is removed
        repo = os.path.abspath(args.repo)
        parent = os.path.dirname(repo)
        companions = []
        for name, profile in (("aurora-dashboard", "dashboard"), ("aurora-gateway", "gateway")):
            folder = os.path.join(parent, name)
            if not os.path.exists(folder):
                subprocess.run([sys.executable, DEMO_SCRIPT, folder, "--profile", profile], check=True, stdout=subprocess.DEVNULL)
            companions.append(folder)
        picks = resolve_picks(repo)
        results = {}
        failed = []
        for shot in chosen:
            print("capturing %s ..." % shot.name, flush=True)
            try:
                results[shot.name] = run_shot(shot, args.binary, repo, companions, picks, work, args.out, menu_at,
                                              shot.callouts or None)
            except Exception as error:  # one bad picture does not stop the others
                failed.append(shot.name)
                print("  FAILED %s: %s" % (shot.name, error), flush=True)
                continue
            print("  %s" % json.dumps(results[shot.name], sort_keys=True), flush=True)
    finally:
        shutil.rmtree(work, ignore_errors=True)
    if failed:
        print("failed: %s" % ", ".join(failed))
        return 1
    return 0


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    for name in ("plan", "dry-run", "run", "check-permission", "derive"):
        p = sub.add_parser(name)
        p.add_argument("--binary")
        p.add_argument("--repo")
        p.add_argument("--out")
        p.add_argument("--only", nargs="*")
        p.add_argument("--menu-at", help="X,Y in window points for the right-click of the context-menu picture")
        p.add_argument("--crop", action="append", metavar="NAME=L,T,R,B", help="corrects the crop rectangle (points) of a cropped picture")
        p.add_argument("--hero-size", metavar="W,H", help="the window size (points) of the 1440 x 900 hero pictures, for a screen where the pointer is in the way")
        p.add_argument("--callout", action="append", metavar="N=X,Y", help="corrects the position (points) of callout N")
    args = parser.parse_args(argv)
    if args.command in ("plan", "dry-run"):
        try:
            chosen_shots(args.only)
        except ValueError as error:
            print("capture.py: %s" % error, file=sys.stderr)
            return 2
    return {"plan": command_plan, "dry-run": command_dry_run, "run": command_run,
            "check-permission": command_check_permission, "derive": command_derive}[args.command](args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
