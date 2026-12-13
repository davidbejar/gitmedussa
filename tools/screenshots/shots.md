# The documentation's pictures: the shot list and how they are made

Twelve stills and three animations of the gitMedussa 0.5.1 window on the invented demo repository
`aurora-station` ([tools/demo-repo](../demo-repo/README.md)). Mac pictures only. Every picture has
the start of the status-bar path covered by a black box. The final files go to
`docs/assets/screens/<name>.png` (stills) and `docs/assets/screens/<name>.webp` and `.gif`
(animations).

## How a picture is made

1. **The window.** `crates/gitmedussa/examples/screenshot-scenes` opens the real main window: the
   library `gitmedussa` of 0.5.1 with the same loader, workers and watcher as the application, started
   the way `gitmedussa::run` starts them. It also reads one command per line from its standard input
   (`row 3`, `commit <id>`, `file 0`, `finder`, `type sampl`, `left off`, `scroll 300` ...; the full
   list is the table at the top of `examples/screenshot-scenes/scenes.rs`) and does what a person
   would do, through the application's public API and GPUI's own in-window events. It never moves the
   real pointer and needs no Accessibility permission. It refuses to start unless
   `GITMEDUSSA_SETTINGS_DIR` is set, so it can never touch the settings of the person who runs it.
2. **The capture.** `tools/screenshots/capture.py` starts that program once per picture with a fresh
   settings folder, finds the window of THAT process by its process id (Quartz `CGWindowListCopyWindowInfo`,
   reading only the owner id, layer, number and size) and runs `screencapture -l <window id> -o -x file.png`:
   one window, no shadow, no sound. It never captures the screen, the desktop, the menu bar or any other window.
3. **The redaction.** The program measures where the repository's folder name starts in the status bar
   (`measure`, using GPUI's own text layout); `shotlib.status_path_rect` turns that into the box (the
   whole height of the 26-point bar, from 6 points left of the text to 2 points past the end of the part
   of the path before the folder name, anchored to the bottom-left of the picture; the test pins the
   rectangle). The function that draws it checks the box is solid and the run prints the rectangle.
   If the measurement is missing, the whole path is covered, folder name included. A reviewer must still
   look at every picture (CLAUDE.md). The finder lists open tabs and recent folders with their paths: for
   that picture, and for the welcome screen if it is ever shown, `extra_redactions` rectangles are set after
   looking at the first capture.
4. **Waiting for the right state.** A command that cannot work yet answers `ERR` (for example `file 0`
   before the changed-file list has arrived) and the tool tries it again for up to 15 s; before each
   picture it polls the `state` command until the window is in the state the picture needs (the diff is open,
   the blame is `Done`, the menu is open, ...). A picture that never gets there fails alone; the others go on.
5. **The files.** Stills: lossless PNG at 2x (a 1280 by 800 point window is 2560 by 1600 pixels; the hero
   is 1440 by 900 points). Animations: frames captured in lock step (below), shrunk to 1280 pixels wide,
   identical neighbours merged, then written as animated WebP and as GIF, each shrunk until it is under
   1.5 MB.

### Animations are stepped, not recorded

`screencapture -l` takes one still. Its speed was NOT measured (no capture was allowed in the
preparation phase). So the animation is not a recording: the rig applies one step (`scroll 300`), waits
a moment for the frame, captures one still, and the next step follows. The playback speed (15 frames a
second) comes from the frame durations written into the file, so the motion is smooth whatever the capture
speed; only the time to make the animation depends on it (about a third to half a second a frame is assumed:
to be measured on the first capture of phase 2). Steps that arrive on their own, such as the blame filling
in, cannot be stepped; they are not in the list.
`screencapture -v` (video) records the screen; the manual does not say it can be limited to one
window, so it is NOT used.

GitHub's documentation lists PNG, GIF, JPEG, SVG and some video types as supported attachments and says
nothing about WebP. So the README should use the GIF; the documentation site (MkDocs on GitHub Pages, shown
in a browser) can use the animated WebP. Both are made.

## The binary and the build

An honest note first. The example is built with the crate's dev-dependencies, so the `gpui` and
`gitmedussa-core` it links carry their `test-support` features, which the released application never
has. In the core that feature adds one function the example does not call. In GPUI it gates 135 pieces
of code (test platform types, recording of debug bounds, and the like); the example still uses the real
macOS platform. Nothing suggests the drawing differs, but it was NOT compared with the released binary.
Say "built from the 0.5.1 source" and not "the released binary" if the question is asked.

Everything comes from the example: the released `gitmedussa` binary cannot reach the details of a
commit, a real diff, the finder, the search, a menu or the About card without a person using the mouse.
The example is the same window code; it is a separate executable that no installer contains (it is built
only with `--example`). Build it from the 0.5.1 tree so that the About card says 0.5.1 and the commit of
the release (`git diff 45fa4897 -- 'crates/*/src' Cargo.toml Cargo.lock` is empty on this branch: the
application source is exactly that of the release commit `45fa4897`):

```sh
GITMEDUSSA_COMMIT=45fa4897 cargo build --release -p gitmedussa --example screenshot-scenes   # through the build slot wrapper
```

Run the pictures (the virtual environment holds Pillow and the Quartz bindings; nothing is installed system-wide):

```sh
python3 tools/demo-repo/make-demo-repo.py <work>/aurora-station
<venv>/bin/python tools/screenshots/capture.py run --binary target/release/examples/screenshot-scenes \
    --repo <work>/aurora-station --out docs/assets/screens [--only NAME ...] [--menu-at X,Y]
<venv>/bin/python tools/screenshots/capture.py plan       # what would be done; launches nothing
<venv>/bin/python tools/screenshots/capture.py dry-run    # plan, plus the redaction and animation code on made-up images
```

## The shot list

Window sizes are in points (the display is 2x). "Rig" is the example; the commands are in order.
`{merge}`, `{multi}`, `{diffc}`, `{head}`, `{stash_parent}` are commit ids the tool finds in the
demo repository by property (the newest merge, the commit with the most changed files on `main`, a modest
change to one C file, `HEAD`, the commit the newest stash was made on), so a change of the generator
does not break a shot.

| Name | Window | State and how it is reached | Used in |
| --- | --- | --- | --- |
| `overview` | 1440 x 900 | Three tabs (`aurora-station`, `aurora-dashboard`, `aurora-gateway`: a settings file with three `tab =` lines), left panel open, the graph with many coloured lanes, labels and avatars, the Uncommitted changes row at the top, nothing selected. No command. | README hero; user guide, the main window |
| `details` | 1280 x 800 | `commit {multi}`; setting `details.layout = tree`. Commit details with many files in a tree, line counts. | README features; user guide, commit details |
| `diff-split` | 1280 x 800 | `commit {diffc}`, `file 0`; settings `diff.mode = split`, `diff.word = on`. Split diff with changed words marked, the graph squeezed beside it. | README features; user guide, the diff |
| `diff-unified` | 1280 x 800 | The same with `diff.mode = unified`. | User guide, the diff |
| `uncommitted` | 1280 x 800 | `scroll-row 0`, `wip`. The uncommitted row selected: staged, unstaged and untracked lists. | User guide, uncommitted changes |
| `stash-row` | 1280 x 800 | `commit {stash_parent}`. The stash head with its badge beside the commit it was made on. Needs a look that the head is in view. | User guide, stashes |
| `search` | 1280 x 800 | `search wind`. Matches highlighted, the rest dimmed, the count in the box. | User guide, search |
| `finder` | 1280 x 800 | `commit {merge}`, `finder`, `type sampl`. Groups: a file, a branch, a command. Open-tab paths in the list need extra redaction rectangles. | User guide, the finder |
| `history-blame` | 1280 x 800 | `history {head} firmware/src/sampling.c blame`, then 4 s for the blame to finish. The File side with blame, two switches, the list of commits with a "Renamed from" row. | README features; user guide, file history and blame |
| `context-menu` | 1280 x 800 | `commit {multi}`, a right button down and up at a point over the first changed file (a guess: 80 points in from the left edge of the right panel, 330 points down). It has to be corrected by looking at the first picture (`--menu-at X,Y`). The menu: File history, File blame, Copy file path. | User guide, the right-click menu |
| `panels-collapsed` | 1280 x 800 | `commit {merge}`, `left off`, `right off`: both panels reduced to the Branches and Details strips (0.5.1). | User guide, the panels |
| `about` | 1280 x 800 | `about`. The card with "Version 0.5.1 (45fa489)". | User guide, the About card; the install page |
| `scroll` (animation) | 1280 x 800 | `commit {merge}`, then 75 steps of `scroll N` with N following a sine (a push and a glide, 15 frames a second, about 5 s). | README; user guide, the graph |
| `open-commit-diff` (animation) | 1280 x 800 | Select three commits, then `commit {diffc}`, `file 0` (the diff opens), `close-diff`; each state held 0.9 to 2.6 s. | README; user guide, details and diff |
| `panels` (animation) | 1280 x 800 | `mouse move/down/move held.../up` on the left divider (in, out, back), then `left off`, `left on`, `right off`, `right on`. If the drag does not engage, the toggles still make the animation. | User guide, the panels |

Spare stills, made only with `--only`: `command-palette` (`commands`: runnable commands and the greyed-out
write commands), `history-diff` (`history {head} firmware/src/sampling.c`: the Diff side), `left-panel`
(a click on the filter box at a guessed point, then `type feat`). Fact base section 10 also lists the
automatic-refresh and the blame-as-it-arrives animations: they depend on timing the rig does not step and
are not planned.

## What phase 2 holds the screen for

- Before the screen is needed (no screen, no window): build the example in release (a few minutes, through
  the build slot), run the demo script (2 s), run the tests.
- Calibration, about 10 to 15 minutes: one launch of `overview` and `context-menu`, looking at the pictures,
  fixing the measurement (is the box right?), the right-click point, the finder redactions and the speed of a
  captured frame.
- The run: twelve stills at 10 to 20 s each (a launch, the load, the settle, the capture, the quit): 3 to 4
  minutes. Three animations at 75 to 85 captured frames each: 1 to 2 minutes each, if a frame takes under a
  second. The GIF and WebP fitting takes some seconds each, with no window open.
- Estimate: 20 to 30 minutes with the window appearing and disappearing a few dozen times; plan for 45.

What the maintainer must not do meanwhile: do not lock the screen or let the display sleep (the run
should hold it awake with `caffeinate -d`); do not switch to another Space or put a program in full screen;
do not cover the window with other windows (a fully covered window is not drawn); do not type or click
while a window is up: every launch takes the keyboard focus, so a key pressed then would go to it. Using
the pointer elsewhere on another display is harmless; the rig sends its events inside the window and does
not move the pointer.
