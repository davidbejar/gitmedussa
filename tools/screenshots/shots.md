# The documentation's pictures: the shot list and how they are made

Twenty-six stills and three animations (and spare stills, `about` and `history-diff`, made only when named) of the gitMedussa window (taken on 0.6.1; fourteen stills retaken on the new GPUI of 0.6.2, see the [round's page](../../docs/project/iterations/round-0-6-2.md)) on the invented demo repository
`aurora-station` ([tools/demo-repo](../demo-repo/README.md)). Mac pictures only. Every picture has
the start of the status-bar path covered by a black box. The final files go to
`docs/assets/screens/<name>.png` (stills) and `docs/assets/screens/<name>.webp` and `.gif`
(animations).

## How a picture is made

1. **The window.** `crates/gitmedussa/examples/screenshot-scenes` opens the real main window: the
   library `gitmedussa` of 0.6.0 with the same loader, workers and watcher as the application, started
   the way `gitmedussa::run` starts them. It also reads one command per line from its standard input
   (`row 3`, `commit <id>`, `file 0`, `finder`, `type mesh`, `left off`, `scroll 300`, `pick 3 9`, `hide feature/a feature/b`, `narrow-edge 300` ...; the full
   list is the table at the top of `examples/screenshot-scenes/scenes.rs`) and does what a person
   would do, through the application's public API and GPUI's own in-window events. It never moves the
   real pointer and needs no Accessibility permission. GPUI takes the bounds a window is asked for as its
   frame, native title bar included, so the example, like the application, makes room for the frame before
   the window exists (`make_room` in `window_frame`): the size asked for is that of the content. It refuses to start unless
   `GITMEDUSSA_SETTINGS_DIR` is set, so it can never touch the settings of the person who runs it.
2. **The capture.** `tools/screenshots/capture.py` starts that program once per picture with a fresh
   settings folder, finds the window of THAT process by its process id (Quartz `CGWindowListCopyWindowInfo`,
   reading only the owner id, layer, number and size) and runs `screencapture -l <window id> -o -x file.png`:
   one window, no shadow, no sound. It never captures the screen, the desktop, the menu bar or any other window.
3. **The redaction.** The program measures where the repository's folder name starts in the status bar
   (`measure`, using GPUI's own text layout); `shotlib.status_path_rect` turns that into the box (the
   whole height of the 26-point bar, from 6 points left of the text to the end of the part
   of the path before the folder name, rounded up to a whole pixel, anchored to the bottom-left of the picture; the test
   pins the rectangle). The margin is 0 points: the measured end of the hidden part is exact, and a calibration
   on the real window showed that a margin of one point clipped about 1.5 points of the first letter of the
   folder name (that letter starts right after the separator), while rounding up to a whole pixel leaves the separator
   covered and the letter whole. Before the box is drawn, the measured end of the
   status text is compared with the text found in the picture; a difference of more than 2 points refuses the
   picture. The function that draws the box checks that it is solid and the run prints the rectangle. If the
   measurement is missing, the whole path is covered, folder name included. A reviewer must still look at every
   picture (CLAUDE.md), and the first picture is looked at before the run goes on: if the first letter of the
   folder name is clipped or a sliver of the separator shows, say so; the margin is `REDACTION_MARGIN_PT`.
   The welcome screen has no repository, so there is nothing to measure: whatever text is found at the left of
   its status bar is covered whole, and if there is none, no box is drawn.
   **Guards around every capture (code, in `capture.take_picture`):**
   - the window of the rig's process is looked up again and must still have the same window id;
   - the pointer must not be over the application window (see the operator rule below); the tool waits up to
     30 s for it to leave and then fails that picture;
   - the raw capture is deleted at once and the work folder is removed in a `finally`, even after an interruption;
   - for the finder, see the next section.
   After the redaction come, in this order: the extra rectangles, the numbered callouts (never over a redaction
   box: the tool refuses), the crop. A crop is taken from the redacted picture.

**The finder rule (in code).** The finder lists open tabs and recent folders with their full path
(`Open tab · path`). The shot types the query `mesh`, which no repository name can match (none of
`aurora-station`, `aurora-dashboard`, `aurora-gateway` has an `m`; a test checks it is not even a fuzzy
subsequence), and it adds a hard rule: the example's `state` command now reports `finder_repos`, the number of
rows in the finder's REPOSITORIES group (the group whose rows show those paths; read through the finder view's
public `group_counts`, no product change). The picture is saved only if `finder_repos=0` was reported both
before and right after the capture; otherwise that picture fails and nothing is written. So the product does
expose the fact, and no description column has to be covered by a rectangle. A test with a stubbed rig checks the
refusal.

**The pointer rule (operator rule, and a code guard).** While a picture is being made the pointer must not
be over the application window: a tab's hover tooltip shows the full path of its repository, outside the
redacted box. Keep the pointer on another display, or on the desktop outside the window's rectangle, and do not
click. The guard: the tool polls the pointer position with Quartz (`CGEventGetLocation(CGEventCreate(None))`:
it only reads) through the whole settle time of a still, and requires one full second of the pointer being
outside the window (plus 4 points of margin) immediately before the capture; a pointer seen inside restarts
that second; after 30 s the picture fails. The check is made once more right after the capture. (An animation
frame is held to the one-second rule on its first frame and checked before and after on the others.) The rig's
own in-window events do not move the real pointer.
4. **Waiting for the right state.** A command that cannot work yet answers `ERR` (for example `file 0`
   before the changed-file list has arrived) and the tool tries it again for up to 15 s; before each
   picture it polls the `state` command until the window is in the state the picture needs (the diff is open,
   the blame is `Done`, the menu is open, ...). A picture that never gets there fails alone; the others go on.
5. **Colour and corners.** The capture embeds the display's colour profile, which identifies the display.
   `shotlib.to_srgb` converts every capture, colour-managed (ImageCms, from the embedded profile to sRGB), and no
   profile is written; animation frames take the same path. The window's own alpha channel (its rounded corners)
   is taken before the box is drawn and put back after it (`restore_window_alpha`), so the bottom-left corner
   stays round; animations keep it too (WebP alpha, GIF 1-bit transparency).
6. **The files.** Stills: lossless true-colour PNG at 2x (a 1280 by 800 point window is 2560 by 1600 pixels;
   the hero is 1300 by 880 points), alpha kept (the corners are transparent), written with Pillow's
   `optimize=True`. A 256-colour palette was measured on the four earlier screenshots of the project
   (`docs/design/screenshots`): it makes them about four times smaller (150 to 190 KB instead of 540 to
   750 KB) but changes up to 12% of the pixels by up to 52 of 255 in a channel, which is visible on the text
   and shadows of this interface, so it is NOT used for them. `shotlib.optimise_png` uses a palette only when it
   proves, picture by picture, an error of at most 6 per channel and a smaller file (a flat picture can pass).
   Expected sizes of a true-colour still: about 540 to 750 KB (measured on those four 2560 by 1664 pictures:
   584, 602, 745 and 545 KB), so about half the stills will be a little over 600 KB; the crops (`tab-bar`,
   `blame-gutter`) are far smaller. Dropping the alpha channel would save about 8% and lose the rounded
   corners, so it is not done. The full-size stills come to about 13 MB.
   Animations: frames captured in lock step (below), shrunk to 1280 pixels wide,
   identical neighbours merged, then written as animated WebP and (except for a guide-only animation, which is never in the README) as GIF, each shrunk until it is under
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
Say "built from the 0.6.0 source" and not "the released binary" if the question is asked.

Everything comes from the example: the released `gitmedussa` binary cannot reach the details of a
commit, a real diff, the finder, the search, a menu or the About card without a person using the mouse.
The example is the same window code; it is a separate executable that no installer contains (it is built
only with `--example`). Build it from the tree of the version being documented with the build commit set to that tree's short
commit, so that the About card (a spare shot, never published) reads "Version 0.6.0 (<commit>)": `build.rs` bakes the environment
variable `GITMEDUSSA_COMMIT` into the card as a short hash, and on a documentation branch the real HEAD is a different
commit, so without the variable the card would show the commit of the documentation branch. For 0.6.0 the pictures were
made on the branch that holds all of the iteration's code (`it6/p11-pictures`, cut from `it6/p11-guide`); for 0.6.1 they are made on `it61/p7b-guide-pictures`, cut from the iteration branch, the same way (the old binary has the `narrow-edge` fault):

```sh
GITMEDUSSA_COMMIT=$(git rev-parse --short=8 HEAD) cargo build --release -p gitmedussa --example screenshot-scenes   # through the build slot wrapper
# the binary: target/release/examples/screenshot-scenes
```

Run the pictures (the virtual environment holds Pillow and the Quartz bindings; nothing is installed system-wide):

```sh
python3 tools/demo-repo/make-demo-repo.py <work>/aurora-station
<venv>/bin/python tools/screenshots/capture.py run --binary target/release/examples/screenshot-scenes \
    --repo <work>/aurora-station --out docs/assets/screens [--only NAME ...] [--menu-at X,Y] \
    [--crop NAME=L,T,R,B ...] [--callout N=X,Y ...]
<venv>/bin/python tools/screenshots/capture.py plan       # what would be done; launches nothing
<venv>/bin/python tools/screenshots/capture.py dry-run    # plan, plus the redaction and animation code on made-up images
```

## The shot list

Window sizes are in points (the display is 2x). "Rig" is the example; the commands are in order.
`{merge}`, `{multi}`, `{labelled}`, `{diffc}`, `{head}`, `{stash_parent}`, `{two}`, `{nobranch}` (and `{five}` in the copy of the repository made for `row-menu-submenu`) are commit ids the tool finds in the
demo repository by property (the newest merge, the commit with the most changed files on `main`, a commit with exactly two branches, an ordinary commit with no branch, a commit with branch labels and several changed files, a commit
with a real code hunk, `HEAD`, the commit the newest stash was made on), so a change of the generator
does not break a shot. `{diffc}` is `capture.find_hunk_commit`: one C, Python or JavaScript file changed by
10 to 30 lines, at least 3 added and 2 removed, at least six of them real code (not constants), the most
balanced one; the generator makes about 20 such commits and a test checks the pick.

| Name | Window | State and how it is reached | Used in |
| --- | --- | --- | --- |
| `overview` | 1300 x 880 | Three tabs (`aurora-station`, `aurora-dashboard`, `aurora-gateway`: a settings file with three `tab =` lines), left panel open, the graph with many coloured lanes, labels and avatars, the Uncommitted changes row at the top, nothing selected. No command. | README hero; user guide, the main window |
| `overview-callouts` | 1300 x 880 | The same window with numbered circles drawn after the redaction (`shotlib.annotate`, tested): 1 the tabs, 2 the toolbar and the search box, 3 the left panel (branches, tags), 4 the graph, 5 the details panel (collapsed to its strip on the right while nothing is selected), 6 the status bar. The six positions in `OVERVIEW_CALLOUTS` were read off the first capture; correct them with `--callout N=X,Y` if the window changes. A callout that would touch the redaction box or leave the picture is refused. | User guide, the main window |
| `graph-lanes` | 1280 x 800 | `scroll-row 0`, `left off`, `right off`: both panels collapsed, the top of the history, so the lanes, merges, and the branch and tag labels have the whole width. | README close-up; user guide, the graph |
| `details` | 1280 x 800 | `commit {labelled}`; setting `details.layout = tree`. Commit details of a commit that carries branch labels (`{labelled}`: the commit near the top of the history with the most labels, then the most files, at least three): its row of label chips with the hide and solo icons under the message, the files in a tree, line counts. | README features; user guide, commit details |
| `diff-split` | 1280 x 800 | `commit {diffc}`, `file 0`; settings `diff.mode = split`, `diff.word = on`. Split diff with changed words marked, the graph squeezed beside it. | README features; user guide, the diff |
| `diff-unified` | 1280 x 800 | The same with `diff.mode = unified`. | User guide, the diff |
| `diff-inline` | 1280 x 800 | The same with `diff.mode = inline` (the Inline layout). | User guide, the diff |
| `uncommitted` | 1280 x 800 | `scroll-row 0`, `wip`. The uncommitted row selected: staged, unstaged and untracked lists. | User guide, uncommitted changes |
| `stash-row` | 1280 x 800 | `scroll-row 0`, `row 0`: the newest stash ("On main") selected, with its lane running down to the `main` commit it was made on, both in view. | User guide, stashes |
| `compare` | 1280 x 800 | `scroll-row 0`, `pick 3 9`: row 3 selected as a click does, row 9 Cmd-clicked (Ctrl on Windows) at the point where the window draws it (`LIST_TOP`, `ROW_H`, `ROW_CLICK_X` in `scenes.rs`, checked against the drawn rows by a test). Saved after `state` says `picked=2`. Both rows washed; the details panel reads "Comparing 2 commits" with the two ends and the files. | README, compare two commits; user guide, the graph |
| `hide-and-solo` | 1280 x 800 | `scroll -100000`, `hide docs/protocol-v3 chore/ci-cache` (what the eye of the branches panel does). Saved after `state` says `hidden=2`. Dimmed rows with the closed eye in the left panel, the "2 branches hidden · Show all" row under the filter box, the note in the status bar. The two names are `HIDDEN_BRANCHES` in `capture.py`: two local-only branches whose hiding removes 9 commits, 4 of them in the top 40 rows (the `feature/*` branches have remote twins that keep their commits in the graph). | README, show only the branches you need; user guide, hide and solo |
| `one-column-labels` | 1280 x 800 | `left off`, `commit {diffc}`, `file 0`, `scroll -100000`, `narrow-edge 300`: a diff open beside the one-column graph, its edge dragged out so that the labels column shows the chips. `narrow-edge` is the one command of the rig that takes time (about 0.75 s): it waits 250 ms before its first pointer event and 100 ms after each of the five, so that the window has drawn what the commands before it changed (a real window hit-tests a pointer event against the last frame it drew, and draws only at the display's next tick; the test platform draws at the end of every update, so there the old one-turn command passed). Before 0.6.1 it sent the five events at once and, run right after `scroll-row 0`, pressed on a row of the old frame; `capture.py` paced the drag itself with pointer commands (`narrow_edge_commands`, removed). Saved after `state` says `narrow=true` and `diff=true` (a press that missed the edge and hit a row closes the diff). | User guide, the graph |
| `search` | 1280 x 800 | `search wind`, `search-step 2`: the second match is current (the counter reads "2 of 145", not "0 of 145": no match is current until a step, which is the application's behaviour), its row marked, the other matches lit. The step selects the commit, so its details open on the right. | User guide, search |
| `finder` | 1280 x 800 | `commit {merge}`, `finder`, `type mesh` (0.6.0 typed `mode`, which finds no stash). The branch `feature/lora-mesh` under BRANCHES and the stash "WIP: mesh neighbour table" under STASHES (0.6.1 lists stashes in a group of their own), and the files and commands that match. Saved only if `state` reports `finder_repos=0` (the finder rule above). | User guide, the finder |
| `history-blame` | 1280 x 800 | `history {head} firmware/src/sampling.c blame`, then a wait for `blame=Done`. The File side with blame (a long block pinned at the top of the gutter), the two Detect switches (moved and copied lines), and the list of commits on the left. No "Renamed from" row shows in the picture. | README features; user guide, file history and blame |
| `blame-gutter` | crop of 1280 x 800 | The same state, cropped to the blame gutter (author, age, commit, colour bar, line numbers). The rectangle `BLAME_GUTTER_CROP` is (514, 250, 1000, 677) points, read off the 0.6.0 captures (the gutter's left edge, so that the avatars show, and a bottom edge between the third and fourth colour band: cyan, cyan, blue); correct it with `--crop blame-gutter=L,T,R,B`. The redaction is done on the whole picture first. | README close-up; user guide, blame |
| `graph-lanes-crop` | derived | **Derived still, no capture:** `capture.py derive --out <folder>` crops `graph-lanes.png` to `GRAPH_LANES_CROP` (32, 133, 932, 778 points): the graph and the commit messages, above the status bar, with no side strips, no toolbar and no Author column (at 1036 the crop cut the author names mid-letter); the edges fall between two rows. About 1800 px wide at 2x. | README, the graph |
| `context-menu` | 1280 x 800 | `commit {multi}`, a right button down and up at a point over the first changed file (a guess: 80 points in from the left edge of the right panel, 330 points down). It has to be corrected by looking at the first picture (`--menu-at X,Y`). The menu: File history, File blame, Copy file path. | User guide, the right-click menu |
| `row-menu` | 1280 x 800 | `commit {two}`, `@scroll-to-selected`, `wait 0.6`, `@right-click-selected`. `{two}` is the newest commit of the top 40 that carries exactly two branches (a local branch and its remote twin). The menu is the flat shape: Hide and Solo for each branch, then Show all greyed out. The three `@` steps are run by `capture.run_setup_command`: `@scroll-to-selected` reads `selected_row` from `state` and sends `scroll-row N-3`; `@right-click-selected` reads `message_x` and `row_y` from `state` (the rig reports where the window draws the selected row; `message_x` is in the message column, because a right-click on a label chip, which `row_x` hits, opens that branch's own menu) and sends `mouse move`, `mouse down ... right` and `mouse up ... right` there. The wait after the scroll lets the window draw the new layout before a raw pointer event (a real window hit-tests against the last frame it drew). Saved after `state` says `menu=true` and `menu_items` is the flat shape (Hide and Solo named for each of two branches, then Show all). | User guide, hide and solo |
| `row-menu-submenu` | 1280 x 800 | The same steps on `{five}`, in a COPY of the demo repository (`variant five-branches`: the copy has the same folder name, the demo repository is not changed): a commit near the top that carries five branches, among them a remote branch with a name over 40 characters, which the menu cuts in the middle. Then `@hover-menu-line 1` rests the pointer on the second line and a wait of 0.6 s opens its submenu (it opens when the pointer rests for 200 ms). The offsets `MENU_FIRST_LINE` and `MENU_LINE_H` are worked out from `overlay/menu_view.rs` (28-point lines, 5 points of padding), not yet checked on a capture; the rig's `state` says whether the submenu opened (`menu_submenu=1`), and the shot is saved only if it did. | User guide, hide and solo |
| `row-menu-no-branch` | 1280 x 800 | The same steps on `{nobranch}`, the newest ordinary commit of the top 40 that no branch, tag or `HEAD` points at: Hide and Solo greyed out, "This commit has no branch", Show all greyed out. | User guide, hide and solo |
| `details-no-branch` | 1280 x 800 | `commit {nobranch}`, setting `details.layout = tree`: the details panel with the dimmed eye and viewfinder where the label chips would be. The tooltip is not shown (the pointer rule). | User guide, hide and solo |
| `panels-collapsed` | 1280 x 800 | `commit {merge}`, `left off`, `right off`: both panels reduced to the Branches and Details strips. | User guide, the panels |
| `left-panel` | 1280 x 800 | `commit {merge}`, a click on the filter box at `FILTER_POINT` (90, 125), the middle of the box as the window draws it at the 0.6.0 defaults, `type feat`. The refs filtered. | User guide, the left panel |
| `command-palette` | 1280 x 800 | `commands`: the runnable commands and the greyed-out write commands. | User guide, the command palette |
| `welcome` | 1280 x 800 | No repository, no tab, an EMPTY recent list: a fresh settings folder and no folder argument. No path can show; the first picture is still looked at for any. The status bar has nothing to measure. | User guide, the welcome screen |
| `tab-bar` | crop of 1280 x 800 | Three tabs open, cropped to the title bar and the tab strip, `TAB_BAR_CROP` (0, 0, 560, 76 points). The pointer rule keeps a tab tooltip out of it. | User guide, the tabs |
| `about` | 1280 x 800 | `about`. The card with "Version 0.6.0" (build with `GITMEDUSSA_COMMIT=45fa4897`, above). **Not published: it shows the repository URL, which contains the maintainer's account name.** It is a spare shot: it is left out of a plain run and is made only when named with `--only about`; `capture.py run` refuses to write `about.png` into any folder named `docs/assets/screens`. Its picture is not committed. | none |
| `scroll` (animation) | 1280 x 800 | `commit {merge}`, then 75 steps of `scroll N` with N following a sine (a push and a glide, 15 frames a second, about 5 s). **GUIDE ONLY: never the README, never as proof of speed.** | User guide, the graph, with the caption below |
| `open-commit-diff` (animation) | 1280 x 800 | Select three commits, then `commit {diffc}`, `file 0` (the diff opens), `close-diff`; each state held 0.9 to 2.6 s. | README; user guide, details and diff |
| `panels` (animation) | 1280 x 800 | `mouse move/down/move held.../up` on the left divider (in, out, back), then `left off`, `left on`, `right off`, `right on`. If the drag does not engage, the toggles still make the animation. | User guide, the panels |

**The `scroll` caption is required** wherever the animation is shown (the run also writes it next to the file as
`scroll.caption.txt`, with the commit count the window reports in `state`):

> A scripted scroll through the 588-commit demo repository, captured one frame at a time and played back at 15
> frames per second. It shows the layout while scrolling, not the application's speed.

(588 is the count the window reports for the current demo repository, 590 by `git rev-list --count --all`; the run substitutes the count of the window.
If the caption is ever shortened it must still say that it is scripted, stepped, and not a measure of speed.)

Spare still, made only with `--only history-diff` (`history {head} firmware/src/sampling.c`: the Diff side).
Not made: `history-blame-anim`. The blame fills in by itself over time, and the rig steps rather than records,
so a stepped animation could show the finished blame only; the history screen's lists have no `scroll` command
in the rig. It would not honestly show what the feature does, so it is left out. The user guide's
`diff-too-large` is dropped. Fact base section 10's automatic-refresh animation depends on timing the rig does
not step and is not planned.

## What phase 2 holds the screen for

- Before the screen is needed (no screen, no window): build the example in release (a few minutes, through
  the build slot), run the demo script (2 s), run the tests.
- Calibration, about 10 to 15 minutes: one launch of `overview` and `context-menu`, looking at the pictures,
  fixing the measurement (is the box right?), the right-click point, the finder redactions and the speed of a
  captured frame.
- The run: twenty-six stills at 10 to 20 s each (a launch, the load, the settle, the capture, the quit): 4 to 7
  minutes. Three animations at 75 to 85 captured frames each: 1 to 2 minutes each, if a frame takes under a
  second. The GIF and WebP fitting takes some seconds each, with no window open.
- Estimate: 25 to 35 minutes with the window appearing and disappearing a few dozen times; plan for 50.

Where to leave the pointer: the window is centred on the display, so its rectangle depends on the display. Read the display's size
(`Quartz.CGDisplayBounds`) and work the rectangle out as about `x = (display width - window width) / 2`, `y = (display height - window height) / 2`,
where the window height is the content height plus the 32-point title bar (a 1280 x 800 window is 1280 x 832 in total; the hero is 1300 x 912).
Examples: on a 1512 x 982 point display the 1280 wide window should cover about x 116 to 1396, y 75 to 907 (an estimate from the formula, not measured; on the display below the formula was 4 points off in y, so read `shotlib.window_bounds` of the running rig instead of trusting it); on the 1800 x 1169 point display used on
2026-12-16 the 1280 wide window was measured at x 260 to 1540, y 172 to 1004 and the hero at x 250 to 1550, y 132 to 1044 (the placement rounds to whole points and leaves room for the menu bar). A pointer resting in the middle of the display is
under every one of them (the first run for 0.6.0 could not start for that reason: the tool waited 30 s and failed the picture, as it must). Park it
outside the rectangle, with at least 4 points of margin, on any side: beside the window (left of its left edge or right of its right
edge, whatever the height), above or below it, or on another display. On 2026-12-16 the pointer was parked at (158, 982), left of
both windows, and every picture was made.
On 2026-12-21, on the same 1512 x 982 display, the windows were measured by `shotlib.window_bounds` as x 116 to 1396, y 78 to 910 for the 1280 wide window and x 106 to 1406, y 39 to 951 for the hero: the pointer must be left of x 102, right of x 1410 or below y 955 (a pointer resting in the middle of the display, as it did that day, makes the tool wait 30 s and fail the picture, as it must).

What the maintainer must not do meanwhile: keep the pointer OFF the application window (the pointer rule
above: a tab's tooltip would show a full path outside the box; the tool waits up to 30 s for it to leave and then
fails that picture, but a tooltip that appears between the check and the capture is the operator's to avoid); do not lock the screen or let the display sleep (the run
should hold it awake with `caffeinate -d`); do not switch to another Space or put a program in full screen;
do not cover the window with other windows (a fully covered window is not drawn); do not type or click
while a window is up: every launch takes the keyboard focus, so a key pressed then would go to it. Using
the pointer elsewhere on another display is harmless; the rig sends its events inside the window and does
not move the pointer.

## Values fixed by the first real run

These were read off the first captures on the maintainer's Mac (1512 x 982 points, one display) and are
now the defaults in `capture.py`; none needs an option.

| Value | Setting |
|---|---|
| Hero window | 1300 x 880 points (a centred 1440 wide window covered the pointer's resting place; the rig never moves the pointer, so a window that clears it was used). `--hero-size W,H` changes it. |
| `context-menu` | right click at window point (60, 611) from the right panel's left edge (`RIGHT_CLICK_OFFSET`), the first file row; the pointer then waits 300 points higher (`MENU_ITEM_OFFSET`) so that no file row shows its hover text over the menu. `--menu-at X,Y` overrides. |
| `blame-gutter` crop | (514, 250, 1000, 677) points of the window image (`BLAME_GUTTER_CROP`) |
| `tab-bar` crop | (0, 0, 560, 76) points (`TAB_BAR_CROP`) |
| `overview-callouts` | (1, 600, 55), (2, 905, 103), (3, 150, 250), (4, 700, 395), (5, 1285, 340), (6, 962, 899) |
| Panels | the 0.6.0 defaults are 210 points (left) and 330 points (right); `layout` reports them and the panel animation reads them |
| Panel drag | takes hold 3 points inside the left panel's right edge: the handle is 6 points wide and lies inside the panel |
| `diff-*` | the left panel is hidden (`left off`) for more width; the commit is chosen without mostly re-indented hunks (`reindented_share` at most one half) |
| `scroll` | guide only: WebP only, no GIF |
