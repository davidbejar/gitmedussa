# DES-0089: The right panel opens and closes in one frame, with no slide animation

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Fix round after iteration 3 (settled before iteration 4) |

## Context

When the collapsible right panel was decided, the maintainer chose to have it change instantly, with the remark "We may put slide in iteration 4 if I observe it being too ugly" ([DES-0076](0076-right-panel-collapsible.md)). The question came back in the interview for iteration 4.

## Options considered

The record quotes the maintainer's answer about "Number 2", the slide; the full list of options is not recorded.

## Decision

Right panel slide animation: Not built. "Number 2 is not needed, to me it looks good as it is, and is fast, which is normally a priority in this project." The panel keeps changing in one frame.

## Consequences

No animation runs when the panel opens or closes.

## As built

The panel is [`shell/right_panel.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/right_panel.rs). See [panels and layout](../../guide/panels-and-layout.md).

## Related

- [DES-0076: The right panel collapses to a thin "Details" strip when nothing is selected](0076-right-panel-collapsible.md)
- [DES-0004: gitMedussa stays lightning fast at about 100,000 commits and hundreds of branches](0004-performance-target.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Right panel slide animation". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
