# ADR-0098: Move the GPUI pin past the display-sleep fix

| Field | Value |
|---|---|
| Status | Amended by [ADR-0132](0132-round-0-6-2-moves-gpui-and-the-dependencies.md) (the pinned commit); parts are working choices, marked in the Decision |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Fix round after iteration 3 (0.3.1) |

This record moves the GPUI pin to the smallest Zed commit that contains the fix for a macOS window that stops drawing after an external display sleeps and wakes, with what that move forces.

## Context

GPUI is pinned to one Zed commit ([ADR-0040](0040-pin-gpui-to-one-zed-commit.md)). The pinned commit sat before an upstream fix for a macOS window that can stop drawing after an external display sleeps and wakes. On 2026-12-09 the maintainer chose to move the pin in the fix round with the full tests and no extra benchmark run (item 2 of [ADR-0096](0096-answer-iteration-3s-open-questions.md)). The move turned out to force more work: every commit with the fix also changes how a window opens.

## Options considered

The maintainer chose "Do it now, larger package"; the other options offered are not recorded. On 2026-12-09 the option taken had been a smaller move without a benchmark.

## Decision

On 2026-12-10 the maintainer chose the option "Do it now, larger package". That option was put to
him as including a benchmark run before and after, by the main agent. The pin moves past the
upstream fix for a macOS window that stops drawing after an external display sleeps and wakes, in
the fix round, with what that forces: the product opens its window asynchronously and the test
helpers are reworked.

- The pin is Zed commit `0b8d056a5f11bb26f25ab3370523102612b20d84` (2026-12-05), "gpui_macos:
  Rebuild the view's display link when a window becomes visible (#67878)": the smallest commit that
  contains the fix. `spikes/` keeps the old pin.
- Every commit with the fix also contains #66285: `App::open_window` returns a `Task` and opens the
  window when that task runs. The product's `open_main_window*` return that task.
- Working choice of the package's author, not a decision of the maintainer: what the application
  wires to the window handle (the first-frame line, the Git silence watch, the bench, the diff
  demo, activation) runs in a defer registered by the open's build closure, in the open's own
  update, after its first draw, in the same turn of the main queue. Awaiting the task, as Zed's own
  call sites do, would add one more turn.
- Dependencies, all through GPUI: `chrono`, `iana-time-zone` and `iana-time-zone-haiku` are gone;
  `jiff`, `jiff-core`, `jiff-static`, `jiff-tzdb` and `jiff-tzdb-platform` are new; `taffy` moves
  from 0.15.0 to 0.16.1. No direct dependency changes.

## Consequences

- The product opens its main window asynchronously, and the test helpers were reworked.
- `spikes/` keeps the old pin ([ADR-0020](0020-keep-probe-code-as-frozen-reference.md)).
- Three GPUI dependencies left and five came in, with no change to the product's own direct dependencies.

## As built

[`Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.toml) (`rev = "0b8d056a5f11bb26f25ab3370523102612b20d84"`); the window opening is in [`crates/gitmedussa/src/graph/wiring.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/wiring.rs). See [The interface on GPUI](../../architecture/ui-gpui.md).

## Related

- Amends [ADR-0040](0040-pin-gpui-to-one-zed-commit.md); replaces item 2 of [ADR-0096](0096-answer-iteration-3s-open-questions.md).
- Amended by [ADR-0132](0132-round-0-6-2-moves-gpui-and-the-dependencies.md): the pin moved to a commit of zed-industries/gpui; the asynchronous window open stands.

Moved from the old decisions file: Decision of 2026-12-10: the GPUI pin. The [source map](source-map.md) lists where every part of that file went.
