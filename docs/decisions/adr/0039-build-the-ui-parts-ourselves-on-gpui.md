# ADR-0039: Build the UI parts ourselves on GPUI; do not adopt `gpui-component`

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Iteration 1 |

This record builds gitMedussa's UI parts ourselves on Zed's GPUI and does not adopt `gpui-component`.

## Context

The trial of `gpui-component` ([ADR-0030](0030-trial-gpui-component-before-adopting-it.md)) measured it against an empty GPUI window. The proposed rule for "small cost" was at most about 10 MB more idle memory, 30 ms more start-up and 5 MB more binary.

## Options considered

- **Adopt `gpui-component`.** For: ready text input, menu, scrollbar and virtual list. Against: about +177 ms start-up, +11 to 17 MB idle memory and +12.7 MB stripped binary, outside all three limits; it pins its own GPUI from crates.io (`gpui-pre =0.3.15`).
- **Build our own parts** on Zed's GPUI (taken).

## Decision

> UI parts are built by us on Zed's GPUI. `gpui-component` is not adopted: the trial put it outside all three limits (start-up, idle memory, binary size), see `spikes/trial-gpui-component/NOTES.md`.

## Consequences

- The product builds its own lists, scrollbars, menus, text input and diff view.
- The product pins GPUI from Zed's repository, not the library's crates.io snapshot ([ADR-0040](0040-pin-gpui-to-one-zed-commit.md)).

## As built

[`spikes/trial-gpui-component/NOTES.md`](https://github.com/davidbejar/gitmedussa/blob/main/spikes/trial-gpui-component/NOTES.md) holds the trial. The product's own parts are in [`crates/gitmedussa/src`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src); see [The interface on GPUI](../../architecture/ui-gpui.md).

## Related

- Outcome of [ADR-0030](0030-trial-gpui-component-before-adopting-it.md); [ADR-0040](0040-pin-gpui-to-one-zed-commit.md).

Moved from the old decisions file: Decided table, row "UI parts". The [source map](source-map.md) lists where every part of that file went.
