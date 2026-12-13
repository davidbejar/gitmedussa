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
RIGHT_CLICK_OFFSET = (80.0, 330.0)
HERO_SIZE = (1440, 900)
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
    # a modest change to one C file: a diff that fits on the screen
    current, files = None, []
    found = None
    for line in git(repo, "log", "--all", "--no-merges", "-n", "400", "--numstat", "--format=@%H").split("\n"):
        if line.startswith("@"):
            if current and len(files) == 1 and files[0][2].endswith(".c") and files[0][0] >= 3 and files[0][1] >= 3 and files[0][0] + files[0][1] <= 40:
                found = found or current
            current, files = line[1:], []
        elif line.strip():
            added, deleted, path = (line.split("\t") + ["", "", ""])[:3]
            files.append((int(added) if added.isdigit() else 0, int(deleted) if deleted.isdigit() else 0, path))
    picks["diffc"] = found or picks["head"]
    stash_parent = git(repo, "rev-parse", "--verify", "-q", "stash@{0}^1").strip() if git(repo, "stash", "list").strip() else ""
    if stash_parent:
        picks["stash_parent"] = stash_parent
    return picks


# --------------------------------------------------------------------------------------------
# What a picture is.
# --------------------------------------------------------------------------------------------


class Shot(object):
    def __init__(self, name, kind, size, uses, setup=(), settings=None, tabs=0, settle=0.8,
                 steps=None, extra_redactions=(), note="", expect=None):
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
    left = context.get("left_w", 260.0)
    y = 420
    steps = [(["layout"], 0.3, 700), (["mouse move %f %d" % (left, y)], 0.1, 100), (["mouse down %f %d" % (left, y)], 0.1, 100)]
    path = [left - 4 * i for i in range(1, 26)] + [left - 100 + 8 * i for i in range(1, 31)] + [left + 140 - 7 * i for i in range(1, 21)]
    for x in path:
        steps.append((["mouse move %f %d held" % (x, y)], 0.06, 66))
    steps.append((["mouse up %f %d" % (path[-1], y)], 0.2, 700))
    steps += [(["left off"], 0.5, 1000), (["left on"], 0.5, 900), (["right off"], 0.5, 1000), (["right on"], 0.5, 900)]
    return steps


def shots():
    """The twelve stills and three animations of the plan (tools/screenshots/shots.md)."""
    return [
        Shot("overview", "still", HERO_SIZE, "README hero; user guide: the main window",
             tabs=2, settle=1.5, note="three tabs, nothing selected, the uncommitted row at the top of the graph"),
        Shot("details", "still", STANDARD_SIZE, "README features; user guide: commit details",
             setup=["commit {multi}"], settings={"details.layout": "tree"}, settle=1.5,
             expect={"details": "true", "files": lambda v: int(v) >= 5}),
        Shot("diff-split", "still", STANDARD_SIZE, "README features; user guide: the diff",
             setup=["commit {diffc}", "file 0"], settings={"diff.mode": "split", "diff.word": "on"}, settle=1.8,
             expect={"diff": "true"}),
        Shot("diff-unified", "still", STANDARD_SIZE, "user guide: the diff, unified layout",
             setup=["commit {diffc}", "file 0"], settings={"diff.mode": "unified", "diff.word": "on"}, settle=1.8,
             expect={"diff": "true"}),
        Shot("uncommitted", "still", STANDARD_SIZE, "user guide: uncommitted changes",
             setup=["scroll-row 0", "wip"], settle=1.5),
        Shot("stash-row", "still", STANDARD_SIZE, "user guide: stashes in the graph",
             setup=["commit {stash_parent}"], settle=1.5,
             note="the stash head sits beside the commit the stash was made on; check it is in view"),
        Shot("search", "still", STANDARD_SIZE, "user guide: searching the graph",
             setup=["search wind"], settle=2.5),
        Shot("finder", "still", STANDARD_SIZE, "user guide: the finder",
             setup=["commit {merge}", "finder", "type sampl"], settle=1.0, expect={"finder": "true"},
             note="the finder shows the path of open tabs and recents: check the first picture and add rectangles to extra_redactions"),
        Shot("history-blame", "still", STANDARD_SIZE, "README features; user guide: file history and blame",
             setup=["history {head} " + LONG_FILE + " blame"], settle=1.0,
             expect={"history": "true", "blame": "Done"}),
        Shot("context-menu", "still", STANDARD_SIZE, "user guide: the right-click menu on a file",
             setup=["commit {multi}", "wait 2", "mouse move {menu_x} {menu_y}", "mouse down {menu_x} {menu_y} right",
                    "mouse up {menu_x} {menu_y} right"], settle=1.0, expect={"menu": "true"},
             note="the pointer position of the file row is a guess (RIGHT_CLICK_OFFSET): look at the first picture and pass --menu-at X,Y"),
        Shot("panels-collapsed", "still", STANDARD_SIZE, "user guide: the panels",
             setup=["commit {merge}", "left off", "right off"], settle=1.0),
        Shot("about", "still", STANDARD_SIZE, "user guide: the About card with the version", setup=["about"], settle=0.8, expect={"about": "true"}),
        Shot("scroll", "animation", ANIMATION_SIZE, "README; user guide: the graph", steps=scroll_steps,
             setup=["commit {merge}"]),
        Shot("open-commit-diff", "animation", ANIMATION_SIZE, "README; user guide: commit details and diff",
             steps=open_diff_steps),
        Shot("panels", "animation", ANIMATION_SIZE, "user guide: the panels", steps=panel_steps,
             setup=["commit {merge}"]),
    ]


def spare_shots():
    """Extra stills of section 10 of the fact base, made only when asked for with --only."""
    return [
        Shot("command-palette", "still", STANDARD_SIZE, "user guide: the command palette",
             setup=["commands"], settle=1.0, expect={"finder": "true"}, note="the greyed-out write commands show what is not built yet"),
        Shot("history-diff", "still", STANDARD_SIZE, "user guide: file history, diff side",
             setup=["history {head} " + LONG_FILE], settle=1.5, expect={"history": "true"}),
        Shot("left-panel", "still", STANDARD_SIZE, "user guide: the left panel",
             setup=["commit {merge}", "mouse move {filter_x} {filter_y}", "mouse down {filter_x} {filter_y}",
                    "mouse up {filter_x} {filter_y}", "type feat"], settle=1.0,
             note="clicks the filter box at a guessed position (FILTER_AT); check the first picture"),
    ]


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
    if shot.tabs == 0:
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


def run_shot(shot, binary, repo, companions, picks, work, out_dir, menu_at=None):
    """The real thing for one picture. Captures only the window of the process started here."""
    from PIL import Image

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
                   "filter_x": 120.0, "filter_y": 110.0}
        if menu_at:
            context["menu_x"], context["menu_y"] = menu_at
        else:
            context["menu_x"] = window_w - context["right_w"] + RIGHT_CLICK_OFFSET[0]
            context["menu_y"] = RIGHT_CLICK_OFFSET[1]
        for command in shot.setup:
            if command.startswith("wait "):
                time.sleep(float(command.split()[1]))
                continue
            send_retrying(rig, fill(command, picks, context))
        if shot.expect:
            wait_for_state(rig, shot.expect)
        measured = parse_kv(rig.send("measure"))
        prefix_end = float(measured["status_prefix_end"])
        raw_path = os.path.join(work, shot.name + "-raw.png")
        os.makedirs(out_dir, exist_ok=True)

        text_end = float(measured["status_text_end"])

        def grab():
            image = shotlib.capture_window(window_id, raw_path)
            try:
                os.remove(raw_path)  # the raw capture shows the whole path: it does not stay on disk
            except OSError:
                pass
            scale = shotlib.scale_of(image.width, window_w)
            if shot.kind == "animation":
                image = image.convert("RGB")
            shotlib.check_measurement(image, scale, text_end)
            shotlib.redact_status_path(image, scale, prefix_end)
            shotlib.redact_rects(image, shot.extra_redactions, scale)
            return image

        if shot.kind == "still":
            time.sleep(shot.settle)
            image = grab()
            target = os.path.join(out_dir, shot.name + ".png")
            size = shotlib.optimise_png(image, target)
            return {"file": target, "bytes": size}
        frames, holds = [], []
        for commands, settle, hold in shot.steps(context):
            for command in commands:
                send_retrying(rig, fill(command, picks, context))
            time.sleep(settle)
            image = grab()
            frames.append(shotlib.resized(image, CAPTURE_WIDTH_FOR_ANIMATION))
            holds.append(hold)
        frames, holds = shotlib.drop_repeats(frames, holds)
        target = os.path.join(out_dir, shot.name + ".webp")
        size, width, quality = shotlib.fit_animation(frames, holds, target, MAX_ANIMATION_BYTES, "webp")
        result = {"file": target, "bytes": size, "frames": len(frames), "width": width, "quality": quality}
        gif = os.path.join(out_dir, shot.name + ".gif")
        gif_size, gif_width, _ = shotlib.fit_animation(frames, holds, gif, MAX_ANIMATION_BYTES, "gif", widths=(960, 800, 720, 640, 560))
        result["gif"] = gif
        result["gif_bytes"] = gif_size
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
        for shot in shots():
            plan = launch_plan(shot, args.binary or "<screenshot-scenes>", repo, companions, work)
            print("%s (%s, %dx%d points): %s" % (shot.name, shot.kind, shot.size[0], shot.size[1], shot.uses))
            print("  launch: %s" % " ".join(plan["argv"]))
            print("  settings: GITMEDUSSA_SETTINGS_DIR=<fresh folder> (%d lines)" % len(plan["settings_text"].splitlines()))
            for command in shot.setup:
                print("  command: %s" % command)
            if shot.steps:
                steps = shot.steps({})
                print("  animation: %d steps, playback %d fps" % (len(steps), PLAYBACK_FPS))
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


def command_check_permission(args):
    print("window pictures may be read: %s" % shotlib.screen_capture_allowed())
    return 0


def command_run(args):
    if not args.repo or not args.out:
        print("capture.py: run needs --repo and --out", file=sys.stderr)
        return 2
    if not args.binary or not os.path.exists(args.binary):
        print("capture.py: --binary must be the built screenshot-scenes example", file=sys.stderr)
        return 2
    if not shotlib.screen_capture_allowed():
        print("capture.py: this program may not read window pictures (Screen Recording permission)", file=sys.stderr)
        return 2
    work = tempfile.mkdtemp(prefix="shots-run-")
    repo = os.path.abspath(args.repo)
    parent = os.path.dirname(repo)
    companions = []
    for name, profile in (("aurora-dashboard", "dashboard"), ("aurora-gateway", "gateway")):
        folder = os.path.join(parent, name)
        if not os.path.exists(folder):
            subprocess.run([sys.executable, DEMO_SCRIPT, folder, "--profile", profile], check=True, stdout=subprocess.DEVNULL)
        companions.append(folder)
    picks = resolve_picks(repo)
    menu_at = tuple(float(v) for v in args.menu_at.split(",")) if args.menu_at else None
    results = {}
    failed = []
    chosen = [s for s in shots() + spare_shots() if s.name in args.only] if args.only else shots()
    for shot in chosen:
        print("capturing %s ..." % shot.name, flush=True)
        try:
            results[shot.name] = run_shot(shot, args.binary, repo, companions, picks, work, args.out, menu_at)
        except Exception as error:  # one bad picture does not stop the others
            failed.append(shot.name)
            print("  FAILED %s: %s" % (shot.name, error), flush=True)
            continue
        print("  %s" % json.dumps(results[shot.name], sort_keys=True), flush=True)
    shutil.rmtree(work, ignore_errors=True)
    if failed:
        print("failed: %s" % ", ".join(failed))
        return 1
    return 0


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    for name in ("plan", "dry-run", "run", "check-permission"):
        p = sub.add_parser(name)
        p.add_argument("--binary")
        p.add_argument("--repo")
        p.add_argument("--out")
        p.add_argument("--only", nargs="*")
        p.add_argument("--menu-at", help="X,Y in window points for the right-click of the context-menu picture")
    args = parser.parse_args(argv)
    return {"plan": command_plan, "dry-run": command_dry_run, "run": command_run,
            "check-permission": command_check_permission}[args.command](args)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
