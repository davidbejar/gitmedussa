# Component trial: gpui-component (GPUI Kit)

Package a of iteration 0. A time-boxed trial to decide whether the product should use the
`gpui-component` library for its basic UI parts or build its own. Throwaway spike code: the spike
exception to test-first applies, and `spikes/` is frozen after this trial. This file gives
evidence and lays out options; it does not choose.

Date of the work: 2026-12-03. Machine: Apple M1 Pro, 10 cores, macOS, Rust stable 1.100.1.

## What is in this folder

| Path | What it is |
|---|---|
| `Cargo.toml`, `Cargo.lock`, `.cargo/config.toml` | The trial crate. Static C runtime for both Windows MSVC targets, copied in style from `spikes/probe-gpui`. |
| `src/main.rs` | One small dark window using the library's own text input, right-click context menu with a submenu, scrollbar, and a virtualised list of 100,000 trivial rows. |
| `src/bench.rs` | `--bench startup` and `--bench idle --seconds N`. Shared, as one file, with the baseline. |
| `baseline/` | The empty-window baseline: the code and lock file of `spikes/smoke-gpui` (Zed commit `7ac54b35`) plus the shared `bench.rs`. I added it so the baseline could be timed with the same code as the trial, without editing the frozen `smoke-gpui`. |
| `measure.py` | The Mac measurement driver used below. |
| `results/` | The raw measurements and the logs of the Zed-commit build experiment. |

Version used: `gpui-kit =0.12.0` (crates.io, 2026-11-30), which depends on `gpui-component 0.12.0`,
`gpui-base 0.12.0`, `gpui-kit-assets 0.12.0` and the `gpui-pre-* =0.3.15` family. Features enabled:
`gpui-pre`, `component`, `assets` (default features off, which only drops `x11` and `web-threads`,
irrelevant here).

## 1. Which GPUI does it need?

**Confirmed from the real manifests.** `gpui-component 0.12.0` depends on `gpui` with
`version = "=0.3.15"`, `package = "gpui-pre"` (and `gpui-pre-macros =0.3.15`, `gpui-pre-sum-tree =0.3.15`);
`gpui-kit` also pulls `gpui-pre-platform =0.3.15`. The pins are exact on purpose: a comment in the
library's workspace manifest says a caret requirement once let a weekly release move applications
onto a newer snapshot that the component library did not compile with (its issue 3156), and a CI
script (`script/check-gpui-pin.ts`) fails when a pin is not exact.

**What `gpui-pre` is.** Its crates.io description is "Zed's GPU-accelerated UI framework (gpui-pre
snapshot of zed@a36d485)"; its manifest metadata names `zed-rev = a36d4850f3c087bfef8a3552e2e15d72d97efdf4`
(Zed `gpui` crate version 0.2.2). The `repository` field points at `zed-industries/zed`, but the
only crates.io owner of `gpui-pre`, `gpui-pre-platform`, `gpui-component`, `gpui-base`, `gpui-kit`,
`gpui-kit-assets` and `gpui-fast` (each checked through the crates.io owners endpoint) is one
individual, GitHub user `huacnlee`, who is also the top contributor of the library's repository
(1,586 contributions, against 507 for the second, per the GitHub contributors API). It is not
published by the Zed organisation. The Zed-owned crate `gpui` on crates.io is version 0.2.2 from 2025-10-22, i.e. a
year old; so there is no current official GPUI on crates.io.

**How old, how often bumped.**

| | Commit | Committer date |
|---|---|---|
| Library's snapshot `a36d485` | zed `a36d4850` | 2026-11-29 |
| Probe's pin `7ac54b35` | zed `7ac54b35` | 2026-11-30 |

The snapshot is 26 commits behind the probe's Zed commit (about one day; GitHub compare API: the
snapshot is "behind" by 26, ahead by 0). `gpui-pre` has 16 versions, `0.3.0` on 2026-09-03 to `0.3.15`
on 2026-11-30, almost every Monday (0.3.8 on 10-05, 0.3.9 on 10-12, no 10-19, then weekly). The
library tracks it: `gpui-component` 0.8.0 (10-19), 0.9.0 (11-02), 0.10.0 (11-16), 0.11.0 (11-23),
0.12.0 (11-30). The 0.12.0 release pins exactly one snapshot (I read only that release's manifest; the
library's workspace comment says the exact pin is the rule), and a snapshot may change GPUI's API (the
library's own words).

**Can it be built against the Zed commit or a newer one?**

- With a plain `[patch.crates-io]` in a consumer: **no**. I tried
  `gpui-pre = { git = "https://github.com/zed-industries/zed", rev = "7ac54b35..." }`. Cargo refuses:
  "patch location ... does not contain packages matching `gpui-pre`", because the package in Zed's
  repository is named `gpui`, not `gpui-pre`. The same holds for the other `gpui-pre-*` crates. A
  patch would need local copies of the Zed crates with renamed packages (not tried).
- By editing the library's workspace: **yes, it compiled.** In a scratch clone of the library at the
  0.12.0 release commit (`7fa360ad`), I repointed six workspace dependencies (`gpui`, `gpui_platform`,
  `gpui_web`, `gpui_macros`, `sum-tree`, `reqwest_client`) at the Zed git commit `7ac54b35` (package
  names `gpui`, `gpui_platform`, `sum_tree`, ...) and added the two `[patch.crates-io]` entries the probe
  uses (`async-task`, `calloop`). Then `cargo check -p gpui-component` (macOS, Rust 1.100.1):
  - first attempt: **21 errors**, all from one proc macro, `#[derive(IntoPlot)]` (7 chart types, 3
    errors each). The macro finds the consumer's GPUI by looking up the package names `gpui-kit`,
    `gpui-pre`, `gpui-fast` in `Cargo.toml` and found the declared-but-disabled optional `gpui-fast`
    first, so it emitted paths into a crate that is not enabled (`results/patch-check-zed-rev-first.log`);
  - second attempt: added `"gpui"` to the macro's list (still behind `gpui-fast`): the same 21 errors;
  - third attempt: put `"gpui"` before `"gpui-fast"` (one line in
    `crates/component-macros/src/crate_path.rs`): **no errors**, `Finished` in 6.5 s
    (`results/patch-check-zed-rev-final.log`; the full edit is `results/patch-experiment.diff`).
  So `gpui-base` and `gpui-component` need no other source change to compile against that Zed commit,
  one day newer than the snapshot. This is a compile check only. I did not run an app built that
  way, did not test Windows, and did not test a Zed commit newer than `7ac54b35`. I made three
  attempts, not one; I judged the answer worth the extra two.
- To do this as a consumer rather than as a fork, one would have to vendor or fork the library
  (`gpui-component`, `gpui-base`, `gpui-component-macros`, `gpui-kit-assets`, or use a path/`[patch]` of
  those crates with their `gpui-pre` dependencies edited) and keep it in step with Zed.

**Also seen:** `gpui-fast` (crate, 0.1.20, repository `longbridge/gpui-fast`), a Longbridge fork of
GPUI "with rendering and layout optimizations", selectable with a Cargo feature across the whole
kit. Not enabled and not measured here. It is a second GPUI the library supports besides the Zed
snapshot; it matters for the speed priority, but I have no data on it.

## 2. What parts does it really have?

Marks: **used** = used in the trial window (built, and the window drawn; see the note after the
table about what I did not exercise by hand); **source** = seen in the 0.12.0 source (the crate or the
release commit `7fa360ad`), not built into the trial; **not found**. Behaviour claims are from reading
code only, not from running it, unless marked used.

| Part needed by the designs | Mark | Where and notes |
|---|---|---|
| Single-line text input | used | `Input` + `InputState` (`gpui-base` `input/`, styled in `gpui-component` `input/`). Placeholder, change events. The same engine does multi-line text areas and a code editor. |
| Input: selection, clipboard, IME | source | Selection and select-all in `gpui-base/src/input/base/state.rs`; `ClipboardItem` in the same file; GPUI input-handler methods (`replace_and_mark_text_in_range`, i.e. IME composition) in `input/base/element.rs` and `state.rs`. Not tried by hand. |
| Context menu with submenus | used | `ContextMenuExt::context_menu` and `PopupMenu::menu`, `.separator()`, `.submenu(...)`. Also `DropdownMenu`, and a keyboard trigger (Shift+F10) in the source. |
| Menu bar | source | `AppMenuBar` ("for Windows and Linux", GPUI-drawn); `NativeMenu` renders OS-native context menus (macOS and Windows backends). On macOS the application menu is GPUI's own. |
| Scrollbar | used | `Scrollbar::vertical(&handle)` on a scrolling `div` (side panel), and the built-in one in `List`. Modes: scrolling, hover, always. The thumb is not visible in my one screenshot (it shows when scrolling or on hover); I did not scroll by hand. |
| Virtual list | used | `List` + `ListState` + `ListDelegate` (100,000 rows, selection, optional search box). Also `v_virtual_list` / `h_virtual_list` (variable row sizes, `Rc<Vec<Size>>`). |
| Virtual table with resizable columns | source | `table/` (`DataTable`, `Table`, `TableState`): per-column `resizable` (default true), sortable, movable/fixed columns by the delegate, rows and columns virtualised (`uniform_list`, `visible_range`). 3,800-line `state.rs`. Not tried. |
| Tabs | source | `tab/` (`TabBar`, `Tab`), plus dock `tab_panel`. |
| Split panes / resizable panels | source | `resizable.rs` over `gpui-base/src/resizable/` (panel groups, resize handles); a full dock system (`dock/`, `DockArea`: panels, drag to dock, persisted layout). |
| Tooltip | source | `Tooltip` in `gpui-base` and `gpui-component`. |
| Modal or dialog | source | `dialog/` (`Dialog`, `AlertDialog`, header, footer), `Sheet`; hosted by `Root` (the trial's window is wrapped in `Root`). |
| Popover | source | `popover.rs`, `HoverCard`. |
| Tree view | source | `tree.rs` (`Tree`, `TreeState`) over `gpui-base/src/tree.rs`. |
| Checkbox | source | `checkbox.rs`, also `Radio`, `Switch`, `Toggle`. |
| Dropdown or select | source | `Select`, `Combobox`, `DropdownMenu`, `SearchableList`. |
| Keyboard shortcut handling | source | GPUI actions and key contexts; components register their own bindings (`gpui_kit::init`); `Kbd` draws a shortcut label and finds the binding for an action. |
| Command palette | source | `command/` (`Command`, `CommandState`, items; 2,700-line state). |
| Drag and drop helpers | source | No general helper layer seen. GPUI's own `on_drag` / `on_drop` are used inside dock, table column move, list item, slider and tree. |
| Icons | source | `gpui-kit-assets`: Lucide icons, `default-icons.txt` lists 106 bundled; `icon_named!` macro; `Icon`, `IconName`. The app must register the `Assets` source or icons draw blank (the library's example says so). |
| Theming to a custom dark palette | used | JSON `ThemeConfig` (colours such as `background`, `foreground`, `border`, `panel.background`, `primary.background`, `list.active.background`, `scrollbar.thumb.background`; `radius`, `font.size`, `font.family`, `mono_font.family`), applied with `Theme::update(cx, |t| t.apply_config(..))`. The trial applies a small dark palette that way and the window shows it. Gradients, semantic tokens and 20 ready theme files exist (`themes/`). |

Also seen, not asked for: a diff view with conflict handling (`diff/`, including `conflict.rs`), a
syntax highlighter (optional `tree-sitter-*` or `syntect` features), charts (`chart/`, `plot/`),
markdown and HTML rendering, calendar and date pickers, notifications, sidebar, title bar, window
border, i18n (`rust-i18n`), AccessKit accessibility, and a UI integration test helper
(`gpui_kit::test`).

**What I did not exercise.** I cannot drive the window (no `osascript` or System Events allowed). So
the right-click menu and its submenu, typing in the input, scrolling and the scrollbar thumb were
built and drawn but not clicked, typed or scrolled by me. One full-screen capture after launch shows
the window with the dark theme, the placeholder input, the side list and rows 0 to 17. Whether the
first presented frame (the bench timestamp) already contained the list rows was not checked
separately. Whether the parts look right next to the approved mockup was not assessed beyond the
dark theme; the mockup's sizes, fonts and radii were not reproduced.

## 3. What does it cost? (Mac, release build)

Programs: (i) the trial; (ii) the empty window, as `baseline/` = `spikes/smoke-gpui` plus the bench
hook (a rebuilt, unmodified `smoke-gpui` has the same size to within 53 KB: 10,513,032 bytes against
10,566,320); (iii) `spikes/probe-gpui`, for binary size only. **The trial and the empty window differ
in the GPUI version as well as in the library** (snapshot `a36d485` against Zed `7ac54b35`, 26 commits
apart); I did not try to separate the two, and the Zed commit experiment above is compile-only. The
difference is therefore "library plus its snapshot", as asked.

### Timestamp definition (both programs, identical `src/bench.rs`)

`t0` is the first statement of `main`. A canvas element in the root view of the window has a paint
callback; on the first paint it calls `App::defer`, and that deferred callback (which runs after
the frame was handed to the display) reads the clock. This is the mechanism of `probe-gpui`'s
`first_rows_hook` (paint callback, then `cx.defer`, "presented"). Two figures are printed:
`first_frame_ms` = presented - `t0`, and `first_frame_since_launch_ms` = wall clock at presented -
the launcher's epoch, which is taken in `measure.py` just before `subprocess.Popen` (the harness
uses a Python `exec` launcher instead; mine also includes the fork and exec of Python's
`subprocess`, a few ms). I report `since_launch`, the figure the pass marks use.

**The hook is armed after `open_window` returns**, as the probe arms its hook (`start_bench`) after
opening the window, and `cx.notify()` requests the next frame. My first version armed the hook inside
the view built by `open_window`; the JSON line then printed before "window opened", which means it
fired in `open_window`'s own initial draw (`App::open_window` calls `window.draw` once before it
returns), not in a frame driven by the display. That version's numbers are kept only as
`results/superseded-hook-in-open_window/` and are not used. As in the probe, bench windows set
`inactive_frame_interval = None`, so that an inactive window is not capped at about 30 fps.
Remaining differences from the probe: the hook sits in the root view, not in the first graph row; no
500 ms settle wait (the process quits at once with `cx.quit()`); the baseline has no rows; I did not
verify that the first frame contained the list rows.

### Method

- Start-up: one discarded warm-up launch, then 10 launches per program, interleaved
  (trial, baseline, trial, ...), 1 s apart; median and range. `python3 measure.py startup <bins>`.
- Idle memory: launch with `--bench idle --seconds 30`, run
  `/usr/bin/footprint -f bytes --noCategories <pid>` 25 s after launch; three launches per program.
  `python3 measure.py idle <bins>`.
- Binary size: the unstripped file as cargo wrote it, and a copy stripped with Xcode's `strip -o copy
  original` (see below).
- Load at the time (`vm.loadavg`, `results/loads.txt`): 1-minute load 3.0 before the start-up run,
  2.6 after it and after the idle runs. A VM, a VPN and an antivirus agent were running on the Mac and
  WindowServer used about half a core, so this is not a quiet machine, and no build ran during the
  measurements. The screen was not locked (`ioreg` check) and the Mac was on AC power.

### Results

| Measure | Trial | Empty window | Difference | Proposed limit (roadmap) |
|---|---|---|---|---|
| Start-up, process launch to first drawn frame, median of 10 (range) | 412.8 ms (394.8 to 437.8) | 235.6 ms (181.1 to 252.9) | +177.2 ms | +30 ms |
| Same, from the first statement of `main` | 377.4 ms (360.1 to 393.4) | 203.2 ms (171.6 to 225.6) | +174.2 ms | +30 ms |
| Idle memory (`footprint`) 25 s after launch, three runs | 62.28 MB (56.76, 62.28, 62.33) | 45.27 MB (44.99, 45.27, 45.56) | +17.0 MB (median) | +10 MB |
| Binary, unstripped (as cargo wrote it) | 28,642,424 bytes (28.6 MB) | 10,570,720 bytes (10.6 MB) | +18.1 MB | +5 MB |
| Binary, stripped copy | 20,692,432 bytes (20.7 MB) | 7,957,776 bytes (8.0 MB) | +12.7 MB | +5 MB |
| Packages in `Cargo.lock` (all platforms) | 776 | 579 | +197 | |
| Packages resolved for macOS arm64 (`cargo metadata`) | 452 | 342 | +110 | |
| Clean release build, this Mac | 101 s (671 s CPU) | 52 s (367 s CPU) | +49 s | |

The empty window's lowest start-up (181.1 ms) is an outlier; the next is 222.2 ms. Idle memory moves
a lot between launches: an earlier set of six launches with the superseded hook position gave
57.7 to 61.8 MB for the trial (median 57.7) and 45.0 to 45.5 MB for the baseline, so the trial's idle
memory difference is somewhere between about +11 and +17 MB on this Mac. Memory does not depend on
where the hook is armed, so I count all six trial launches: 56.8 to 62.3 MB.

The roadmap states the limits against the probe, not against an empty window. Against `probe-gpui`
(built the same way here): binary 15,016,824 bytes unstripped (11,904,560 stripped), so the trial is
+13.6 MB unstripped and +8.8 MB stripped; packages 630 in its lock file (394 resolved for macOS
arm64), clean release build 53 s. The probe's recorded warm first-rows median was 215 ms (maximum
235 ms) and its idle memory up to 93.9 MB, but those two include a 100,000-commit graph that the
trial does not have, and the probe's hook sits in the first graph row; they are not a like-for-like
difference and I do not subtract them. Stated plainly: against the empty window the trial exceeds
all three proposed limits on this Mac; against the probe only the binary size is comparable, and it
exceeds the 5 MB limit both unstripped and stripped. Whether the limits are the right ones is not
decided here.

**Where the cost sits (extra, small runs).** Re-running the trial with `--rows 10` instead of 100,000
(`results/startup-rows10.jsonl`, `results/idle-rows10.jsonl`): start-up median 417.6 ms (403.9 to
432.4), no different from the 100,000-row run, and idle memory 50.5 MB (49.4 to 51.2), which is 6 to
12 MB below the 100,000-row runs (the two sets of runs overlap in noise). So the 100,000-row list
costs some memory and nothing measurable in start-up; the rest of the gap is the library's fixed cost.
With `TRIAL_DEBUG=1` (prints times since `main`; two runs after the change of hook position): the
app's run callback starts at 75 to 81 ms, `gpui_kit::init(cx)` returns at 259 to 273 ms, so
**`gpui_kit::init` alone takes roughly 180 to 200 ms**, the same size as the whole start-up
difference (+174 ms); `open_window` then takes 80 to 107 ms in the trial (I did not time it in the
baseline). I did not find why `init` is slow (it covers the theme registry, default fonts, input,
dock, table, command and other sub-initialisations; the system-font lookup and the theme parse are
the first suspects, unverified).

### Stripping

`rustc` warns on every release build here: "stripping debug info with `rust-objcopy` failed ... Library
not loaded: @rpath/libLLVM.dylib". The binaries were not stripped: `nm` lists 62,206 symbols in the
trial, 23,359 in the baseline, 27,380 in the probe. The probe's recorded 15.0 MB is therefore the
unstripped figure, and CI sizes below are unstripped too. For the stripped figures I ran Xcode's
`/Library/Developer/CommandLineTools/usr/bin/strip -o <copy> <original>` on copies of all four
binaries (trial, baseline, smoke-gpui, probe-gpui): 20,692,432 / 7,957,776 / 7,923,952 / 11,904,560
bytes. The same command on each; the originals were not touched. I rebuilt `smoke-gpui` and
`probe-gpui` in place with `--locked` before copying them (a rebuilt `smoke-gpui` is 10,513,032 bytes,
53 KB smaller than the baseline, which is the same code plus the bench hook).

### Features that leave out heavy parts

In `gpui-component 0.12.0`'s `[features]`: `tree-sitter` plus about 35 `tree-sitter-<language>`
features and `tree-sitter-languages` (code editor syntax trees), `syntect` (lighter highlighting),
`speech` (microphone and speech recognition), `decimal`, `inspector`, `test-support`, and the engine
choice `gpui-pre` (default) or `gpui-fast`. The webview is a separate crate, `gpui-webview`, not
pulled in unless added. **Not optional, so always compiled in:** the chart and plot code, `markdown`,
`lsp-types`, `ropey`, `notify`, `similar`, `rust-i18n`, `schemars`, `jiff`, `regex`, `smol`, and (on
`gpui-base`) `html5ever`, `image`; on Windows also `resvg`. Confirmed in the trial's `Cargo.lock`:
`tree-sitter`, `syntect`, `cpal`, `rust_decimal`, `wry` are absent, `markdown`, `lsp-types`, `ropey`,
`notify`, `resvg`, `image`, `rust-i18n`, `schemars`, `jiff`, `similar` are present. The trial enabled
none of the optional features (only `gpui-pre`, `component`, `assets` on `gpui-kit`). I did not test
whether `gpui-base` alone (no styled library) is much smaller.

## 4. Windows (CI)

Workflow `.github/workflows/spike-trial-gpui-component.yml`: release build with `--locked` for macOS
arm64, Windows x64 and Windows ARM64 (static C runtime through `.cargo/config.toml`), a size line in
the job summary, `spikes/tools/check_imports.py` on the Windows executables, artifacts uploaded.
Triggers: push to `it0/**` and `iteration/**` touching the trial folder or the workflow file, plus
`workflow_dispatch`. No tests are run (none exist). The baseline is not built in CI.

Run on the final code, id **47072926428** (commit `91bb40d`): all three jobs succeeded, no re-run
needed ("not acquired by Runner" did not occur). An earlier run on the first version of the code
(id 47068134056, commit `2d8c9eb`) also succeeded on all three, with sizes within 4 KB of these.

| Target | Result | Binary (unstripped) | Build step time |
|---|---|---|---|
| macOS arm64 | success | 27,615,472 bytes | 8 min 11 s |
| Windows x64 | success | 26,727,936 bytes | 9 min 21 s |
| Windows ARM64 | success | 22,768,640 bytes | 6 min 39 s |

`check_imports.py` on both Windows executables: no VC++ runtime imports and no UCRT imports ("UCRT
imports present: none"). Imports include system DLLs only (for example `d3d11`, `dcomp`, `dwmapi`,
`dwrite`, `comctl32`, `combase`, `api-ms-win-core-winrt-*`, `api-ms-win-shcore-scaling`). For
comparison, the probe's recorded CI sizes: Windows x64 15,915,008 bytes, Windows ARM64 13.9 MB, macOS
15.0 MB. The trial's Windows executables were built but never run on Windows (no Windows machine
here), so nothing is known about its behaviour there.

## 5. Licence and agent files

- **Licence.** `Apache-2.0`: the crates.io metadata of `gpui-component`, `gpui-base`, `gpui-kit`,
  `gpui-kit-assets`, and `LICENSE-APACHE` in the repository (copyright "2024 - 2026 Longbridge") and in the
  published crate. GitHub's licence detector shows "NOASSERTION", most likely because the repository
  holds a second file, `LICENSE-DOCS.md`: the documentation prose under `website/` is additionally
  offered under CC BY 4.0, and states that code stays under Apache-2.0. Compatibility: Apache-2.0 code
  may be used in a GPL-3.0 project (it is not compatible with GPL-2.0-only; this project is GPL-3.0),
  provided the notices and attribution are kept (a `NOTICE` or licence file shipped with
  binaries). This is my reading, not legal advice. Checking the licences of all 452 packages resolved
  for macOS: all permissive (MIT, Apache-2.0, BSD, Zlib, Unicode-3.0, Unlicense, ...), except
  `cbindgen` and `option-ext` (MPL-2.0, file-level copyleft, in the tree for build or helper use; I did
  not check how they are used), and `notify` (CC0-1.0) and `xxhash-rust` (BSL-1.0, the Boost licence).
  The Lucide icons carry their own licence file (`LICENSE-LUCIDE` in `gpui-kit-assets`, ISC; the first lines only, I did not read the rest).
- **Agent files.** None are in the published crates (`gpui-component-0.12.0.crate` has no skill, agent
  or rule files). The repository has them, and I only read headings, not the full text, and did not
  follow any instruction in them: `AGENTS.md` (18.8 KB, project guide: commands, architecture,
  component design rules, code style; `CLAUDE.md` is one line importing it); `.claude/` and `.agents/`
  (`COMPONENT_TEST_RULES.md`, a `release-notes` command); `.claude-plugin/plugin.json` and
  `marketplace.json` defining a plugin `gpui-kit` ("coding and design skills", Apache-2.0) with
  `skills/`: **`gpui-kit`** (setup, component catalogue, component state, theming, overlays, and GPUI
  mechanics: actions and key bindings, async tasks, contexts, custom elements, entities, events, focus,
  global state, layout and styling, ElementId, tests including UI integration tests; its normative
  "Coding Guides" are 44 KB; GPUI reference files under `references/gpui/`) and
  **`gpui-kit-design-guides`** (a 52 KB design guide: layout, spacing, colour, density, states, overlays,
  motion). About 370 KB in all. They describe the library's GPUI snapshot and its own conventions;
  I did not check their accuracy. Relevant to package e, which plans to write GPUI skills checked
  against the pinned source.

## 6. How did it feel to build with?

- **Documentation.** The README, `AGENTS.md`, rustdoc comments and 40 examples exist, and the umbrella
  `gpui-kit` crate made setup short (one dependency, `gpui_kit::init(cx)`, `gpui_kit::open_window`
  wrapping the view in `Root`). The component docs inside the source are long and explicit. The
  `List` API is delegate based and takes some reading (`ListDelegate`, `ListState`, `Selectable`
  items). The repository was renamed (gpui-component to gpui-kit) while the task text still says
  `gpui-component`; the crate `gpui-component` still exists and is what `gpui-kit` re-exports.
- **Fix rounds.** The library itself built first time on Rust 1.100.1: no manifest change, no
  nightly, no patch. All my compile rounds were my own code: (1) `bench.rs` could not reach the
  `gpui` crate because the trial only depends on `gpui-kit` (fixed by `use gpui_kit as gpui;` in
  `main.rs`, and `use gpui;` in the baseline), (2) a wrong `.ok()` on a unit return, (3) the missing
  `FluentBuilder` import for `when_some`; plus one run-time round: the bench hook placed on the first
  list row never fired (its first `render_item` call is presumably a measuring call that is not painted, not
  verified), so the hook moved to a canvas in the root view. Four rounds in all, all
  in my own code; the "library cannot be built" stop rule was never close.
- **Surprises.** (1) `gpui_kit::init` takes about 180 to 200 ms on this Mac (section 3). (2) The library
  brings about 200 more packages than the empty window and its own `Cargo.lock` for the
  trial grows to 776 entries; the non-optional parts (charts, markdown, language-server types) cannot
  be left out. (3) `ListState::new` always creates an input entity for its search box. (4) The
  `IntoPlot` macro looks up crate names in the consumer's manifest, which is what stopped the build on
  the Zed commit. (5) Context menus, dialogs and notifications need the window's view to be wrapped
  in the library's `Root` (`gpui_kit::open_window` does it); I used that wrapper throughout and did not
  try without.
- **Styleable to the mockup?** Colours, radius and fonts come from one JSON theme and a dark palette
  applied cleanly. Finer matches (row heights, density, the graph, the menus' exact look) were not tried. The
  library's design guide is its own; whether it fits the mockup is not known.

## What this means (options, no choice)

**A. Adopt the library with its GPUI snapshot (`gpui-kit =0.12.0`, `gpui-pre =0.3.15`).**
For: it builds first time on this toolchain and on all three targets in CI; it has every part in
section 2 (many only seen in source), a dark custom theme worked, agent skills exist for the library (written for its own conventions and snapshot, not checked), and Apache-2.0 fits GPL-3.0. Against: the measured cost on this Mac is outside all three
proposed limits against the empty window (+177 ms start-up, +11 to +17 MB idle, +12.7 to +18.1 MB binary, 197 more packages, twice the
clean build time); about 180 to 200 ms of the start-up is inside `gpui_kit::init`, whose cause is unknown, so
it may or may not be fixable; the product would depend on `gpui-pre`, published by one individual
rather than by Zed, in weekly snapshots that the library pins exactly and bumps often (each library
release may change GPUI's API, and the product would follow or fall behind); the product could not
use the Zed commit that the probe was measured on without forking the library; the non-optional heavy
parts cannot be turned off. The snapshot's age (about one day behind the probe's commit at the time of
writing) is not a present problem.

**B. Build our own parts on Zed's GPUI (the probe's route).**
For: no extra packages, the empty-window cost (45.4 MB idle, 221 ms start, 8 to 10.6 MB binary here)
and the freedom to choose the Zed commit; the probe already did a text input (a vendored Apache-2.0 file from Zed), menus, scrollbar and a virtual list that met the start-up and idle marks.
Against: the work is large and mostly not yet done: the designs need a full text input with IME,
menus with submenus, tables with resizable columns, tabs, split panes, dialogs, popovers,
a command palette and trees. Library source seen: `table/state.rs` alone is 3,800 lines, the input
engine is a large crate. The probe's own notes already say GPUI ships few ready-made parts.

**C. Middle ways (from the evidence; none tried end to end).**
1. Copy single parts from the library under Apache-2.0 (keep attribution, as the probe did for
   `text_input`), reading them as worked examples and adapting them to the pinned Zed commit. Cheap in
   dependencies; each part's cost is its own, and not measured here.
2. Depend on `gpui-base` only (unstyled behaviour: input engine, virtual list, scrollbar, resizable
   panels, dock, popover and so on) and write the styling ourselves. It still needs `gpui-pre`, and
   still pulls `markdown`, `lsp-types`, `ropey`, `html5ever`, `image` and others (its manifest). Size
   and start-up not measured.
3. Fork or vendor the library on Zed's commit: my compile experiment shows two changes are needed (six
   dependency lines and a one-line macro fix) for `cargo check` to pass at `7ac54b35`. That
   buys the Zed commit but takes on maintenance, and does not remove the fixed cost of `init` and the
   heavy non-optional crates. Not run, not tested on Windows.
4. Try `gpui-fast` (the library's own GPUI fork with layout and rendering optimisations) or find out
   what makes `gpui_kit::init` slow, then re-measure. Neither was done; either could move the numbers
   in section 3.

## What I could not verify

One full-screen capture of the launched window was taken to see that it draws; it is kept only in a
scratch folder, not in the repository.

- Interaction in the trial window (right-click, submenu, typing, scrolling, scrollbar thumb): built,
  drawn, not driven.
- Whether the first presented frame contained the list rows.
- What inside `gpui_kit::init` takes 180 to 200 ms.
- The library on Windows at run time, and a Zed-commit build of it beyond `cargo check` on macOS.
- Whether the library at the Zed commit is as fast as at its own snapshot.
- Idle memory and start-up on Windows; any figure of the 100,000-row list while scrolling.
- The accuracy of the library's agent skills and design guide.

## Commands used

Setup and build (cargo is not on `PATH`):

```sh
export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"
cd spikes/trial-gpui-component && cargo build --release --locked     # trial
cd baseline && cargo build --release --locked                        # empty window
# smoke-gpui and probe-gpui: cargo build --release --locked in their folders
```

Measurements (binaries copied to a scratch folder first):

```sh
python3 measure.py startup meas/trial meas/baseline                   # warm-up + 10, interleaved
EXTRA_ARGS="--rows 10" python3 measure.py startup meas/trial2         # list cost
python3 measure.py idle meas/trial meas/baseline                      # 3 launches, footprint at 25 s
strip -o meas/trial.stripped meas/trial                               # Xcode CLT strip, per binary
nm <binary> | wc -l                                                   # symbols present: not stripped
CARGO_TARGET_DIR=<empty dir> cargo build --release --locked --manifest-path <crate>/Cargo.toml   # timed with /usr/bin/time -p
cargo metadata --format-version 1 --locked --filter-platform aarch64-apple-darwin               # package counts, licences
/usr/bin/footprint -f bytes --noCategories <pid>                      # inside measure.py
TRIAL_DEBUG=1 target/release/trial-gpui-component --bench startup --rows 10
```

Facts from the registry and repository (public, no project data sent): `curl
https://crates.io/api/v1/crates/{gpui-component,gpui-pre,gpui-kit,gpui-base,gpui-fast,gpui}[/owners]`,
`.crate` downloads for `gpui-component 0.12.0`, `gpui-pre 0.3.15`, `gpui-base 0.12.0`; `gh api
repos/zed-industries/zed/commits/<sha>` and `.../compare/7ac54b35...a36d4850`; a shallow clone of
`longbridge/gpui-kit` at `7fa360ad` (release commit of 0.12.0, from `.cargo_vcs_info.json`).

Zed-commit experiment, in a scratch clone: edit the `[workspace.dependencies]` of the library
(`results/patch-experiment.diff`), then `cargo check -p gpui-component`.

### Raw measurements

Start-up, ms from launch to first drawn frame, sorted (`results/startup.jsonl`, `results/startup-rows10.jsonl`):

- trial: 394.8, 395.1, 404.1, 411.1, 412.6, 413.0, 415.2, 429.7, 430.8, 437.8
- baseline: 181.1, 222.2, 226.4, 230.3, 235.3, 235.9, 237.5, 241.8, 244.7, 252.9
- trial `--rows 10`: 403.9, 410.8, 412.0, 413.6, 415.8, 419.3, 422.0, 428.3, 428.9, 432.4

Idle footprint, bytes (`results/idle.jsonl`, `results/idle-rows10.jsonl`):

- trial: 62,325,720; 62,276,568; 56,755,136
- baseline: 45,269,928; 45,564,816; 44,991,376
- trial `--rows 10`: 49,382,360; 50,496,448; 51,217,368

Superseded set (hook armed inside `open_window`; start-up not comparable, memory comparable),
`results/superseded-hook-in-open_window/`: idle trial 61,768,640; 57,705,408; 57,738,176; baseline
45,040,552; 45,368,232; 45,450,152; `--rows 10` 52,986,840; 50,824,128; 52,937,712.
