# probe-slint: friction log

Throwaway probe of the Slint toolkit for gitMedussa (see `spikes/probe-core` and the probe brief).
Plain facts, written as the work went. Machine: Apple M1 Pro, 16 GB, macOS 27, Rust 1.100.1,
only the Xcode command-line tools. Another probe was built on the same machine at the same
time: load averages of 15 to 80 were seen during builds and runs, so every timing here was taken
under that load unless stated otherwise.

**The screen was locked from about 08:33 to 08:54** (`CGSSessionScreenIsLocked = Yes` from
`ioreg`). Steps 5 to 9 were built during that time and checked on screen after 08:54. While
locked, femtovg (OpenGL) kept rendering at about 120 frames per second (the ProMotion rate of
this display), and femtovg-wgpu (Metal) never drew a first frame. The bench numbers below
were taken unlocked; a set taken while locked is kept only as a footnote.

## Toolkit and configuration

- `slint = "=1.19.1"` from crates.io (same pin as `spikes/smoke-slint`; no reason found to
  move), default features plus `unstable-winit-030`. Licence option: GPL-3.0-only (the crate is
  `GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`).
- Default features in 1.19.1: `std`, `backend-default` (winit), `renderer-femtovg` (OpenGL),
  `renderer-software`, `accessibility`, `compat-1-2`, `system-tray`.
- `unstable-winit-030` exposes `slint::winit_030` (`WinitWindowAccessor`,
  `BackendSelector::with_winit_window_attributes_hook`). It is needed for three things Slint's
  own API does not cover: files dropped from the OS (winit `WindowEvent::DroppedFile`), forcing a
  dark window theme (dark title bar on Windows), and raising the window. The module is
  documented as unstable; it may change in a minor release.
- UI in `ui/app.slint` (one file, about 800 lines), compiled by `build.rs` with
  `slint-build =1.19.1`, the way a real application is set up. The smoke test used the inline
  `slint!` macro.
- Widget style pinned to `fluent-dark` in `build.rs`, so std-widgets (LineEdit, ListView scroll
  bars, the Slint-drawn menu fallback) look the same on both systems.
- Fonts embedded with `import "../fonts/....ttf";` in the `.slint` file: Inter 4.1 (the static
  Regular, Medium, SemiBold and Bold from `extras/ttf` of the official release zip) and JetBrains
  Mono 2.304 Regular (official release zip). Licences: `fonts/Inter-LICENSE.txt` and
  `fonts/JetBrainsMono-OFL.txt` (SIL OFL 1.1). The fonts add 1.9 MB to the binary.
- `.cargo/config.toml` copied from the smoke crate (static C runtime on Windows);
  `windows_subsystem = "windows"` in release (no console window).
- Windows title bar: `with_winit_window_attributes_hook(|a| a.with_theme(Some(Theme::Dark)))`.
  winit applies the dark immersive mode to the title bar on Windows 10/11 and the dark
  appearance on macOS; Slint then reads the theme back as its colour scheme. Seen on macOS (dark
  title bar). Not seen on Windows: nobody has run the probe there yet.

## Renderer

**Position.** The probe ships Slint's default, **femtovg on OpenGL**, because it is the one
configuration that is known to build for Windows with the static C runtime, keeps drawing when
the window is hidden, and needs no extra Cargo features. It is not the fastest to start: it
missed the 300 ms first-rows mark in every run (373 to 551 ms), while Skia (Metal through wgpu)
and femtovg-wgpu (Metal) reached it in some runs (see the tables). A real application with these
priorities would probably move to one of those two; which one, and whether it builds and runs
on Windows, is open and is the maintainer's decision.

- Skia and Windows: `skia-bindings 0.157.0` downloads prebuilt Skia binaries whose cache key
  gets a `-static` suffix under `+crt-static` (`build_support/binary_cache/binaries.rs`), and the
  `rust-skia/skia-binaries` release `0.157.0` has no `-static` asset for any Windows target
  (checked with `gh api`). So Skia on Windows with the project's static C runtime means a full
  Skia source build in CI (Python, LLVM/clang, ninja; the Slint docs add Visual Studio 2022 and
  path-length workarounds), which I could not try. Skia with the dynamic C runtime brings back
  the VCRUNTIME140.dll failure recorded in `spikes/NOTES.md`.
- femtovg-wgpu has no such binary download (wgpu is Rust), so it should build with the static C
  runtime on Windows; that was not tried.
- The Slint docs name no recommended desktop renderer; they call femtovg's "text and path
  rendering quality sometimes sub-optimal" and Skia's disk footprint "heavy".

Other renderers, built as optional Cargo features in separate target directories
(`--features skia`, `--features femtovg-wgpu`; select with `SLINT_BACKEND`):

- **Skia** (`SLINT_BACKEND=winit-skia`): built on this Mac in 1 min 15 s from a clean target
  directory (prebuilt binary download). The docs warn that Skia fails with only the
  command-line tools ("xcrun: error: unable to lookup item 'PlatformVersion'"); that did not
  happen, because the prebuilt binary was used. Binary 29,646,776 bytes (29,809,976 with `unstable-wgpu-30`). On macOS 1.19.1 Skia
  renders to Metal through a wgpu surface (`i-slint-renderer-skia`: `metal_wgpu_surface_factory`;
  the crate has no separate Metal or Direct3D surface, only OpenGL, software, Vulkan and wgpu).
  It drew the probe correctly (screenshot), but **at first the rendering notifier was never
  called**: `set_rendering_notifier` returned `Ok`, yet no notification arrived. The cause: the
  notifier is called through `Surface::with_graphics_api`, whose trait default is an empty body
  (`lib.rs:1163`), and the wgpu surface overrides it only with the `unstable-wgpu-30` feature
  (`wgpu_30_surface.rs:536`). Nothing in the docs says so; I found it in the source. Adding
  `slint/unstable-wgpu-30` to the probe's `skia` feature made the notifier work (this added
  entries to `Cargo.lock`, because Cargo resolves the optional dependencies of every feature).
- **femtovg-wgpu** (`SLINT_BACKEND=winit-femtovg-wgpu`): 1 min 08 s clean, binary 25,964,088
  bytes. Draws, and the notifier works. Its first run after the build took 1,047 ms to first rows
  (shader compilation, presumably); later runs 262 to 507 ms. It drew nothing while the screen
  was locked, and once (unlocked) stopped drawing for 43.9 s in the middle of a scroll run, most
  likely because the window was covered by the other probe's window (both probes were running
  benches); not proven. A rerun was clean.
- **Software renderer** (`SLINT_BACKEND=winit-software`): runs and draws, but
  `set_rendering_notifier` returns `Unsupported`, so no frame timing is possible; the bench then
  writes a result with an `error` field. Idle RSS with the 100k snapshot: 165 MB by `ps`
  (femtovg: 128 MB). A Windows VM without OpenGL falls back to this renderer.

Which renderer is active: Slint has no API that names it. The probe reports the configured
choice (the `SLINT_BACKEND` value, or the default order) plus the graphics API the rendering
notifier reported at `RenderingSetup` (`NativeOpenGL` for femtovg; a non-OpenGL variant for the
wgpu-based ones). `SLINT_BACKEND` still selects the renderer: the probe passes the variable's
value (or `winit`) to `BackendSelector::backend_name`, because a programmatic selection
otherwise overrides the variable.

## Direct dependencies and licences

| Crate | Version | Licence | Why |
|---|---|---|---|
| slint | =1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 (GPL-3.0-only used) | The toolkit |
| probe-core | path | GPL-3.0-only | Shared data core |
| memory-stats | 1.2.0 | MIT OR Apache-2.0 | Physical memory, as the brief prescribes |
| slint-build (build) | =1.19.1 | same as slint | Compiles `ui/app.slint` |
| i-slint-backend-testing (dev) | =1.19.1 | same as slint | Headless testing backend for the test-first behaviour |

No other Slint-ecosystem or third-party crate was used. `Cargo.lock`: 563 packages (561 before
`unstable-wgpu-30` was added to the optional `skia` feature) (the smoke
test has 543; the difference is mostly `slint-build`, `i-slint-backend-testing` and
`memory-stats`).

## Build numbers (macOS, release, under the other builder's load)

| What | Value |
|---|---|
| Clean release build (`cargo clean --profile release`, then `cargo build --release --locked`) | 55 s (load average 16 to 53 during the build) |
| Incremental, after touching `src/lib.rs` | 6.6 s |
| Incremental, after touching `ui/app.slint` (build script reruns the Slint compiler) | 6.8 s |
| Incremental, after touching `src/main.rs` | 0.9 s |
| `cargo test --release` after a build | about 8 to 9 s, the test itself 0.09 to 0.11 s |
| Binary, `target/release/probe-slint` | 19,777,032 bytes at the end (19,758,760 at the first measurement; smoke test: 13,284,952) |
| With `--features skia` | 29,646,776 bytes; 29,809,976 with `unstable-wgpu-30` |
| With `--features femtovg-wgpu` | 25,964,088 bytes |

Warning on every build, harmless: `stripping debug info with rust-objcopy failed` (missing
`libLLVM.dylib` in the toolchain; known from the smoke test).

## What I learned before writing code (documentation and source)

- The registry sources of the Slint crates have no `src/` directory (files at the crate root).
- The `slint` crate ships an agent skill (`skills/slint/SKILL.md` and `guidance/`) with a short,
  accurate list of gotchas (units, `\{}` interpolation, layouts, `ContextMenuArea`,
  `FocusScope`, `export global` for interop). It was current for 1.19 and useful.
- `ContextMenuArea` is shown as a native OS menu on macOS and Windows (through the `muda`
  crate) unless the environment variable `SLINT_NO_MUDA` is set; then Slint draws it with the
  widget style. No Cargo feature turns muda off; the source calls the variable "the only way to
  exercise these code paths on macOS and Windows" (`i-slint-backend-winit/muda.rs`).
- `ContextMenuArea` intercepts the right-button press before its children see it
  (`input_event_filter_before_children` in `i-slint-core/items.rs`), so a row cannot also select
  itself on right-click. The menu has no "about to open" callback.
- `PopupWindow` closes on Escape when its close policy is the default and the focused item
  rejects the key (`i-slint-core/window.rs`); a `FocusScope` that accepts Escape would block it.
- `ScrollView` (and so `ListView`) sets `mouse-drag-pan-enabled: false` on its `Flickable`, so a
  mouse press-and-drag on a row does not scroll the list and row dragging works.
- Testing: `i-slint-backend-testing` is an "internal" crate whose README says applications
  should not use it directly, yet it is the documented way to test (`init_no_event_loop`,
  `init_integration_test_with_mock_time`, `mock_elapsed_time`, `ElementHandle` with
  `single_click`, `drag`, `mock_drag`). The `ElementHandle` queries (by id, type name, label)
  need element debug info compiled in (`SLINT_EMIT_DEBUG_INFO=1` at build time or
  `with_debug_info` in `slint-build`). Without it, a test drives the window with
  `slint::Window::dispatch_event` (public `slint::platform::WindowEvent`) and reads exported
  properties, which is what the probe's test does.
- The paid "Slint system testing" product is not used. `system-testing` and `mcp` are Cargo
  features of the GPL crates too, but they talk to an external test driver; not used.

## Build-and-fix rounds

Fourteen rounds in total on the Mac; none took more than a few minutes of work.

1. Step 1 (window, fonts, static layout): built at the first attempt (1 min 01 s from a cold
   target directory, registry warm from the smoke test). The toolbar glyphs ↶ ↷ ⑂ rendered as
   empty boxes: Inter has no such glyphs and femtovg did not fall back to a system font. Fixed by
   drawing the icons with `Path` elements (SVG path commands).
2. Steps 2 and 3 (list, chips, lanes): 60 compile errors, one cause: the property name `row` on
   my row component. Every element already has a `row` property (for `GridLayout`), so
   `in property <GraphRow> row` failed with "Cannot override property 'row'" and every
   `root.row.x` became "Cannot access the field 'x' of int". Renamed to `data`. The message
   names the cause, but only in one of the 60 errors.
3. The subject column was squeezed to "…": 220 + 340 px side panels and a 360 px graph column
   leave about 350 px of a 1440 px window for the chips and four text columns. Narrowed the chip,
   author, date and SHA columns (subject now about 120 px wide at 1440 px). This comes from the
   brief's sizes, not from Slint.
4. A script that brought the window to the front with `osascript` ("System Events") raised a
   macOS permission dialog ("Rex Server.app wants access to control System Events") on the
   maintainer's screen. Dropped at once; the probe now calls winit's `focus_window()` 50 ms
   after start instead. Not a Slint issue.
5. Warning: my `public function ensure-visible` "shadows the builtin function of the same
   name". Renamed to `show-row`.
6. `SLINT_BACKEND=` (set but empty) made my backend selection fail ("backend requested but it
   is not available"). Treated empty as unset.
7. The software renderer refused the rendering notifier (`Unsupported`); the bench first exited
   with code 3 and no result, then (round 13) writes a result with an `error` field and exits 0.
8. A renderer that never draws (Skia and femtovg-wgpu while the screen was locked) hung the
   bench. Added a deadline (scenario seconds + 60 s) that writes the result with
   `"timed_out": true`.
9. Test first: the test compiled against stub properties and failed on its first assertion
   ("a drag should be in progress"), as intended.
10. The implementation passed the test at the first build.
11. Draggable divider: it lagged the pointer. The delta was `mouse-x - pressed-x` inside a
    `TouchArea` whose `x` moves with the width it sets, so the pointer's position relative to
    the divider shrinks as the divider follows it. Fixed by measuring in window coordinates
    (`absolute-position.x + mouse-x`). Found by review, then checked on screen.
12. Diff view, horizontal scrolling: the gutters stayed in place, but the tinted line backgrounds
    stopped at the visible width, because `ListView` rows are as wide as the viewport, not as
    the `content-width` I set. Fixed by binding each row's `width` to the list's
    `content-width`.
13. Bench failures left no result (exit code 3 for an unsupported notifier; nothing on a panic,
    and on Windows nobody sees stderr). Now a JSON object with an `error` field is written to
    `--out` and the process exits 0; checked with `SLINT_BACKEND=winit-software`.
14. Skia: the rendering notifier never fired (see Renderer); fixed by adding
    `slint/unstable-wgpu-30` to the probe's `skia` feature, found in the renderer source.

## Feature status

What "seen" means: looked at in a screenshot of the running release build. "Driven" means the
probe's own development driver (`PROBE_DEMO`, see `src/main.rs`) dispatched Slint
`WindowEvent`s in-process and the result was seen. Neither uses real OS input.

| Feature | Status | How it is built | Verified |
|---|---|---|---|
| Window 1440x900, resizable, dark, fonts embedded | done | `Window` with `preferred-width/height`; `import` of the TTF files | seen. The bench reports 1440x864 to 866 logical: macOS shrank the window to fit the 14" screen (1512x982 logical with the menu bar and Dock). |
| Dark title bar | done on macOS | winit `with_theme(Dark)` through the attributes hook | seen on macOS; Windows not run |
| Toolbar with hover | done | `Rectangle` + `TouchArea.has-hover`; icons as `Path` | driven and seen (hover on Undo) |
| Left panel: Filter input and branch list | done | std-widget `LineEdit` (fluent-dark), `ListView` over a `VecModel<SharedString>` that Rust refilters on every `edited` | driven and seen: typing "feat" left 241 of 400 branches |
| Graph list, all 100,000 rows, virtualised | done | std-widget `ListView` over a custom `slint::Model` that lays out rows on demand from a reusable `probe_core::Rows` window (160 rows per refill) and copies only the rows Slint asks for | seen, scrolled by keyboard |
| Ref chips (two at most, "+N") with connector | done | `ChipView` components; connector `Rectangle` to the node | seen |
| Lanes per edge kind, rounded elbows | done | eight `Path` elements per row (one per lane colour, as the mockup does), SVG commands built in Rust from `Edge` kinds with quadratic elbows; colours from `LANE_PALETTE`, avatar colours from `AVATAR_PALETTE`; clipped to the graph column; edges fully right of the column are culled | seen, date and topo order. In topo order almost every node lies right of the 360 px column, so the column shows only passing lane lines (screenshot during the topo scroll bench). |
| Avatar node with initials / merge dot | done | nested `Rectangle`s with `border-radius`, `Text` | seen |
| Subject, author, date, short SHA (JetBrains Mono) | done | `Text` in a `HorizontalLayout` | seen |
| Draggable divider graph/subject | done | `TouchArea` with `col-resize` cursor; lane culling follows the new width on release | driven and seen after the fix in round 11 (the column grew by the pointer travel) |
| Hover highlight, click selection | done | row `TouchArea` | click driven and seen |
| Up/Down/PageUp/PageDown/Home/End, keep visible | done | `FocusScope.key-pressed`, `show-row` adjusts `content-y` | driven and seen: Down, Down, PageDown, Up; End (last row, "Initial commit", selected and visible); End, PageUp, Home (first row) |
| Right panel details, "Open diff" button | done | `Details` struct set from Rust on selection | seen |
| Context menu with Reset submenu | done | `ContextMenuArea` per row with `Menu`/`MenuItem`/`MenuSeparator`; choice recorded in the status line | driven and seen, both variants: the native macOS menu (dark, submenu arrow, separator) and, with `SLINT_NO_MUDA=1`, the Slint-drawn fluent-dark menu with the Soft/Mixed/Hard submenu open; choosing "Checkout this commit" put "Checkout this commit (fa05143)" in the status line (Slint-drawn variant). Right-click does not select the row (see above). |
| Drag a row onto a row, drop menu, Escape | done | row `TouchArea` `moved`/`pointer-event`, target from the pointer's row offset; drop menu is a `PopupWindow` at the pointer | by the automated test, and driven and seen: blue drop-target highlight while dragging, the menu at the pointer after release, choosing the first entry put "Merge feature/quick-theme-7 into ab71419" in the status line; Escape during a drag showed "Drag cancelled" and no menu opened on release. No auto-scroll near the list edges. |
| File dropped from the OS | built, unverified | winit `DroppedFile` through `on_winit_window_event` | **not verified**: no OS drag source available to me |
| Diff view, 20,099 lines | done | `ListView` over a custom model; per line a tinted `Rectangle`, two gutters kept in place during horizontal scrolling, `Text` in JetBrains Mono; lines capped at 400 characters (the fixture's longest is 10,062) | opened with D, seen: file headers, blue hunk headers, red and green tinted lines, both gutters; horizontal scrolling (trackpad-style scroll events) with the gutters in place after the fix in round 12; Escape back to the graph |
| Status line: last action, row count, fps | done | fps counted in the rendering notifier, shown at most once per second | seen |
| Bench mode | done | see below | runs; screenshots taken during the date scroll, the topo scroll and the diff-scroll runs show the list or the diff moving at 116 to 119 fps (status line) |

## Test first: drag a row onto a row

- Test: `tests/drag_drop.rs`, one `#[test]`. It builds an 8-commit snapshot in memory with
  `Snapshot::from_records`, creates the real window through `probe_slint::Probe::new` on the
  testing backend (`i_slint_backend_testing::init_no_event_loop()`, mock time, no pixels), sets
  the window to 1440x900, presses on row 1, moves in 12 steps to row 4, checks that a drag is in
  progress with row 4 as the highlighted target, releases, checks that the drop menu is open with
  source 1 ("feature/a", its ref chip) and target 4 (its short SHA), sends Escape and checks that
  the menu is closed and the status line unchanged.
- Order: committed failing (`06617c6`, it failed on its first assertion), then the
  implementation (`c8418a4`) made it pass with no change to the test.
- Runs in 0.09 to 0.11 s; `cargo test --release` about 8 to 9 s after a release build.
- What the harness can do: dispatch real Slint `WindowEvent`s (pointer move/press/release, key
  press/release) at window coordinates, which go through Slint's hit testing, the `TouchArea`
  grab, the `ListView`'s virtualised rows (rows were instantiated without any rendering), the
  `PopupWindow` and its Escape handling. Mock time. Headless: no display or GPU needed.
- What it does not cover: the OS input path, winit, any renderer (nothing is drawn, so the
  highlight colour and the menu's look are not checked), the native menus (the testing backend
  has no muda; the right-click menu would be drawn by Slint there), and positions are computed
  from the known geometry rather than found by element (finding elements needs debug info).
- CI: the workflow runs the test on macOS, Windows x64 and Windows ARM64 (unverified until a pull
  request exists). Locally, the `--target aarch64-apple-darwin` build and test the workflow uses
  were run and passed.
- Practicality: good. Writing it took one attempt; the only design constraint was to expose the
  drag state as properties on the window, because `PopupWindow` internals are not readable from
  outside.

## Bench mode

- `first_rows_ms`: from the first statement of `main` to the first `AfterRendering`
  notification after the graph model's `row_data` was first called. `AfterRendering` is after
  the scene is drawn into the back buffer and **before** the buffer swap (Slint's docs and
  `i-slint-renderer-femtovg/lib.rs`); presentation itself is not observable.
- Frame intervals: between consecutive `AfterRendering` notifications. With vsync the swap of
  the next frame waits for the display, so this approximates present-to-present.
- Scrolling: each `AfterRendering` schedules a zero-delay `slint::Timer` that sets the list's
  `content-y` from the wall time since the run started (6,000 logical px per second, wrapping to
  the top at the end) and requests a redraw; a 100 ms watchdog requests redraws if the chain
  stalls. Every recorded frame drew a new scroll position.
- **Two readings of the brief to reconcile with the other probe:** `scroll-stream` (when the
  batches arrive) and `select-walk` (no settle wait), described next.
- `scroll-stream`: the model starts empty; a background thread lays out rows and converts them
  to the Slint row struct, delivering batches of 1,000 through `slint::invoke_from_event_loop`.
  The first batch is sent at once (so there are first rows to wait for); the other 99 follow
  every 10 ms once scrolling starts, so they arrive during the first second of scrolling. Rows
  then live in a `Vec<GraphRow>` (all 100,000 converted rows are kept in memory).
- `diff-scroll`: the diff view is opened right after the first graph rows; scrolling starts
  1,000 ms later.
- `select-walk`: starts right after the first rows (no 1,000 ms wait, because the brief names it
  only for `scroll`); each frame schedules
  "selection down by one", which also fills the details panel and keeps the row visible.
- Memory: `rss_bytes_at_end` from `memory-stats` (`physical_mem`); `peak_rss_bytes` from
  `getrusage` (`ru_maxrss`) on macOS and `K32GetProcessMemoryInfo` on Windows, declared directly
  as `probe-core` does.
- Extra fields beyond the common set: `lane_culling`, `rows_in_model_at_end`, `run_seconds`,
  `render_p50_ms`/`render_p95_ms`/`render_max_ms` (Slint's own scene rendering per frame,
  `BeforeRendering` to `AfterRendering`), `timed_out` when the deadline hit.
- Window hidden or occluded: femtovg kept drawing at full rate with the screen locked. Whether
  it throttles when the window is covered by another window was not tested.

### Preliminary numbers

All on the Mac with the screen unlocked, one run each unless stated, date-order snapshot unless
marked topo, window 1440x865 logical at scale factor 2, display refresh 120 Hz (ProMotion: one
refresh is 8.33 ms, the p50 of every scroll run). Lane culling on. The other probe was building
or running at the same time (load averages given per set). Raw JSON (with `frame_ms`) is not
committed. "% ≤12.5 ms" is the share of frame intervals at or under 12.5 ms (1.5 refreshes): my
interval is a render-completion timestamp taken before the buffer swap, so it jitters around
8.33 ms even when no refresh is missed, and p95 alone overstates missed refreshes.

**femtovg / OpenGL (the shipped configuration), final set**, 09:17 to 09:19, load average 4 to 7,
built from the final source:

| Scenario | first rows ms | RSS end MB | peak RSS MB | frames | p50 ms | p95 ms | p99 ms | max ms | >16.7 | >33 | % ≤12.5 ms | render p50/p95 ms |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| startup, date | 441 | 136.7 | 136.7 | | | | | | | | | |
| idle 30 s, date | 394 | 92.1 | 135.6 | | | | | | | | | |
| scroll, date | 419 | 115.9 | 146.5 | 2346 | 8.34 | 9.26 | 15.53 | 39.7 | 18 | 1 | 98.4 | 3.85/4.95 |
| scroll-stream, date | 563 | 126.5 | 222.2 | 2372 | 8.32 | 9.28 | 12.46 | 30.2 | 9 | 0 | 99.0 | 4.36/5.48 |
| diff-scroll | 381 | 109.3 | 140.6 | 2277 | 8.35 | 12.89 | 20.52 | 50.2 | 39 | 5 | 94.4 | 3.93/5.47 |
| select-walk, date | 391 | 148.5 | 148.7 | 600 | 8.34 | 9.10 | 13.23 | 23.3 | 2 | 0 | 98.7 | 4.17/5.36 |
| scroll, topo | 378 | 176.4 | 178.4 | 2351 | 8.35 | 9.49 | 14.46 | 40.4 | 14 | 2 | 98.3 | 4.39/6.16 |

Idle RSS at the end of 30 s, three runs in this set: 92.1, 97.2, 100.0 MB.

**femtovg / OpenGL, first unlocked set**, 09:00 to 09:02, load average 7 to 12, before the
divider and diff-row fixes (they do not touch the scrolled paths except the diff row width):

| Scenario | first rows ms | RSS end MB | peak RSS MB | frames | p50 ms | p95 ms | p99 ms | max ms | >16.7 | >33 | % ≤12.5 ms | render p50/p95 ms |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| startup, date | 487 | 118.3 | 136.1 | | | | | | | | | |
| idle 30 s, date | 400 | 97.5 | 135.9 | | | | | | | | | |
| scroll, date | 427 | 117.6 | 146.1 | 2340 | 8.34 | 9.31 | 15.69 | 49.2 | 20 | 2 | 97.9 | 3.92/4.87 |
| scroll-stream, date | 551 | 113.4 | 223.8 | 2319 | 8.33 | 9.58 | 17.25 | 45.4 | 30 | 3 | 97.4 | 3.72/4.82 |
| diff-scroll | 419 | 101.6 | 139.1 | 2319 | 8.35 | 11.91 | 17.95 | 76.6 | 30 | 4 | 95.9 | 3.63/4.79 |
| select-walk, date | 412 | 114.9 | 144.6 | 600 | 8.35 | 13.47 | 23.47 | 40.9 | 15 | 2 | 93.0 | 3.50/4.92 |
| scroll, topo | 373 | 150.5 | 176.8 | 2339 | 8.35 | 9.28 | 13.89 | 105.9 | 7 | 4 | 98.7 | 3.85/5.66 |

**femtovg-wgpu (Metal)**, `--features femtovg-wgpu`, `SLINT_BACKEND=winit-femtovg-wgpu`, 09:02 to
09:05, load average 8 to 15 (binary built before the render-time fields were added):

| Scenario | first rows ms | RSS end MB | peak RSS MB | frames | p50 ms | p95 ms | p99 ms | max ms | >16.7 | >33 | % ≤12.5 ms | render p50/p95 ms |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| startup, date | 507 | 150.5 | 171.5 | | | | | | | | | |
| idle 30 s, date | 262 | 95.9 | 173.9 | | | | | | | | | |
| scroll, date | 311 | 101.1 | 170.8 | 181 | 8.33 | 13.93 | 64.03 | 43909.1 | 5 | 2 | 93.9 | not recorded |
| scroll-stream, date | 445 | 117.5 | 221.0 | 2319 | 8.37 | 11.61 | 16.35 | 132.1 | 17 | 2 | 96.4 | not recorded |
| diff-scroll | 365 | 111.3 | 167.6 | 2306 | 8.34 | 13.79 | 18.02 | 137.2 | 36 | 3 | 91.6 | not recorded |
| select-walk, date | 341 | 141.9 | 172.6 | 600 | 8.34 | 12.19 | 18.81 | 57.7 | 10 | 2 | 96.2 | not recorded |
| scroll, topo | 280 | 192.1 | 296.7 | 2367 | 8.34 | 10.60 | 14.05 | 81.6 | 6 | 1 | 98.1 | not recorded |

The wgpu `scroll, date` row contains the 43.9 s stall described under Renderer (181 frames). A
rerun right after: first rows 362 ms, 2366 frames, p50 8.34, p95 10.98,
p99 14.39, max 26.6 ms, 9 over 16.7, 0 over 33.

**Skia (Metal through wgpu)**, `--features skia` with `unstable-wgpu-30`, `SLINT_BACKEND=winit-skia`
(binary built before the diff-row fix): startup runs 329, 271 and 381 ms to first rows; idle
288 ms to first rows and 87.9 MB RSS at the end of 30 s (135.0 MB peak); one scroll run (date,
09:11): first rows 270 ms, 2269 frames, p50 8.36, p95 11.29, p99 16.72,
max 457.8 ms, 23 over 16.7, 6 over 33, 96.7 % ≤12.5 ms, render p50/p95
3.82/5.00 ms. The full Skia set could not be taken: the screen locked again at about
09:21, Skia (like femtovg-wgpu) draws nothing while locked, and the scroll, scroll-stream and
diff-scroll runs ended at the deadline with `"timed_out": true`.

Software renderer: no numbers (notifier `Unsupported`; the bench writes an `error` result).

Against the pass marks (preliminary, one machine, under load, few runs):

- First rows under 300 ms warm: **missed** with femtovg/OpenGL (373 to 563 ms over 16 unlocked runs;
  the startup trace puts about 260 ms between entering the event loop and the OpenGL context
  being ready). Skia was under 300 ms in 3 of 5 runs (270 to 381 ms), femtovg-wgpu in 3 of 9 warm
  runs (262 to 507 ms; its first run after the build took 1,047 ms).
- Under 100 MB idle: **at the mark** with femtovg/OpenGL: 92.1, 97.2 and 100.0 MB at the end
  of 30 s in the final set, 97.5 MB in the first set (and 129.9 MB in a run with the screen
  locked). Peak RSS during start-up is 135 to 137 MB; the bare smoke window already uses about
  97 MB (see Memory floor). Skia: 87.9 MB (one run).
- Under 10 % growth after five minutes of scrolling: **not measured** (the runs are 20 s).
- 95 % of scroll frames within one refresh: by the "≤12.5 ms" share, **met** in the graph
  scenarios (98.3 to 99.0 % in the final set) and **missed narrowly** in diff-scroll (94.4 %).
  By raw p95 against 8.33 ms it would be missed everywhere, which I think overstates it (see
  above). At 60 Hz it would be met everywhere.
- No frame over 33 ms: **missed** in 3 of the 5 frame-timed femtovg runs of the final set (1 to
  5 frames over 33 ms, max 39.7 to 50.2 ms); met in scroll-stream and select-walk. Slint's own
  rendering took 3.9 to 4.4 ms at the median and at most 6.2 ms at p95, so the long frames are
  not explained by rendering time alone; not investigated further.
- Topo scroll is not comparable to a view that shows the nodes: in topo order almost every
  node lies right of the 360 px graph column (screenshot), so most rows draw only passing lane
  lines there.

Taken while the screen was locked (08:52 to 08:54, femtovg/OpenGL, load average 8 to 49), for
the record only: first rows 353 to 434 ms, scroll date p95 9.28 ms with 0 over 33 ms, topo p95
9.75 ms with 9 over 33 ms, idle RSS 129.9 MB at the end.

## Windows

- Not built locally: the Windows Rust targets are not installed on this Mac and the brief rules
  out installing tools. The Windows builds are left to CI.
- CI: `.github/workflows/spike-probe-slint.yml`, mirroring `spike-smoke.yml`: `pull_request`
  (paths `spikes/probe-slint/**`, `spikes/probe-core/**`, the workflow) and
  `workflow_dispatch`; `permissions: contents: read`; matrix macOS arm64 (`macos-latest`),
  Windows x64 (`windows-latest`), Windows ARM64 (`windows-11-arm`), `fail-fast: false`; build
  `--release --locked --target`, then `cargo test --release --locked --target` on all three
  (the test is headless), upload `probe-slint-<platform>`, then `check_imports.py` on Windows.
  **Unverified**: the workflow only runs once a pull request exists. The macOS half of it (the
  `--target aarch64-apple-darwin` build, test and artifact path) was run locally and passed.
- Expected on Windows, not seen: femtovg/OpenGL through `opengl32.dll` (the smoke test's imports
  include it), the dark title bar from `with_theme(Dark)`, native Win32 context menus through
  muda, no console window, static C runtime.

## Memory floor

The bare smoke window (`spikes/smoke-slint`, three lines of text) uses about 97 MB RSS (`ps`) on
this Mac with femtovg/OpenGL and 115 MB with the software renderer. The probe with the 100k
snapshot and the diff loaded: about 118 to 137 MB just after the first frame, falling to 92 to
100 MB after 30 s idle. Most of Slint's idle memory on
macOS is therefore the renderer and window setup, not the data. The pass mark "under 100 MB
idle" is below the toolkit's own floor here.

## Startup breakdown (warm, `PROBE_TRACE=1`, screen locked)

| Step | ms from start of `main` |
|---|---|
| Snapshot loaded | 3 to 5 |
| Backend selected (winit event loop created) | 67 to 68 (161 and 523 on the first runs after a rebuild) |
| Window component created, diff attached | about 75 to 80 |
| `RenderingSetup` (window and OpenGL context created) | 344 to 445 |
| First frame with rows (`AfterRendering`) | 373 to 478 |

About 260 ms go between entering the event loop and the OpenGL context being ready; that is in
winit and Slint's femtovg setup, not in the probe.

## What a real application would have to build itself

- A graph row component and lane drawing: Slint has no canvas with immediate-mode drawing. Lanes
  are declarative `Path` elements fed with SVG path strings built per row, which means string
  formatting and parsing on every row instantiation.
- A code/diff view: there is no editor or code-view widget suitable for 20,000 lines with
  gutters and per-line backgrounds (`TextEdit` is one editable plain text).
- Custom-styled menus: `ContextMenuArea` gives native menus (or the widget style's menu with
  `SLINT_NO_MUDA`); menus in gitMedussa's own style need a `PopupWindow`-based menu with its own
  keyboard navigation and submenus, as the drop menu here (which has no keyboard navigation).
- Auto-scroll while dragging near the list edges, drag images, and drag between windows; Slint
  has no drag-and-drop API for this (rows are dragged by hand with a `TouchArea`).
- OS file drop needs the unstable winit accessor.
- Selecting a row on right-click with `ContextMenuArea`.
- Knowing which renderer is active, and frame timing on the software renderer.

## Text rendering

From the screenshots (femtovg/OpenGL, Retina, scale factor 2): Inter and JetBrains Mono render
crisply with correct weights (SemiBold/Bold visible in headers and chips), elision with "…"
works, and diacritics in author names (Bjørn, Søren, Chloé, María José) are correct. No
artefacts seen. Glyphs missing from the embedded fonts were drawn as empty boxes (no system font
fallback seen for ↶ ↷ ⑂).

## Three worst friction points

1. Renderers: the default (femtovg/OpenGL) misses the first-rows mark; Skia has no prebuilt
   static-CRT binaries for Windows (so it means building Skia from source in CI), and on macOS
   its rendering notifier stays silent unless an unstable feature (`unstable-wgpu-30`) is
   enabled, which I found only in the source; the Metal-based renderers draw nothing while the
   screen is locked; the software renderer has no notifier at all. Slint cannot tell the
   application which renderer it chose.
2. Several needed things live outside Slint's stable API: OS file drop, a dark title bar and
   raising the window need `unstable-winit-030`; the test harness is an "internal" crate pinned
   with `=`; element queries in tests need debug info compiled in.
3. Menus: the idiomatic `ContextMenuArea` is native (not in the app's style) and takes the
   right-click before the row sees it; a styled menu means building one from `PopupWindow`.

## probe_core

No change needed. Listing all local branches uses `Snapshot::chips(row)` for every row (no
API lists chips directly); it is fast enough (100,000 partition-point lookups).

## Windows and CI rounds

### 2026-12-01, round 1: pull request #12, run 46561600928

Failed: nothing. No fix was needed; all three jobs (`probe-slint-macos-arm64`, `probe-slint-windows-x64`,
`probe-slint-windows-arm64`) were green on the first run of the workflow, which was also the first time
the probe was built on Windows. Every step passed on all three platforms: `cargo build --release
--locked`, `cargo test --release --locked`, collecting the binary, the artifact upload and, on Windows,
the import check (`spikes/tools/check_imports.py`: no VCRUNTIME/MSVCP/MSVCR import, no UCRT import at
all).

- Only the shipped configuration was built: Slint's default renderer set (femtovg on OpenGL, software
  fallback) with the static C runtime. The optional `skia` and `femtovg-wgpu` features were not built on
  Windows, so the open questions in "Renderer" (Skia needs a Skia source build for the static C runtime;
  femtovg-wgpu on Windows) are unchanged.
- The headless drag test (`tests/drag_drop.rs`, 1 test) passed on Windows x64 and ARM64 as on the Mac
  (0.01 s on both Windows runners, 0.46 s on the Mac runner including start-up of the testing backend).
- Compiled is all that is known: the dark title bar (winit `with_theme(Dark)`), the native Win32 context
  menus (muda) and OS file drop have never been seen on Windows, and `probe-slint.exe` has not been run
  there at all (no window opened, no OpenGL context, no bench). The exe imports `opengl32.dll`, `dwmapi`,
  `uxtheme`, `dwrite`, `uiautomationcore` among others (full list in the CI log); it needs an OpenGL
  driver at start, otherwise Slint falls back to the software renderer, which has no frame timing.
- Job times (shared runners): 4.3 min (macOS), 5.5 min (Windows ARM64), 6.4 min (Windows x64). Of that,
  the release build took 3.7, 4.5 and 5.5 min and the `cargo test --release` step 0.2 min each.

### Binary sizes from the CI artifacts (release, `--locked`, static C runtime on Windows)

| Platform | Bytes | KiB | Artifact (zip) |
|---|---|---|---|
| Windows x64 `probe-slint.exe` | 17,912,320 | 17,492 | `probe-slint-windows-x64`, 8,443,799 bytes |
| Windows ARM64 `probe-slint.exe` | 16,095,744 | 15,718 | `probe-slint-windows-arm64`, 8,103,992 bytes |
| macOS arm64 `probe-slint` (CI) | 19,485,472 | 19,029 | `probe-slint-macos-arm64`, 8,608,875 bytes |

The Mac local build was 19,777,032 bytes (see "Build numbers"); the CI Mac binary is 291,560 bytes
smaller, cause not investigated.

## Measurement harness alignment, 2026-12-01

The preliminary numbers above were taken by this builder and the GPUI builder at different
timestamp points, with different summaries, in-process memory only and in-`main` start-up, while
the other probe was compiling. They are not comparable and are superseded by the harness in
`spikes/measure/` (protocol and definitions: `spikes/measure/README.md`). Changes to this probe, in
`src/bench.rs`, `src/main.rs`, `src/lib.rs` and `ui/app.slint`:

- **`frame_ms` now has the timestamp nearest to GPUI's "after present".** Each frame's
  `AfterRendering` notification schedules a zero-delay `slint::Timer`; the timer's first statement
  takes the timestamp. winit runs Slint's timers at the start of its next loop iteration, which is
  after the redraw handler (render and buffer swap) returned (`i-slint-backend-winit`
  `event_loop.rs`, `new_events`). The scroll step and the selection step still run in that timer.
  The previous series is kept under a new name, **`after_rendering_ms`**: `AfterRendering` to
  `AfterRendering`, taken before the buffer swap. New **`render_start_ms`**: `BeforeRendering` to
  `BeforeRendering`, taken after the previous frame's swap returned (the analogue of GPUI's
  `render_start_ms`). The fields `p50_ms` .. `over_33_ms` written by the probe are now computed
  from the new `frame_ms`, but the harness ignores them anyway. Whether the swap blocks until the
  vertical blank depends on the renderer and platform and was not established; neither point is the
  moment the pixels reach the screen.
- **`first_rows_ms`** is stamped by the same kind of timer (after the swap) instead of in the
  notification; the old value is `first_rows_after_rendering_ms`. **This moves the start-up figure
  of the default renderer by 170 to 190 ms** (validation runs on the Mac, not official: 567 ms
  against 394 ms; the first swap of femtovg on macOS is slow). With Skia and femtovg-wgpu the shift
  is 7 to 13 ms. The harness uses the after-swap figure for the pass mark and prints the other as
  an alternative. **`--launch-epoch-ms <n>`**
  adds `launch_epoch_ms`, `first_rows_epoch_ms` and `first_rows_since_launch_ms` (wall clock at
  first rows minus the launcher's epoch).
- **`--trivial-rows`**: `AppState.trivial-rows` makes `GraphRowView` draw one `Text` ("Trivial row")
  and skips the lane wash, chips, connector, lane graph and subject columns (`if !AppState.trivial-rows:`
  in `ui/app.slint`); the model's `row_data` returns an empty `GraphRow` with only the index, so
  nothing is read from probe-core and no path strings are built. The row's own `ContextMenuArea`
  and `TouchArea` are still there (they draw nothing). **This adds five conditional elements to
  every normal row**, so the normal path is not byte-for-byte what it was: instantiating a row is
  slightly more work. Not measured separately; compare the `scroll` runs of the harness with the
  preliminary numbers above only with that in mind.
- **`scroll-stream` is now the same as GPUI's**: the background thread streams row counts (the first
  1,000 at once, the other 99 batches every 10 ms, the first of them 10 ms after scrolling starts)
  and the model reads rows lazily from the snapshot when Slint asks for them. The earlier variant
  (rows laid out and converted on the background thread and all kept in the model, which is where
  the 222 MB peak came from) is still there under `PROBE_STREAM_ROWS=1`; the JSON has
  `stream_mode`. The harness never sets it.
- **`select-walk`**: 600 frames, 599 intervals, as GPUI. The first selection step (to row 0, to
  start the frame chain) is taken before the first frame, and one step per frame after that.
- **`refresh_hz`** from winit's `MonitorHandle::refresh_rate_millihertz()` (null where the OS does not
  report it), with `refresh_hz_source`; **`frames_expected`** = `seconds x refresh_hz` (600 for
  `select-walk`); `measured_seconds`.
- **Coverage**: winit's `Occluded` and `Focused` events (through the existing
  `on_winit_window_event` hook) and per-frame `is_minimized()` / `is_visible()` give
  `occluded_during_run`, `occluded_events`, `focus_lost_events_during_run`,
  `frames_window_minimized`, `frames_window_not_visible`, `window_visible_at_end` and
  `coverage_problem`. winit reports `Occluded` on macOS; on Windows it does not, so a covered window
  there is not detected (DWM keeps rendering a covered window anyway). On a locked screen femtovg
  keeps drawing, so the Mac script checks the lock state around every run.
- **Renderers.** The primary result is the default (femtovg on OpenGL). Skia and femtovg-wgpu are
  Cargo features, so they can only be selected at run time if compiled in; `measure-mac.sh
  --secondary-renderers` builds them from the same source into `target/skia` (`--features skia`)
  and `target/wgpu` (`--features femtovg-wgpu`), with the packages already in the local cargo
  cache (it worked offline here), and runs them with `SLINT_BACKEND=winit-skia` and
  `SLINT_BACKEND=winit-femtovg-wgpu`. Their results are separate, SECONDARY result sets. On
  Windows only the default renderer is built.
- **How the window is activated at launch**: winit `focus_window()` 50 ms after start (no
  `osascript`). The Mac script also asks `lsappinfo` whether the probe is the frontmost
  application early in the run.
- Tests: `cargo test --release --locked` unchanged and passing.

### 2026-12-01, harness round: the Windows measurement kit on hosted runners

Pull request #12 was merged at 03:02 UTC before this work was pushed, so the pull-request workflows
did not run on the harness commits; they were started by hand (`workflow_dispatch`) on the branch:
run 46570142639 (this probe: build, `cargo test --release`, import check on macOS arm64, Windows x64 and
Windows ARM64) was green. The new bundle workflow (`spike-bundle.yml`, run 46571906910) builds the
probe for both Windows architectures from the probe's own folder and runs `measure-windows.ps1 -Quick`
under Windows PowerShell 5.1 on the hosted runners. **Result: on both hosted runners (Windows Server
2025 x64 and Windows 11 ARM64) `probe-slint.exe` falls back to the software renderer, which has no
rendering notifier, so the probe writes its error result ("the renderer offers no rendering notifier
(Unsupported); no frame timing possible") and the script reports "slint CANNOT RUN here" and measures
GPUI alone.** GPUI ran fine on the same runners. A Parallels virtual machine without a working OpenGL
driver may behave the same way, which would make the Windows comparison one-sided; that needs
checking in the VM before any Windows number for Slint is expected. Open question, not tried:
femtovg on wgpu (`--features femtovg-wgpu`, Direct3D 12) as the Windows renderer for such machines,
and whether it builds for Windows with the static C runtime.
