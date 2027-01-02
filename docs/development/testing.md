# Testing

How the tests of gitMedussa are written and run, for someone who wants to change the code and prove the change works. Every behaviour change in this project starts with a failing test, so the test suite is also the specification: see [the working rules](../method/rules.md) for the test-first rule and its approved exceptions.

## The kinds of test

| Kind | What it checks | Where |
|---|---|---|
| Unit tests | One function or type, in the file that holds it. | Beside the code in `crates/*/src/` |
| Integration tests with real Git | The Git engine, the loader, diffs, blame and the watcher against real repositories made in a temporary folder with real `git`. | `crates/gitmedussa-core/tests/` (names such as `load_real.rs`, `blame_real.rs`, `watch_real.rs`) |
| Tests against a fake `git` | Failures that real Git cannot produce on demand: a log that is cut short, a process that hangs or dies, a Git that is too old, output that is garbage. The fake passes everything else to the real `git`. | `crates/gitmedussa-core/tests/support/fake_git.rs` and `fake_log_git.rs`, built as examples |
| Hostile-repository tests | A repository that tries to make Git run code or read the wrong folder (hooks, filters, `core.worktree`, a crafted stash record). They back the [threat model](../security/threat-model.md). | `tests/work_tree_traps.rs`, `tests/git_env_isolation.rs`, and the `git/run/hostile.rs` tests |
| Pinning tests | A table that fixes the exact command line and environment of every `git` run the product makes, so that no one can add an option without a test failing. | In the Git engine's source |
| Window tests | The interface: keys, clicks, drags, layout, what is drawn and where, on GPUI's headless test platform (next section). | `crates/gitmedussa/tests/` |
| Allocation-bound tests | How many allocations a frame or an operation makes (see below). | `tests/graph_alloc.rs`, `diff_alloc.rs`, `layout_alloc.rs`, `fuzzy_alloc.rs`, `search_alloc.rs` and others |
| Ignored benchmarks | Timings on large synthetic data. They assert almost nothing and are run by hand. | `tests/*_bench.rs`, marked `#[ignore]` |
| Tooling tests | The Python and shell scripts of the project: benchmark analysis, the local CI script, the workflow safety checks, the release script, the documentation checks. | `tools/test_*.py`, `tools/bench/test_*.py`, `tools/test-check-test-orphans.sh`, `packaging/release/test-release.sh` |

## How the GPUI test platform is used

GPUI, the user-interface library of the project, has a test platform: a fake operating system that runs the whole interface with no window and no GPU. A test marked `#[gpui::test]` gets a `TestAppContext`, opens a window on that platform and drives it.

- The test opens the main window with the same code the product uses, often with the history of a repository built in memory instead of loaded from disk (the helpers are in `crates/gitmedussa/tests/common/`).
- It sends input with the `simulate_*` calls (keystrokes, clicks, mouse moves and drags). The tests use them hundreds of times.
- It finds elements by name. Elements that a test needs carry a `debug_selector`, and the test asks the context for that element's bounds (`cx.debug_bounds("name")`) to check where it is, how big it is, or that it is not drawn at all.
- It draws by a rule of our own. GPUI's simulated windows draw only when a test delivers a frame. The interface tests use the window context of `crates/gitmedussa/tests/common/visual.rs` instead of GPUI's own `VisualTestContext`: it draws a window that an update or a background task left dirty as soon as that update or task ends, so a test can read what is drawn right after an action, and count the draws. A test about frames themselves holds GPUI's `TestAppContext` and delivers each one with `cx.run_frame()`. That window context reads GPUI's diagnostic `App::debug_state()` and leaks its context on purpose, so it is rechecked whenever the GPUI pin moves (the maintainer's decision of 2027-01-01).
- It controls time: it advances the fake clock and runs the executor until it is parked, so a test of a delay (a save pause, a timeout) runs in microseconds and the same way every time.

Two consequences matter. First, the window tests must run in the **debug** profile: GPUI records debug selectors only when debug assertions are on, and CI runs `cargo test` that way on purpose. In a release build `debug_bounds` is always `None`, so a window test that finds an element by it cannot work; the window tests of `screenshot_scenes` are marked to be ignored there, the other test files are not and would fail. Second, the platform cannot observe everything. Pixel painting, window size and placement, the program entry point and quit behaviour cannot be tested there. Code that only the screen can show may be written without a test (the approved standing exception of 2026-12-04), and each iteration's report lists exactly which code used it. The project's skills for agents, `gpui-rules` and `gpui-test` (see [agent tooling](agent-tooling.md)), hold the details of writing these tests.

## How a test waits

A test that needs something from another thread or process waits **for that event**, not for a length of time. The suite runs on busy machines (several builds at once, shared CI runners), where a thread or a `git` process can be seconds late.

- Wait on a channel, on a file the fake writes, or on a condition polled until it is true. Give the wait a long limit, half a minute to two minutes: it is a safety net for an event that never comes, not a measure of speed. Where a stand-in for `git` is involved, keep the limit under the stand-in's life: 45 seconds for the engine's fake `git`, two minutes for the history screen's.
- A step that must happen while Git is still busy holds the fake back until the test releases it (`refs-until-released` in `tests/support/fake_git.rs`), instead of a delay that the test has to beat.
- A fake program is installed as a new file, never copied over one that has run: macOS kills some later starts of a program written over that way.
- A tight bound on time stays only where time is what is guarded, for example a drop that must not wait for a hung process. Set it far above what load adds and far below what the fault would take.
- A stand-in nobody kills ends by itself at the end of that life, so a test that waits longer for it to be killed passes although nothing killed it.
- "Nothing happens" can only be waited for with a length of time. Such a check can miss a fault on a slow machine, but does not fail because of one.
- The tests of the silence watchdog (`*_silence.rs`) have no event to wait for: the product stops a `git` that has said nothing for a period. They set short periods, answer "Stop" only for the command they left silent, and keep the refresh's period, which stops a run without asking, long enough for a healthy run on a busy machine.

## How to run the tests

```sh
cargo test --workspace                        # everything, in the debug profile
cargo test -p gitmedussa --test left_collapse # one integration test file
cargo test -p gitmedussa-core file_log        # tests whose name contains "file_log"
tools/check-test-orphans.sh                   # after a run: see the orphan check below
python3 -m unittest discover -s tools -p 'test_check_*.py'
python3 -m unittest discover -s tools -p 'test_workflows.py'
python3 -m unittest discover -s tools/bench -p 'test_*.py'
packaging/release/test-release.sh
```

CI runs the Rust tests on three targets (macOS arm64, Windows x64 and Windows ARM64). It runs the tests of the benchmark tools, the local CI script, the orphan check, the release script and the workflow checks on Ubuntu (the `bench-tools` job of `.github/workflows/ci.yml`), and the tests of the documentation checks in the separate Docs workflow (`.github/workflows/docs.yml`). The Dependencies workflow (`.github/workflows/deny.yml`) runs `cargo deny`, the tests of the notices script and its check of all three targets. On a Mac, `tools/ci-local.sh` runs the macOS steps for you ([local CI](local-ci.md)). The tests need `git` on the machine. On the disposable Windows runners the watcher tests may create a virtual disk and drive letters; that is switched on only by the CI variable `GITMEDUSSA_TEST_MACHINE_WIDE` and is not meant for a developer's machine.

Run the ignored benchmarks in release mode and on a quiet machine, for example:

```sh
cargo test -p gitmedussa-core --release --test layout_bench -- --ignored --nocapture
```

## How many tests there are

Counting the test attributes in the source (`#[test]` and `#[gpui::test]`) on 2026-12-13, at version 0.5.1:

| Crate | Tests | Of which `#[gpui::test]` |
|---|---|---|
| `gitmedussa` | 2,586 | 1,704 |
| `gitmedussa-core` | 1,764 | 0 |
| `gitmedussa-testrepo` | 44 | 0 |
| Total | 4,394 | 1,704 |

The count was made with `grep -rE '^\s*#\[(test|gpui::test)' crates --include='*.rs'`. It counts functions marked as tests, not a run: some tests exist only on one operating system (`cfg(unix)` or `cfg(windows)`), and the ignored benchmarks are included, so the number that a run reports is different on each system. The last Rust test count recorded in the reports is 2,733 tests on the merge result at the end of the fix round after iteration 3 ([report](../project/iterations/fix-round-iteration-3.md), the last row of its table, "Tests" column; the report says these counts are what the main agent recorded for each merge result). The reports of 0.4.0, 0.4.1, 0.5.0 and 0.5.1 record no run count, so none is quoted for them. The Python tooling has 452 test functions in `tools/` and `packaging/` (counted with `grep -rE '^\s*def test_' tools packaging --include='*.py'`).

## Allocation-bound tests

The project cares about memory and about work per frame, so some tests fix a **bound** on how many allocations an operation makes, rather than checking a result. A test binary installs a counting allocator as its global allocator (the shared one is in `crates/gitmedussa-core/tests/counting/`). It counts per thread, so that the harness and other tests running at the same time do not add to the number. The test runs a warm-up, then counts the allocations of the operation it measures and asserts that the count stays under a literal bound.

Two kinds of bound exist:

- **Zero.** A frame that hits the caches allocates nothing (for example, the word marks of a diff in `diff_alloc.rs`), and the core's reads allocate nothing.
- **A ceiling set from measurement.** GPUI itself allocates while it builds and draws a frame, so a whole redraw cannot be asserted to be free. `tests/graph_alloc.rs` instead fixes a bound on one full-window redraw (500 commits, in the wide and the compact layout), so that anything added to the graph's drawing that adds work per frame fails a test. In fix round 0.5.1, an independent count with this test showed that one redraw of the wide layout had grown from 2,641 allocations in 0.5.0 to 2,715 (the new side panels had added 72 of them), and that the icon painter rebuilt its shapes on every frame, which had cost 257 even in 0.5.0. A job cached the shapes and brought the count to 2,459 ([the record](../design/notes/icon-cache-and-panel-controls.md)). The [report of the round](../project/iterations/fix-round-0-5-1.md) also admits that the bounds of `graph_alloc.rs` were set from measurement after the code was written, not as a failing test first.

## The orphan check

Many tests start a fake `git` program. A fake that outlives its test binary would pile up processes on a developer's machine and on a runner. The fakes end by themselves when their parent is gone, and `tools/check-test-orphans.sh` proves it: after a test run it looks for processes whose command line names a fixture folder (`gitmedussa-test-<pid>-...` or `gitmedussa-compute-<pid>-...`) whose owning test binary no longer exists, waits a few seconds for stragglers, and fails if any remain. It counts only fixtures of a test binary that is gone, so it is safe beside another test run on the same machine. It works on macOS and Linux only; CI skips it on Windows. `tools/test-check-test-orphans.sh` tests the check itself.

## The benchmark in brief

Speed is a requirement, not a hope, and it is measured separately from the tests: there are no timing checks in CI. At the end of each iteration the main agent runs `tools/bench/bench-mac.sh` on the maintainer's Mac against a synthetic repository of 100,000 commits. The released binary measures itself through its `--bench` modes, and three gates (first rows drawn, idle memory, memory growth while scrolling) decide whether the iteration passes. The rules, the data and the results are in [Performance](../performance/overview.md); the exact run conditions are in [how an iteration runs](../project/iteration-process.md#speed-gates-and-the-benchmark).
