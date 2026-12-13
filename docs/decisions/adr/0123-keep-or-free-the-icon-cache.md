# ADR-0123: Open question: keep the icon cache at 256 shapes, free it after idle, or raise the bound

| Field | Value |
|---|---|
| Status | Open |
| Date | 2026-12-13 |
| Decided by | Not decided: an open question for the maintainer |
| Area | Performance |
| Applies from | Fix round 0.5.1 |

This record holds an open question of fix round 0.5.1: whether the icon cache keeps its bound of 256 shapes and is never freed while the application rests. Nothing is decided; the round kept the conservative choice it built.

## Context

Fix round 0.5.1 built the icon shapes once and reused them, so that a redraw of the window allocates less than in 0.5.0 (merge `07859676`). The cache has a fixed bound. The round's close-out listed the question below among the open points for the maintainer, with the words "All of these are open. Nobody but the maintainer decides them."

## Options considered

From the open point:

- **Keep** the cache as built.
- **Free it after idle**: a timer, which goes against the rule of nothing running at rest.
- **Raise the bound.**

## Decision

Not decided. Open point 10 of fix round 0.5.1:

> 10. *The icon cache holds up to 256 shapes (about 590 KB at worst, 50 to 150 KB in a normal session) and nothing frees it when scrolling stops; a frame with more than about 130 icons rebuilds some each frame.* Keep, or free it after idle (a timer, against the rule of nothing running at rest), or raise the bound.

## Consequences

- Until the maintainer answers, the cache keeps its bound of 256 shapes and is not freed at rest.

## As built

[`crates/gitmedussa/src/shell/left_panel/icons.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/left_panel/icons.rs): the cache and its test bound (`BOUND`, 256). The round's report: [Fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md).

## Related

- [ADR-0001](0001-put-speed-first-then-the-interface-then-one-codebase.md) (memory first), [ADR-0124](0124-stacked-letters-of-the-collapsed-strips.md) (the other allocation question of the round).

Source: Roadmap, fix round 0.5.1, open point 10. This was not in the old decisions file; it is taken from the roadmap. That section is now the page [Fix round 0.5.1](../../project/iterations/fix-round-0-5-1.md#open-points-for-the-maintainer-fix-round-051).
