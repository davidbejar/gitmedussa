# Checking `SKILL.md` against the pinned GPUI

`SKILL.md` was written in the GPUI repository and copied unmodified (see [NOTICE.md](NOTICE.md)) at our
GPUI pin, `8033604e6b36262fd4548998ff5d0091d824ff37` (2026-12-29), so there is no version drift. What
follows are the places where the text is imprecise or does not apply to gitMedussa, each checked
against the source in `~/.cargo/git/checkouts/gpui-*/8033604/crates/` on 2026-12-30. The macro
arguments, parameter types and environment variables of the skill were each read in the source (next
section); the diagnosis advice and the debugging workflow were not tested by running anything.

The older copy of the skill was wrong in two places that are now right, because GPUI changed: the test
contexts have `cx.advance_clock(..)` and `cx.background_executor()`. Its `ZED_HEADLESS` is now
`GPUI_HEADLESS`.

How to use the two skills together: read `SKILL.md` for the seed, iteration and parking behaviour
of `#[gpui::test]`; read this file for corrections; read `../gpui-rules/reference/testing-pattern.md`
for how gitMedussa writes UI tests.

## Confirmed as written

- Test macro arguments and which parameters each kind of test accepts:
  `gpui_macros/src/test.rs` (`Args::parse`, `generate_test_function`). Async tests take
  `BackgroundExecutor` and `StdRng`; sync tests take `&App`, `&mut App`, `StdRng`; both take
  `&TestAppContext` or `&mut TestAppContext` (the macro looks only at the type name behind the
  reference, so both spellings work, and a test may take several contexts).
- `SEED`, `ITERATIONS`: `gpui/src/seeds.rs` (`calculate_seeds`). `PENDING_TRACES` (`1` or `true`) and
  `DEBUG_SCHEDULER`: `gpui_scheduler/src/test_scheduler.rs`. `GPUI_RUN_UNTIL_PARKED_LOG=1`:
  `gpui/src/test/executor.rs` (`allow_parking`).
- `#[gpui::property_test]` exists (`gpui_macros/src/gpui_macros.rs`) and `SEED` also fixes its
  scheduler seed (`gpui/src/test.rs`: `seed_strategy`, `apply_seed_to_proptest_config`).
- "Parking forbidden" is a panic from the test scheduler when nothing can run and the test is not
  allowed to park (`gpui_scheduler/src/test_scheduler.rs`: `park`); `PENDING_TRACES=1` adds the traces.
- `cx.advance_clock(duration)` and `cx.background_executor()` on `TestAppContext`, and on
  `VisualTestContext` through it (`gpui/src/app/test_context.rs`). The same `advance_clock`, `tick` and
  `run_until_parked` on an executor are deprecated.
- The leak checks do nothing unless leak detection is compiled in (`gpui/src/app/entity_map.rs`), which
  the product's manifest does not ask for.

## Inaccurate or imprecise in `SKILL.md`

1. **A missing `cx.advance_clock(..)` rarely shows as `Parking forbidden`.** The panic is raised only by
   `TestScheduler::park`, reached from `block_until` (which runs an async test body and blocking waits),
   and `park` first jumps the clock to the next pending timer when parking is forbidden
   (`advance_clock_to_next_timer`). So a forgotten clock advance usually shows as a stale assertion (the
   timer never fired), not as a panic; a panic means nothing can run and no timer is pending (a receiver
   or outside work that never arrives).
2. **`run_until_parked` does not move the clock, and draws nothing.** It runs what is ready
   (`TestScheduler::run`), and fires only timers that are already due. `advance_clock(d)` moves the clock
   and runs tasks as their timers expire, so a second `run_until_parked` after it is seldom needed; one
   **before** it is needed when the task that starts the timer has not run yet. Neither delivers a frame:
   see rule X6 of `../gpui-rules/SKILL.md`, which `SKILL.md` does not mention at all.
3. **`RUST_LOG`: "when the test initializes logging".** `#[gpui::test]` now installs `env_logger` by itself
   (`gpui/src/test.rs`: `init_logger`), showing errors only unless `RUST_LOG` says more. A test that calls
   `env_logger::init()` panics, because there is a logger already.
4. **`GPUI_RUN_UNTIL_PARKED_LOG=1` logs through `log::warn!`**, so it shows nothing unless `RUST_LOG=warn`
   (or more) is set too.
5. **`GPUI_HEADLESS=1` only matters on Linux and FreeBSD** (`gpui_platform_linux/src/linux.rs`). It does
   nothing on macOS or Windows, where tests use `TestPlatform` anyway.
6. **`failing seed: N` is printed only when more than one seed runs** (`gpui/src/test.rs`:
   `run_test`, guarded by `is_multiple_runs`). A single-seed run just panics; there is no seed to
   copy, because it is the default `0`, the one given in the attribute, or `$SEED`.
7. **Seed arithmetic.** `seeds(..)` and `seed = N` overwrite each other instead of adding up
   (`Args::parse` assigns). With the default `iterations`, giving explicit seeds drops the default
   seed `0` (`gpui/src/seeds.rs`: `iterations == 1 && !explicit_seeds.is_empty()`), so
   `#[gpui::test(seed = 10)]` runs only seed 10. `SEED` set in the environment ignores explicit
   seeds, as `SKILL.md` says, and runs `SEED..SEED+iterations`.
8. **`on_failure`** takes the path of a function with no arguments (`Option<fn()>` in
   `gpui/src/test.rs`: `run_test`), not a function that receives the panic.
9. **"Avoid real-time timers"** is right about what the scheduler can see (it owns its own clock); no
   test was run here to show the failure.

## Does not apply to gitMedussa as written

- The dev-dependency in "Setup" names a `version`. We depend by git `rev` (rule T1): see the manifest
  lines in `../gpui-rules/reference/testing-pattern.md`.
- The commands take our own crate names; `cargo` may need its full path on the maintainer's machine.
- A test with a `StdRng` argument needs a dependency named `rand` in its crate (the macro expands to
  `::rand::SeedableRng`).
- Tests that use `debug_selector` / `debug_bounds` must run in the debug profile with
  `test-support` on (see `../gpui-rules/SKILL.md`, testing section).
- The skill does not cover input simulation (`simulate_click`, `simulate_keystrokes`,
  `debug_bounds`) nor the delivery of frames, which is what our UI tests mostly deal with. Nor does it
  know the product's own window context (rule X9). That is in
  `../gpui-rules/reference/testing-pattern.md`.
- `gpui/examples/testing.rs` and `gpui/examples/view_example/example_tests.rs` are small, current
  examples of tests that the skill does not mention. How gitMedussa's tests wait for the product's
  window is in `../gpui-rules/reference/testing-pattern.md` ("Opening the product's window in a test").
