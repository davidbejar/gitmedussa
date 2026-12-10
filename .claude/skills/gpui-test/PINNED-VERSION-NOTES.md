# Checking `SKILL.md` against the pinned GPUI

`SKILL.md` was written in the Zed repository and copied unmodified (see [NOTICE.md](NOTICE.md)).
It is byte-identical at our GPUI pin (`0b8d056a5f11bb26f25ab3370523102612b20d84`, since 2026-12-10)
and at the commit it was first copied from (`7ac54b3`), so there is no version drift. What follows
are the places where the text is imprecise, written for Zed's own workspace, or does not apply to
gitMedussa, each checked against the source in `~/.cargo/git/checkouts/zed-*/0b8d056/crates/`
(re-read item by item on 2026-12-10 after the pin move; every item still holds). The macro arguments, parameter types and
environment variables of the skill were each read in the source (next section); the diagnosis advice
and the debugging workflow were not tested by running anything.

How to use the two skills together: read `SKILL.md` for the seed, iteration and parking behaviour
of `#[gpui::test]`; read this file for corrections; read `../gpui-rules/reference/testing-pattern.md`
for how gitMedussa writes UI tests.

## Confirmed as written

- Test macro arguments and which parameters each kind of test accepts:
  `gpui_macros/src/test.rs` (`Args::parse`, `generate_test_function`). Async tests take
  `BackgroundExecutor` and `StdRng`; sync tests take `&App`, `&mut App`, `StdRng`; both take
  `&TestAppContext` or `&mut TestAppContext` (the macro looks only at the type name behind the
  reference, so both spellings work, and a test may take several contexts).
- `SEED`, `ITERATIONS`, `PENDING_TRACES` (`1` or `true`), `GPUI_RUN_UNTIL_PARKED_LOG=1`,
  `DEBUG_SCHEDULER`, `SCHEDULER_NONINTERACTIVE`: `gpui/src/seeds.rs` (`calculate_seeds`),
  `gpui/src/platform/test/dispatcher.rs` (`TestDispatcher::new`), `scheduler/src/test_scheduler.rs`.
- `#[gpui::property_test]` exists (`gpui_macros/src/gpui_macros.rs`) and `SEED` also fixes its
  scheduler seed (`gpui/src/test.rs`: `seed_strategy`, `apply_seed_to_proptest_config`).
- "Parking forbidden" is a panic from the test scheduler when nothing can run and the test is not
  allowed to park (`scheduler/src/test_scheduler.rs`); `PENDING_TRACES=1` adds the traces.

## Inaccurate or imprecise in `SKILL.md`

1. **`cx.advance_clock(...)` does not exist on the test contexts.** The "missing
   `cx.advance_clock(...)`" bullet and the debounce advice name a method that
   `TestAppContext` and `VisualTestContext` do not have (`gpui/src/app/test_context.rs`). The
   method is on the executor: `cx.executor().advance_clock(duration)`
   (`gpui/src/executor.rs`: `BackgroundExecutor::advance_clock`; used that way in
   `test_context.rs` at the `advance_clock_by` helper). `TestApp::advance_clock`
   (`app/test_app.rs`) and `VisualTestAppContext::advance_clock` do exist, but they are other types.
2. **`run_until_parked` does not move the clock.** The doc comment on
   `BackgroundExecutor::run_until_parked` says it advances to the next timer, but the code calls
   `TestScheduler::run`, which loops over `step()`, and `step()` only fires timers that are already
   due (`scheduler/src/test_scheduler.rs`: `run`, `step_filtered`; `TestDispatcher::run_until_parked`
   in `platform/test/dispatcher.rs` is `while self.tick(false) {}`). `run_with_clock_advancement`
   is the variant that jumps ahead, and `run_until_parked` does not call it. So for debounced or
   timed work: advance the clock first, then `run_until_parked`. `SKILL.md` lists a missing clock
   advance as a cause of `Parking forbidden`; at the pin that is unlikely. `Parking forbidden` is
   raised only by `TestScheduler::park`, reached from `block_until` (which runs an async test body
   and blocking waits), and `block_until` first jumps the clock to the next pending timer when
   parking is forbidden (`advance_clock_to_next_timer`). So a forgotten clock advance usually shows
   as a stale assertion after `run_until_parked` (the timer never fired), not as a panic; a panic
   means nothing can run and no timer is pending (a receiver or outside work that never arrives).
   (Added by the independent review, read in `scheduler/src/test_scheduler.rs`: `block_until`,
   `park`.)
3. **`cx.background_executor().timer(..)` on `TestAppContext`.** `TestAppContext` has no
   `background_executor()` method, only a public (doc-hidden) field `background_executor` and the
   method `executor()` (`app/test_context.rs`). Inside tests, write
   `cx.background_executor.timer(d)` or `cx.executor().timer(d)` on the test context; the
   `cx.background_executor().timer(d)` form is for `App`, `Context` and `AsyncApp`. Zed's own
   `AGENTS.md` notes the field form. `BackgroundExecutor::timer` is in `executor.rs`.
4. **"Avoid `smol::Timer::after`"**: stated by Zed's `AGENTS.md` and consistent with how the test
   scheduler owns its clock (`TestScheduler` has its own `TestClock`); I did not run a test to
   prove the failure. Treat it as Zed's rule, not as something verified here.
5. **`ZED_HEADLESS=1` only matters on Linux and FreeBSD.** Its readers in the pinned tree are
   `guess_compositor` in `gpui/src/platform.rs`, compiled for `target_os = "linux"` and
   `"freebsd"` only, and `current_platform` in `gpui_linux/src/linux.rs`. It does nothing on macOS or Windows, where tests use `TestPlatform` anyway.
6. **`failing seed: N` is printed only when more than one seed runs** (`gpui/src/test.rs`:
   `run_test`, guarded by `is_multiple_runs`). A single-seed run just panics; there is no seed to
   copy, because it is the default `0`, the one given in the attribute, or `$SEED`.
7. **Seed arithmetic.** `seeds(..)` and `seed = N` overwrite each other instead of adding up
   (`Args::parse` assigns). With the default `iterations`, giving explicit seeds drops the default
   seed `0` (`gpui/src/seeds.rs`: `seeds`: `iterations == 1 && !explicit_seeds.is_empty()`), so
   `#[gpui::test(seed = 10)]` runs only seed 10. `SEED` set in the environment ignores explicit
   seeds, as `SKILL.md` says, and runs `SEED..SEED+iterations`.
8. **`GPUI_RUN_UNTIL_PARKED_LOG=1` logs through `log::warn!`** (`executor.rs`: `allow_parking`),
   so nothing is visible unless the test installed a logger.
9. **`on_failure`** takes the path of a function with no arguments (`Option<fn()>` in
   `gpui/src/test.rs`: `run_test`), not a function that receives the panic.

## Does not apply to gitMedussa as written

- The commands are `cargo -q test -p <crate-name> <test_name>` (the skill names `cargo nextest` only
  as another runner), with crate names of Zed's workspace. Use our own crate names; the environment
  variables are the same.
- `#[gpui::test]` needs `gpui` with feature `test-support` as a **dev-dependency**, and a
  dependency named `rand` in the crate that uses `StdRng` arguments (the macro expands to
  `rand::SeedableRng::seed_from_u64`). The probe's `Cargo.toml` shows the dev-dependency form.
- Tests that use `debug_selector` / `debug_bounds` must run in the debug profile with
  `test-support` on (see `../gpui-rules/SKILL.md`, testing section).
- The skill does not cover input simulation (`simulate_click`, `simulate_keystrokes`,
  `debug_bounds`), which is what our UI tests mostly use. That is in
  `../gpui-rules/reference/testing-pattern.md`.
- `gpui/examples/testing.rs` and `gpui/examples/view_example/example_tests.rs` are small, current
  examples of tests that the skill does not mention. At this pin `testing.rs` awaits
  `cx.open_window(..)`, which now returns a `Task`; the test context's own `add_window*` still open
  synchronously. How gitMedussa's tests wait for the product's window is in
  `../gpui-rules/reference/testing-pattern.md` ("Opening the product's window in a test").
