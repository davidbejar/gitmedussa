# probe-gpui friction log

Plain facts, kept as the work went. Machine: Apple M1 Pro, 16 GB, macOS 27, Rust 1.100.1, Xcode
command-line tools only. The Slint probe was being built in the same checkout at the same time, so
every timing here may have been taken under load from the other build.

How to run:

```sh
probe-gpui --snapshot probe-100k-date.snap --diff probe-20k.diff [--bench <scenario>] [--out <json>] [--seconds N]
```

`PROBE_DEBUG=1` prints a few start-up timestamps and the bench phases to stderr;
`PROBE_LIST_FONTS=1` prints whether Inter and JetBrains Mono were registered;
`PROBE_START=select|menu|submenu|drop|diff` opens that state at start (for screenshots, since this
session had no pointer input); `PROBE_EXPERIMENT=1|2|4` switches off lanes, elbows or the whole row
content (profiling only).

## Toolkit

- GPUI from git, `zed-industries/zed` at `7ac54b354902618be46dccf90c06edffdf0b87dd` (the smoke
  test's pin, unchanged), crates `gpui` (default features) and `gpui_platform` (`font-kit`; on
  macOS also `runtime_shaders`, because there is no `metal` compiler here). `[patch.crates-io]` for
  `async-task` and `calloop` copied from the smoke crate (from Zed's workspace).
- `Cargo.lock` was seeded from `spikes/smoke-gpui/Cargo.lock` so that the crates.io versions are
  the ones already known to build; cargo then only added the probe's own dependencies.
- `gpui` with `test-support` is a dev-dependency only. `cargo tree -e features --edges normal`
  shows no `test-support` in the release graph.
- No other Zed crate and no third-party GPUI component library is used (see "What was used" for
  why not).
- Renderer: Metal on macOS, DirectX 11 on Windows, by platform. GPUI has no API that reports it:
  `Window::gpu_specs()` is documented as "Currently returns None on Mac and Windows". The bench
  JSON therefore says the renderer is assumed.

### Direct dependencies and licences

| Crate | Version | Licence |
|---|---|---|
| `gpui` (git, Zed 7ac54b35) | 0.2.2 | Apache-2.0 |
| `gpui_platform` (git, Zed 7ac54b35) | 0.1.0 | Apache-2.0 |
| `probe-core` (path) | 0.1.0 | GPL-3.0-only |
| `memory-stats` | 1.2.0 | MIT OR Apache-2.0 |
| `futures` | 0.3.34 | MIT OR Apache-2.0 |
| `unicode-segmentation` | 1.13.3 | MIT OR Apache-2.0 |
| `raw-window-handle` (Windows only) | 0.6.2 | MIT OR Apache-2.0 OR Zlib |
| Fonts: Inter 4.1, JetBrains Mono 2.304 (embedded) | | SIL OFL 1.1 (texts in `fonts/`) |

`src/text_input.rs` is adapted from GPUI's `examples/input.rs` (Apache-2.0; licence text in
`src/text_input-LICENSE-APACHE`). All of these are
GPL-3.0 compatible. The transitive graph was not audited licence by licence.

## Build-and-fix rounds

1. Skeleton (empty `main`), first release build: 1 min 30 s (registry and Zed git checkout already
   in the cargo cache from the smoke test; the other probe may have been building).
2. Step 1: `unicode_segmentation` not a direct dependency (the input code copied from GPUI's
   example uses it). Added it (already in the graph). 1 minute.
3. Step 1 at run time: panic `InvalidKeystrokeError { keystroke: "secondary-a" }`. I had assumed a
   platform-neutral `secondary-` modifier in keystroke strings; this version's parser has none.
   Fixed with `cmd-` on macOS and `ctrl-` elsewhere via `cfg`; then a borrow error from
   `&format!(..)` passed to `KeyBinding::new`, replaced with literals. 5 minutes.
4. Steps 2 to 5 (graph, lanes, selection, context menu) written in one go: 3 compile errors.
   A closure returning `cx.listener(..)` failed with lifetime errors (the listener's opaque type
   captures the `Context` borrow under edition 2021 rules; inlining two `cx.listener` calls fixed
   it); `flex_shrink()` takes an `f32` argument (Tailwind-style names are not consistent: `flex_1()`
   has none). 10 minutes.
5. Layout: the subject column had 4 px. The brief's fixed widths (left 220, right 340) leave 880 px
   for the centre, and chips + 360 px graph + author + date + SHA filled it. Narrowed the fixed
   columns (chips 150, author 108, date 90, SHA 66); the subject now gets about 110 px at
   1440 px. Not a toolkit problem.
6. Drag and drop: the test passed on the first implementation (see the test section).
7. Steps 7 to 9 (file drop, diff, bench): 2 borrow-checker errors (`Rows::get` borrows the view
   while building elements; the bench reads its own state while mutating it) and one deprecation
   (`on_scroll_wheel` is now `on_scroll`). 5 minutes.
8. A new headless test found a real bug: hovering a Reset submenu entry ran the "close submenu on
   hover" handler meant for top-level entries, so a click on Soft/Mixed/Hard fell through to the
   backdrop. Fixed with a flag. 15 minutes including the diagnosis (the first guess, a hover
   timing problem in the harness, was wrong).
9. Bench at first never finished on its own: see "Rendering stops when the window is not visible".

Total: 9 rounds, none of them long. Nothing needed a workaround inside GPUI.

## Documentation gaps and source reading

- The README tells external apps to use `version = "*"`, but crates.io has only the old `gpui`
  0.2.2 and no `gpui_platform` (already in `spikes/NOTES.md`).
- There is no API reference beyond rustdoc comments, and no guide for lists, menus, drag and drop
  or testing. Everything was learned from the source and the examples in the cargo checkout:
  `examples/uniform_list.rs`, `drag_drop.rs`, `popover.rs`, `testing.rs`, `input.rs`,
  `painting.rs`; `src/elements/{div,uniform_list,canvas,anchored,deferred}.rs`, `src/window.rs`
  (frame loop, `on_next_frame`, `present`), `src/app/test_context.rs`, `src/path_builder.rs`,
  `gpui_macos/src/window.rs` (occlusion), `gpui_windows/src/util.rs` (title bar). The rustdoc
  comments in the source are good; the examples are small and current.
- Missing pieces I expected to exist and did not:
  - a text input element (only the 912-line example; Zed's own inputs sit on its `editor` crate);
  - a context menu / popup menu element (Zed's is in its GPL `ui` crate, which needs Zed's theme and
    settings globals); the probe builds menus from `deferred(anchored())` and divs;
  - a `secondary-` key modifier (see round 3);
  - a way to ask which renderer or GPU is in use.
- APIs that did not behave as I assumed:
  - `on_mouse_down_out` cannot close a menu that has a submenu positioned outside the parent's
    bounds (the submenu click is "outside"). A full-window transparent backdrop under the menu
    (a `deferred` layer with `occlude()`) was used instead.
  - `Window::window_handle()` (inherent, `AnyWindowHandle`) clashes in name with
    `raw_window_handle::HasWindowHandle::window_handle`; fully qualified calls are needed.

## What was used

| Need | Used | Notes |
|---|---|---|
| Graph list | `uniform_list` with a `UniformListScrollHandle` | Renders only visible rows; rows are `div`s; `Rows::fill` once per frame for the visible range. Programmatic scroll via `ScrollHandle::set_offset` (negative y). |
| Lanes | one `canvas` per row | Straight segments as `paint_quad` rectangles, elbows as quadratic `PathBuilder` strokes batched into one path per colour per row, culled to the graph column and clipped with `with_content_mask`. Nodes (avatars, merge dots) are absolutely positioned `div`s. |
| Text | `div` children with `SharedString` | Subjects, names, initials and chip names are `&'static str` from the snapshot (`into_static()`), so `SharedString::new_static` copies nothing; dates and short SHAs are copied (small). |
| Context menu | custom: `deferred(anchored().position(..))` + `div`s | Submenu is an absolutely positioned child opened on hover. Closed by a backdrop layer, Escape or a choice. |
| Drag and drop (rows) | `on_drag` / `drag_over::<RowDrag>` / `on_drop::<RowDrag>` | Built-in and typed; the drag preview is a small view (a chip). Drop position from `window.mouse_position()`. Escape calls `cx.stop_active_drag`. |
| Divider | `on_drag(DividerDrag)` + `on_drag_move::<DividerDrag>` on the graph pane | Same mechanism; the drag preview is `EmptyView`. |
| OS file drop | `on_drop::<ExternalPaths>` on the root, `drag_over::<ExternalPaths>` for the outline | |
| Text input | adapted `examples/input.rs` | IME-aware (`EntityInputHandler`), selection, clipboard, emits an event on change. |
| Diff view | `uniform_list` of `div` rows, custom horizontal scrolling | See below. |
| Icons | `svg()` with an in-binary `AssetSource` | Stroke icons copied from the mockup. |

Why not Zed's `editor` for the diff: `crates/editor/Cargo.toml` has 70 direct dependencies, 39 of
them Zed crates (`project`, `workspace`, `language`, `lsp`, `client`, `rpc`, `db`, `dap`,
`settings`, `theme`, `multi_buffer`, `git`, `text`, `rope`, `sum_tree`, `ui`, `telemetry`, ...),
and needs their globals initialised (settings store, theme,
language registry). It would turn the probe into a copy of Zed's start-up and is GPL-3.0-or-later
(compatible, but large). Not attempted; this is a judgement from reading its manifest, not a
measured build. A real gitMedussa would either write its own diff view (as here) or take on Zed's
editor stack wholesale.

Diff view: each line is a row of two right-aligned gutters, a +/− mark and the text, tinted per
kind (colours from `Diff.dc.html`), file and hunk headers styled distinctly. Horizontal scrolling
is done by the probe: a horizontal wheel (or Shift+wheel) moves an offset, and each visible line
shapes only the characters that can be on screen (monospace, so the slice is computed from the
advance of `m`). The 10,000-character JSON lines are never shaped whole. Wrapping is not offered.

What a real application would have to build itself with GPUI alone: text input (or adopt Zed's
editor), menus and submenus with keyboard navigation, tooltips, a diff/code view with selection and
copy, scrollbars (the probe has none: `uniform_list` scrolls but draws no bar), a split-pane
divider, focus rings and theming. Zed's `ui` crate has most of these but depends on Zed's theme and
settings.

## Features

| Step | Status | Verified how |
|---|---|---|
| 1. Window 1440x900, dark, resizable, Inter and JetBrains Mono embedded | done | screenshot; `PROBE_LIST_FONTS=1` prints `Inter: true, JetBrains Mono: true` |
| Toolbar with hover states | done | screenshot (hover not captured) |
| 2. Left panel: filter input + all local branches, live filtering | done | screenshot; headless test types into the filter |
| 3. Graph: virtualised list of all rows, chips (2 + "+N"), lanes, avatars, merge dots, subject, author, date, SHA | done | screenshots at 100,000 rows |
| Draggable divider graph/subject | done | headless test (drag 100 px left, column 100 px narrower) |
| Hover, click select, Up/Down/PageUp/PageDown/Home/End keeping the selection visible | done | headless test (click, keys, End scrolls row 199 into view) |
| 4. Right panel details + "Open diff" | done | screenshot (`PROBE_START=select`) |
| 5. Context menu with Reset submenu, records choice in the status line | done | headless test (right click, hover submenu, click Hard); screenshot of the menu (taken with `PROBE_START=submenu`). The submenu did not show in that screenshot, most likely because the real pointer was over another entry, whose hover closes it; seen only in the headless test |
| 6. Drag a row onto a row, drop menu, Escape cancels | done | test-first headless test + tests choosing "Merge" and pressing Escape mid-drag; screenshot of the drop menu (`PROBE_START=drop`) |
| 7. OS file drop shows the path | done | headless test feeds `FileDropEvent::Entered/Pending/Submit`; a real drag from Finder was not tried (no pointer input from this session) |
| 8. Diff view (D / Open diff, Escape back) | done | headless test (open/close); screenshot (`PROBE_START=diff`); horizontal scrolling never exercised by hand |
| 9. Status line: last action, row count, fps | done | fps is the number of frames drawn in the last second, "idle" when GPUI draws nothing |
| Bench mode, all scenarios | done | every scenario run on the Mac, see bench section |
| Windows dark title bar | done, not verified | `DwmSetWindowAttribute(DWMWA_USE_IMMERSIVE_DARK_MODE)` on the HWND after the window opens; GPUI itself only follows the system theme and resets the attribute when the system theme changes |
| Windows builds | CI written, unverified | `cargo check --target x86_64-pc-windows-msvc` fails on this Mac in GPUI's own build script, so the Windows code was never compiled here |

## The test-first behaviour

`tests/drag_drop.rs`. It builds a 30-commit snapshot in memory (`Snapshot::from_records`, so CI
needs no fixture), opens the real `ProbeView` in a `TestAppContext` window, finds rows 2 and 5 by
debug selector, and simulates: mouse down on row 2, move 6 px (past GPUI's 2 px drag threshold),
move to row 5, mouse up. It asserts the drop menu is open with source 2 and target 5, labelled by
their branch chips, and that nothing was recorded; then it sends the `escape` keystroke and asserts
the menu is closed and still nothing was recorded.

- Failing first: committed with a stubbed `drop_menu_rows()` (commit f63b0e9); it compiled and
  failed on `assertion left == right failed: drop menu opens with source A and target B, left:
  None, right: Some((2, 5))`.
- Then passing with the implementation (commit 279a71b), unchanged test.
- Time: the test itself runs in 0.06 to 0.09 s. The first `cargo test` build (debug GPUI with
  `test-support`) took 37 s; rebuilds about 4 s.
- What the harness does: `gpui::test` + `TestAppContext::add_window_view` run GPUI's headless
  `TestPlatform`. The real element tree, layout, hit-testing, hover, drag-threshold logic, drop
  dispatch, key-binding resolution and actions all run. `simulate_mouse_down/move/up`,
  `simulate_click`, `simulate_keystrokes` and `simulate_input` feed platform-level input events.
  `debug_bounds("row-2")` returns the laid-out bounds of an element tagged with
  `debug_selector`, so the test clicks where the row really is.
- What it does not cover: real OS input (AppKit/Win32 event translation), real rendering (no
  Metal/DirectX; the text system is a test one), the drag preview's appearance, the OS file drop.
  Debug selectors exist only with debug assertions, so the tests must run in the debug profile.
- Headless: yes, no window server needed (`TestPlatform`). On Windows and in CI: should work, since
  `TestPlatform` is platform-independent, but not yet run there (the workflow runs `cargo test` on
  all three platforms).
- Beyond the brief: `tests/interactions.rs` (9 tests, written after the code, not test-first)
  covers click and keyboard selection, the context menu and submenu, Escape on the menu and during
  a drag, the drop-menu choice, filter typing, opening/closing the diff, the divider drag and an OS
  file drop (`FileDropEvent` implements `InputEvent`, so the harness can inject it). One of them found the
  submenu bug in round 8.

Practicality: good. Writing the test took about 10 minutes; the harness API (`simulate_*`,
`debug_bounds`, `read_with`) is small and was found in `test_context.rs` and
`examples/testing.rs`. The one trap is that `debug_selector` is a no-op in release builds.

## Rendering stops when the window is not visible

During the first bench runs the Mac's screen was locked. GPUI drew the first frame (the window is
presented once when created) and then nothing: `cx.notify()` and `request_animation_frame()` did
not produce frames, because `gpui_macos` stops the window's display link whenever AppKit reports
the window as not visible (`occlusionState` without `Visible`: covered, minimised, other Space,
screen locked or display asleep). `window.is_visible()` returned false. The bench therefore has a
wall-clock watchdog (scenario length + 60 s) that writes the result with `"timed_out": true`.
Bench numbers below were only taken with the window visible.

Separately, GPUI caps an *inactive* (unfocused) window at about 30 fps by default
(`WindowOptions::inactive_frame_interval`). A window started from a shell is not necessarily the
active one, so bench mode sets it to `None`; the JSON records this and `window_active_at_end`.

## Bench mode

Exactly what is measured:

- `first_rows_ms`: from the first statement of `main` to a `cx.defer` callback registered by the
  first row's lane canvas while painting. GPUI runs deferred callbacks when the update that wraps
  `draw()` and `present()` ends, i.e. after `present()` returned (on macOS: the Metal command
  buffer is committed and the drawable scheduled for presentation). It is not the moment the
  pixels reached the screen; that would be up to one refresh later. `first_rows_paint_ms` is when
  that canvas painted. (Believed from reading `window.rs` and `app.rs`; not instrumented inside
  GPUI.)
- Frame intervals: in scrolling scenarios every `render()` sets the scroll offset from elapsed time
  (6,000 px/s, wrapping to the top at the end), registers a `cx.defer` that records a timestamp
  after that frame's `present()`, and calls `window.request_animation_frame()`. Intervals are
  between consecutive such timestamps. Frames are paced by GPUI's display link (CADisplayLink on
  macOS 14+), so the floor is the display refresh (8.3 ms at 120 Hz).
- `scroll-stream`: the list starts at 0 rows. A background thread sends the first batch of 1,000
  at once (so first rows exist and can be timed), then waits; when scrolling starts it sends the
  rest, 1,000 more every 10 ms, through a `futures` channel to a foreground task that updates the
  row count and notifies. The thread delivers row counts, not row data: rows are still read from
  the snapshot with `Rows::fill`. My reading of the brief; with delivery starting at launch, all
  100 batches would arrive during the 1 s wait before scrolling.
- `diff-scroll`: the diff is opened (read and parsed) right after first rows, during the 1 s wait;
  `diff_open_ms` is that time.
- `select-walk`: starts right after first rows (no 1 s wait, as written in the brief); 600 frames,
  selection +1 each, scrolled into view with `ScrollStrategy::Nearest`, right panel re-rendered.
- Memory: `rss_bytes_at_end` from `memory-stats` (physical); `peak_rss_bytes` from `getrusage`
  (macOS) or `K32GetProcessMemoryInfo` (Windows), as probe-core does.

Start-up breakdown (one `PROBE_DEBUG` run, screen locked, so indicative): snapshot loaded by
about 7 ms; GPUI application launched at 73 ms; fonts registered by 75 ms; `open_window` returned
at 184 to 219 ms (Metal device and pipeline creation; with `runtime_shaders` this includes compiling
the shaders at run time, which a build with Xcode's `metal` compiler would not do; not measured
separately); first rows presented at 195 to 231 ms.

### Preliminary numbers

Mac, release build, date-order snapshot unless marked topo, window 1440x900 (viewport 1440x864 to 866
across runs: GPUI's window bounds include the title bar), scale 2, display 120 Hz (`refresh_interval_ms`
8.333), low power mode off, display kept awake with `caffeinate -d -u`. Each scenario ran once
(results in a scratch directory, not committed). Not idle machine: the Slint probe was being built
and benched in the same session; this pass was started when no `probe-slint` process was running,
but one may have started during it. `timed_out` was false and the measured period was fully
covered by frames in every row below (first frame 10 to 20 ms after the start, last frame 5 to
7 ms before the end).

| Scenario | first_rows_ms | RSS at end (MB) | peak RSS (MB) | frames | p50 | p95 | p99 | max | >16.7 | >33 | within 10.4 ms | main-thread p50 / p95 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| startup | 212 | 124.8 | 124.9 | | | | | | | | | |
| idle (30 s) | 180 | 86.5 | 124.8 | | | | | | | | | |
| scroll | 258 | 94.1 | 124.1 | 2245 | 8.36 | 15.93 | 24.27 | 40.06 | 96 | 3 | 75.5 % | 4.67 / 11.66 |
| scroll (topo, 157 lanes) | 260 | 93.7 | 123.7 | 2270 | 8.34 | 15.59 | 22.73 | 55.30 | 85 | 3 | 78.5 % | 3.96 / 11.09 |
| scroll-stream | 727 | 97.3 | 123.7 | 2295 | 8.34 | 14.89 | 20.52 | 44.34 | 66 | 2 | 77.2 % | 4.43 / 10.73 |
| diff-scroll | 213 | 100.8 | 128.8 | 2324 | 8.30 | 14.30 | 21.54 | 46.46 | 60 | 2 | 79.0 % | 4.18 / 9.95 |
| select-walk (600 steps) | 194 | 109.7 | 127.5 | 599 | 8.34 | 14.78 | 21.71 | 41.53 | 17 | 1 | 85.1 % | 4.42 / 10.34 |

Frame columns in ms. "within 10.4 ms" is the share of intervals within 1.25 refreshes (on time
with jitter). `diff_open_ms` (read + parse of the 20,099-line diff): 2.4 ms. `scroll-stream`: all
100,000 rows delivered 3.0 s after `main` started.

What the numbers say, and what they do not:

- The median frame is one refresh (8.3 ms) everywhere, and almost nothing exceeds 33 ms (1 to 3
  frames in 20 s). But only 75 to 85 % of intervals are on time: the rest are mostly two refreshes
  (12 to 17 ms). At 120 Hz that is well short of the pass mark "95 % of scroll frames within one
  screen refresh".
- The lanes are not the cause. With lane painting switched off (`PROBE_EXPERIMENT=1`) or elbow
  paths off (`2`) the distribution was the same (78 %, 75 %), and with every graph row replaced by an
  empty box (`4`) still 81 % (those runs overlapped with the Slint probe's benches, so they are
  noisy). The 157-lane topo snapshot scrolls like the 42-lane one, because only the 360 px column is
  painted. So the late frames come from the rest of the frame (left and right panels, layout,
  text, GPUI's frame loop and Metal presentation) or from the machine; I did not find which.
  The main-thread time per frame (render start to `present()` returned, including any wait for a
  drawable) has a median of 4 to 5 ms but a p95 of 10 to 12 ms.
- Memory: about 125 MB resident shortly after start, falling to 87 MB after 30 s idle; 94 to
  110 MB at the end of the scrolling runs. Peak 124 to 129 MB. Not investigated (Metal and
  run-time shader compilation are plausible contributors).
- `first_rows_ms` 180 to 260 ms, except `scroll-stream` (727 ms here, 290 ms in an earlier pass):
  there the first rows arrive through the stream channel and a foreground task, after a first frame
  with zero rows; the variance was not investigated.
- An earlier pass taken while the Slint probe was benchmarking at the same time gave the same
  picture (p95 14 to 16 ms, 78 to 86 % on time). In an even earlier one the first scroll (topo)
  recorded frames for only 8.5 of its 20 s: GPUI drew nothing while the window was not visible.
  That is why the JSON now reports `measured_period_ms`, `first_frame_after_start_ms` and
  `last_frame_before_end_ms`. One later `scroll` run hit the watchdog (`timed_out: true`, 367
  frames) for the same reason and was rerun.

Screenshots taken during a topo scroll bench, 2 s apart, show different rows and the status line
at 113 and 114 fps, so frames were really rendered at new positions.

## Worst friction points

1. Building blocks a real client needs are missing from `gpui` itself: no text input, no menu or
   popup, no scrollbar, no tooltip, no code/diff view. The examples and Zed's own `ui`/`editor`
   crates show how, but taking Zed's crates means taking Zed's theme, settings and project stack.
2. Frame pacing at 120 Hz: only 75 to 85 % of scroll frames arrived on the next refresh, and the
   cause was not in the probe's own drawing (see the bench section). This needs a proper
   measurement on an idle machine before it counts against GPUI.
3. No documentation beyond source comments and examples, and the crates.io release is stale, so
   every API question meant reading GPUI's source. The source is readable and the examples are
   current, which made this workable.

Rendering stopping while the window is covered or the screen is locked is reasonable behaviour for
an application, but it means benches need a visible window and a watchdog.

## Sizes and build times

- Clean release build (`cargo clean` then `cargo build --release --locked`, registry and git
  caches warm, no other rustc running at the start): 53.7 s wall, 371 s CPU.
- Incremental release build after touching `src/app.rs`: 3.9 s; after touching `src/main.rs`: 1.3 s.
- First debug test build (`cargo test`, GPUI with `test-support`): 37 s.
- Release binary (macOS arm64, not stripped of symbols beyond Cargo's default; `rust-objcopy`
  stripping fails on this machine as in the smoke test): 15,006,808 bytes (14.3 MiB), of which the
  six embedded font files are 2,216,872 bytes.
- `Cargo.lock`: 630 packages (all platforms, including dev-dependencies). Crates actually compiled
  for the release binary (`cargo tree -e normal,build`, deduplicated): 298 for
  aarch64-apple-darwin, 261 for x86_64-pc-windows-msvc.

## Text rendering and look

From window screenshots (`screencapture -l`, Retina, scale 2): Inter and JetBrains Mono render
crisply with greyscale antialiasing; weights (medium chips, semibold headers, bold initials) come
out as intended; ellipsis truncation of subjects, names and chips works; avatar initials are
centred. Lane strokes and the quadratic elbows are smooth; the 2 px vertical lanes drawn as quads
are sharp. The diff view's tinted lines and gutters match the mockup's colours. Close to the
mockup overall; missing compared with it: tabs, the branch/search area of the toolbar, scrollbars,
section folding in the left panel, the row "wash" tint.

## Windows

- Not built or run on Windows by me. `cargo check --target x86_64-pc-windows-msvc` stops in GPUI's
  own build script on macOS (it compiles Windows resources/shaders), so the first compile of the
  Windows-only code (`src/platform.rs`, the `raw-window-handle` dependency) will be in CI.
- `.github/workflows/spike-probe-gpui.yml`: release build `--locked`, `cargo test` (debug), import
  check with `spikes/tools/check_imports.py`, artifacts `probe-gpui-<platform>`. Mirrors
  `spike-smoke.yml`; it can only run once a pull request exists, so it is unverified.
- Title bar: forced dark with `DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE = 20, TRUE)`
  after the window opens (HWND from `raw_window_handle`). GPUI already does the same, but only
  when Windows is in dark mode, and it will set it back if the system theme changes while the probe
  runs. A custom-drawn title bar (`TitlebarOptions::appears_transparent`) would need the caption
  buttons drawn by the app (Zed has a `platform_title_bar` crate for that); not attempted.
