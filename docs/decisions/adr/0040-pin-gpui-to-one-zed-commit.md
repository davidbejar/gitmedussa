# ADR-0040: Pin GPUI to one Zed commit

| Field | Value |
|---|---|
| Status | Amended by [ADR-0098](0098-move-the-gpui-pin-past-the-display-sleep-fix.md) and [ADR-0132](0132-round-0-6-2-moves-gpui-and-the-dependencies.md) |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Iteration 1 |

This record pins the GPUI dependency to one exact Zed commit, so that a GPUI change never arrives by accident.

## Context

The stack research found the crates.io release of GPUI stale and concluded that "A GPUI app would track a git revision"; GPUI's README promises "often breaking changes" ([ADR-0022](0022-use-gpui-for-the-interface.md)). The GPUI rules skill is checked against one GPUI source ([ADR-0032](0032-give-agents-rust-analyzer-and-gpui-skills.md)).

## Options considered

The record names no alternatives. The pin was first an iteration 0 working choice ("in use, not decided", commit `1f6f1704`), then decided at the interview of 2026-12-04.

## Decision

> The GPUI pin stays on the Zed commit in use, `7ac54b354902618be46dccf90c06edffdf0b87dd`, the same as the probe. Moved on 2026-12-10 to `0b8d056a5f11bb26f25ab3370523102612b20d84`: see "Decision of 2026-12-10 (fix round after iteration 3): the GPUI pin" at the end.

That later section is [ADR-0098](0098-move-the-gpui-pin-past-the-display-sleep-fix.md).

## Consequences

- An upstream fix for a macOS window that stops drawing after a display sleeps came after the pin; moving past it is [ADR-0098](0098-move-the-gpui-pin-past-the-display-sleep-fix.md).

## As built

[`Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.toml) names `gpui` and `gpui_platform` by `rev`. See [The interface on GPUI](../../architecture/ui-gpui.md).

## Related

- Amended by [ADR-0098](0098-move-the-gpui-pin-past-the-display-sleep-fix.md) and [ADR-0132](0132-round-0-6-2-moves-gpui-and-the-dependencies.md) (the pin is now a commit of zed-industries/gpui); [ADR-0039](0039-build-the-ui-parts-ourselves-on-gpui.md).

Moved from the old decisions file: Decided table, row "GPUI pin". The [source map](source-map.md) lists where every part of that file went.
