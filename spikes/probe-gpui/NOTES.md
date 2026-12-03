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

Mac, release build, window 1440x900 (viewport 1440x864 to 866 across runs: GPUI's window bounds
include the title bar, so about one row fewer than a 900 px content area), scale 2, display 120 Hz
(`refresh_interval_ms` 8.333), low power mode off, display kept awake with `caffeinate -d -u`.
One run per scenario; JSON files are in a scratch directory, not committed. `timed_out` was false
everywhere below and the measured period was covered by frames from 10 to 20 ms after its start to
5 to 7 ms before its end. Not an idle machine: the Slint probe was built and benched in the same
session. The scroll rows were taken when no `probe-slint` process was running (checked before each
run and after the last); start-up and idle come from an earlier pass during which a Slint bench
may have overlapped.

Two interval series are recorded for frame-driven scenarios:

- `frame_ms` (the brief's fields `p50_ms` .. `over_33_ms`): post-present to post-present. Each
  interval is one refresh plus the change in main-thread frame time between two frames, so it has
  jitter: about 20 % of intervals are under 6.3 ms, paired with long ones. Its p95 overstates
  missed refreshes.
- `render_start_ms` (fields `render_start_*`): start of `render()` to start of `render()`, paced
  by the display link. This shows skipped refreshes directly.

| Scenario | first_rows_ms | RSS end MB | peak MB | frames (refresh slots) | frame_ms p50 / p95 / p99 / max | >16.7 | >33 | render-start p50 / p95 / p99 / max | render-start within 1.5 refresh | render-start >33 | main-thread p50 / p95 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| startup | 212 | 124.8 | 124.9 | | | | | | | | |
| idle (30 s) | 180 | 86.5 | 124.8 | | | | | | | | |
| scroll | 212 | 99.9 | 125.7 | 2306 (2401) | 8.32 / 14.80 / 21.23 / 38.14 | 67 | 1 | 8.34 / 11.94 / 18.42 / 32.80 | 95.5 % | 0 | 3.45 / 9.85 |
| scroll (topo, 157 lanes) | 427 | 93.2 | 123.5 | 2354 (2400) | 8.34 / 11.63 / 16.34 / 40.83 | 19 | 1 | 8.34 / 10.71 / 15.54 / 34.06 | 97.5 % | 1 | 6.71 / 9.59 |
| scroll-stream | 254 | 100.5 | 126.4 | 2282 (2400) | 8.34 / 15.38 / 23.32 / 39.04 | 84 | 2 | 8.34 / 13.02 / 19.05 / 33.34 | 94.3 % | 1 | 3.66 / 10.52 |
| diff-scroll | 208 | 101.2 | 129.3 | 2347 (2401) | 8.33 / 13.40 / 18.01 / 31.52 | 35 | 0 | 8.33 / 10.56 / 16.07 / 27.62 | 97.2 % | 0 | 4.00 / 9.53 |
| select-walk (600 steps) | 193 | 101.7 | 128.1 | 599 (631) | 8.34 / 15.43 / 20.72 / 34.99 | 23 | 1 | 8.34 / 13.23 / 16.99 / 31.88 | 93.8 % | 0 | 4.04 / 10.15 |

Times in ms. "Refresh slots" is the measured period divided by the refresh interval.
`diff_open_ms` (read and parse the 20,099-line diff): 2.0 to 2.4 ms. `scroll-stream`: all 100,000
rows delivered 2.6 to 3.0 s after `main` started.

What the numbers say, and what they do not:

- Against the pass marks (preliminary, loaded machine): first rows 180 to 260 ms warm (427 ms for
  the first run after a pause), under the 300 ms mark except that one; idle memory 86.5 MB, under
  100 MB; frames: 93.8 to 97.5 % of render-start intervals within one refresh (with 1.5x
  tolerance), so around the 95 % mark, two scenarios just under it; and 0 to 2 intervals over
  33 ms per 20 s run in `frame_ms` (0 to 1 in the render-start series), so the mark "none over
  33 ms" is missed by one or two frames. Those long frames sit in the middle of the runs (index 245
  to 1534 of about 2,300), not at the start, so they are not warm-up; not explained. The brief's own
  `over_16_7_ms` counter is 0.8 to 3.8 % of frames.
- Frames delivered: 96 to 98 % of refresh slots (2,282 to 2,354 of 2,400).
- The lanes are not the cost. With lane painting switched off (`PROBE_EXPERIMENT=1`), elbow paths
  off (`2`) or every graph row replaced by an empty box (`4`), the post-present distribution was
  about the same (those runs overlapped with Slint benches and used only the post-present series, so
  they are noisy). The 157-lane topo snapshot scrolls like the 42-lane one, because only the
  360 px column is painted.
- Main-thread time per frame (render start to `present()` returned, including any wait for a
  drawable): median 3.5 to 6.7 ms, p95 9.5 to 10.5 ms, so the slow frames are frames whose work
  approaches or exceeds the 8.3 ms budget at 120 Hz. Where that time goes (layout of the row
  `div`s, text, the side panels, Metal) was not profiled.
- Memory: about 125 MB resident shortly after start, 86.5 MB after 30 s idle, 93 to 102 MB at the
  end of the scrolling runs; peak 124 to 129 MB. Not investigated (Metal and run-time shader
  compilation are plausible contributors).
- `scroll-stream` first rows: 254 ms here, 727 ms and 290 ms in two earlier passes. There the
  first rows come through the stream channel and a foreground task after a first frame with zero
  rows; the variance was not investigated.
- Earlier passes taken while the Slint probe was benchmarking at the same time looked worse
  (post-present p95 14 to 16 ms). In one, the first scroll recorded frames for only 8.5 of its 20 s:
  GPUI drew nothing while the window was not visible. That is why the JSON reports
  `measured_period_ms`, `first_frame_after_start_ms` and `last_frame_before_end_ms`. Another run
  hit the watchdog for the same reason and was rerun.

Screenshots taken during a topo scroll bench, 2 s apart, show different rows and the status line
at 113 and 114 fps, so frames were really rendered at new positions.

## Worst friction points

1. Building blocks a real client needs are missing from `gpui` itself: no text input, no menu or
   popup, no scrollbar, no tooltip, no code/diff view. The examples and Zed's own `ui`/`editor`
   crates show how, but taking Zed's crates means taking Zed's theme, settings and project stack.
2. Frame pacing at 120 Hz is borderline: about 94 to 97.5 % of frames on the next refresh and one
   or two frames over 33 ms per 20 s run, with main-thread frame times whose p95 (about 10 ms)
   exceeds the 8.3 ms budget. Not caused by the lane drawing; not profiled further. Needs the proper
   measurement on an idle machine.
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
  stripping fails on this machine as in the smoke test): 15,000,280 bytes (14.3 MiB, final build), of which the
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

## Windows and CI rounds

### 2026-12-01, round 1: pull request #12, run 46561601325

Failed: nothing. No fix was needed; all three jobs (`probe-gpui-macos-arm64`, `probe-gpui-windows-x64`,
`probe-gpui-windows-arm64`) were green on the first run of the workflow, which was also the first time any
of this code was built on Windows. Every step passed on all three platforms: `cargo build --release
--locked`, `cargo test --locked` (debug profile), collecting the binary, the Windows import check
(`spikes/tools/check_imports.py`: no VCRUNTIME/MSVCP/MSVCR import, no UCRT import at all) and the
artifact upload. No compiler warnings from the probe's own code were found in the Windows logs.

- The Windows-only code compiled and linked on both x64 and ARM64: `src/platform.rs` (the
  `DwmSetWindowAttribute` call through `raw-window-handle`, which the Mac could not check) and the
  `raw-window-handle` dependency. Compiled is all that is known: the dark title bar has still never
  been seen on a Windows desktop (the earlier "done, not verified" stands), and `probe-gpui.exe` has not
  been run on Windows at all (no window opened, no GPU, no bench).
- The headless tests passed on Windows x64 and ARM64 as on the Mac: `tests/drag_drop.rs` (1 test, 0.10 to
  0.12 s) and `tests/interactions.rs` (9 tests, 0.51 s), plus one test in `src/lib.rs`. So GPUI's
  `TestPlatform` does work on Windows hosted runners, as expected but not previously shown.
- Imports of the Windows exe (x64 and ARM64): KERNEL32, USER32, advapi32, bcryptprimitives, combase,
  comctl32, d3d11, dcomp, dwmapi, dwrite, dxgi, gdi32, icuuc, imm32, kernel32, ntdll, ole32, oleaut32,
  psapi, shell32, uiautomationcore, userenv, winmm and the api-ms-win-core/shcore forwarders. Direct3D 11
  (`d3d11`, `dxgi`, `dcomp`) is what the exe asks Windows for, so it needs a Direct3D 11 device at start;
  whether it starts in the Parallels ARM VM is untested.
- Job times (shared runners): 9.3 min (Windows ARM64), 9.4 min (macOS), 9.9 min (Windows x64). Of that,
  the release build took 5.9, 6.4 and 6.1 min and the debug `cargo test` (a second compile of GPUI with
  `test-support`) took 2.8, 2.6 and 2.7 min.

### Binary sizes from the CI artifacts (release, `--locked`, static C runtime on Windows)

| Platform | Bytes | KiB | Artifact (zip) |
|---|---|---|---|
| Windows x64 `probe-gpui.exe` | 15,915,008 | 15,542 | `probe-gpui-windows-x64`, 6,380,468 bytes |
| Windows ARM64 `probe-gpui.exe` | 13,937,664 | 13,611 | `probe-gpui-windows-arm64`, 6,082,143 bytes |
| macOS arm64 `probe-gpui` (CI) | 14,662,880 | 14,319 | `probe-gpui-macos-arm64`, 5,763,127 bytes |

The Mac local build was 15,000,280 bytes (see "Sizes and build times"); the CI Mac binary is 337,400
bytes smaller. The cause was not investigated (the CI runner has a different macOS and, possibly,
different tools from this Mac, for example Xcode).

## Measurement harness alignment, 2026-12-01

The preliminary numbers above were taken by this builder and the Slint builder at different
timestamp points, with different summaries, in-process memory only and in-`main` start-up, while
the other probe was compiling. They are not comparable and are superseded by the harness in
`spikes/measure/` (protocol and definitions: `spikes/measure/README.md`). Changes to this probe,
all in `src/bench.rs`, `src/main.rs` and `src/app.rs`; nothing that is drawn changed (except the
new `--trivial-rows` mode, which is off by default):

- **`frame_ms`** (raw array of intervals) is written for every frame-timed scenario, as before.
  Where the timestamp is taken, exactly: inside `render()` the probe registers a `cx.defer`
  callback; GPUI runs it when the update that wraps drawing and presenting ends, that is after
  `Window::present()` returned (macOS: Metal command buffer committed and drawable scheduled;
  Windows: DXGI `Present` called). The interval is between two such timestamps. Unchanged.
  The existing extra series stay: `render_start_ms` (start of one `render()` to the start of the
  next) and the `cpu_frame_*` fields.
- **`--launch-epoch-ms <n>`**: the launcher passes the Unix wall-clock time in milliseconds at which
  it started the process. The probe records the wall clock in the same `cx.defer` callback that
  stamps `first_rows_ms` (`first_rows_epoch_ms`), and `first_rows_since_launch_ms` is that minus
  `launch_epoch_ms`. The in-`main` figure `first_rows_ms` is unchanged; the difference between the
  two is the time the operating system spent loading the program.
- **`--trivial-rows`**: `render_graph_rows` returns, for every visible row, a `div` of the row
  height holding the text "Trivial row" and an empty absolutely positioned canvas that only carries
  the first-rows timing hook. Nothing is read from probe-core for these rows (`Rows::fill` is not
  called). The flag is recorded as `trivial_rows`. Selection, details panel, diff and the rest are
  unchanged.
- **`refresh_hz`** from `Window::refresh_interval()` (null where GPUI cannot say), with
  `refresh_hz_source`; **`frames_expected`** = `seconds x refresh_hz` (600 for `select-walk`);
  **`measured_seconds`** (wall time between the first and the last measured frame).
- **Coverage** (to detect a covered, minimised or locked-screen run): `frames_window_inactive`,
  `frames_window_not_visible`, `window_visible_at_end` and `coverage_problem` (true when the
  watchdog fired, a measured frame had `is_visible() == false`, or the window was not visible at the
  end). GPUI stops drawing entirely while the window is occluded, so a covered window shows up as
  few frames (the harness discards runs below 80 % of `frames_expected`) or the watchdog.
- **Definitions checked and equal to Slint's now**: `scroll-stream` (first 1,000 rows announced at
  once, the other 99 batches every 10 ms starting 10 ms after scrolling starts, row counts only,
  rows read lazily from the snapshot) and `select-walk` (no settle wait, 600 frames, one selection
  step per frame, 599 intervals) needed no change here.
- **How the window is activated at launch**: `cx.activate(true)` once the window is open (no
  `osascript`, no System Events). `bench_frame` records `window.is_window_active()` per measured
  frame. Whether it is frontmost is also checked from outside by the Mac script (`lsappinfo`).
- Tests: `cargo test --locked` unchanged and passing (11 tests).

### 2026-12-01, harness round: the Windows measurement kit on hosted runners

Pull request #12 was merged at 03:02 UTC before this work was pushed, so the pull-request workflows
did not run on the harness commits; they were started by hand (`workflow_dispatch`) on the branch:
run 46570138249 (this probe: build, `cargo test`, import check on macOS arm64, Windows x64 and
Windows ARM64) was green. The new bundle workflow (`spike-bundle.yml`, run 46571906910) builds the
probe for both Windows architectures from the probe's own folder (so `.cargo/config.toml`, the static C
runtime, applies) and runs `measure-windows.ps1 -Quick` under Windows PowerShell 5.1 on the hosted
runners. **Result: `probe-gpui.exe` opens a window and runs every bench scenario there**, on Windows
Server 2025 x64 and Windows 11 ARM64 (hosted virtual machines, 1024x768, no physical GPU; presumably
through Direct3D software rendering, not verified). It reported `refresh_hz` 64 and its frame
intervals sit at about 15.8 ms. Memory was read from outside with `Get-Process` (private bytes about
43 to 47 MB at idle), and the two-sample path of the long run worked (run shortened to 40 s). These
are smoke-test numbers from shared virtual machines, not results.
