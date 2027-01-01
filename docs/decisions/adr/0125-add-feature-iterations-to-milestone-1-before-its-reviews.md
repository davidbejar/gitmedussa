# ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | After the documentation push (version 0.5.1) |

This record adds further feature iterations to milestone 1, after iteration 5 and its fix round and before the code review and documentation iterations, and places twelve topics in them.

## Context

Milestone 1 is the read-only viewer. It was planned in iterations 0 to 5 ([ADR-0024](0024-build-milestone-1-as-a-read-only-viewer.md)), followed by one or more iterations of code review and documentation ([ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md)). Iteration 5 and fix round 0.5.1 are done, and the documentation push of 2026-12-13 is merged (pull request 30). On 2026-12-13 the maintainer went through the read-only features of early GitKraken that 0.5.1 does not have ([research](../../research/early-gitkraken-features-and-design.md)).

The reason the maintainer gave: these features only read, the same reason that moved file history and blame from milestone 4 into milestone 1.

## Options considered

The record names no alternatives.

## Decision

Milestone 1 gets further feature iterations before its code review and documentation iterations. The maintainer said "iterations", in the plural. They hold these topics:

1. A diff between two or more commits selected in the graph ([DES-0137](../design/0137-multi-commit-diff-in-milestone-1.md)).
2. Hiding or soloing a branch in the graph, with "Show all" ([DES-0138](../design/0138-hide-and-solo-branches-in-milestone-1.md)).
3. Graph keys: J and K, and jumps to the first and the last commit ([DES-0139](../design/0139-graph-keys-in-milestone-1.md)).
4. The author's name on hovering an avatar ([DES-0140](../design/0140-author-name-on-avatar-hover-in-milestone-1.md)).
5. Arrow keys that move between the files of a commit ([DES-0141](../design/0141-arrow-keys-between-files-in-milestone-1.md)).
6. "View all files" of a past commit ([DES-0142](../design/0142-view-all-files-in-milestone-1.md)).
7. A configurable tab width in diffs ([DES-0143](../design/0143-diff-tab-width-in-milestone-1.md)).
8. Copying a selection from the file view ([DES-0144](../design/0144-copy-selection-from-file-view-in-milestone-1.md)).
9. Interface zoom ([DES-0145](../design/0145-interface-zoom-in-milestone-1.md)).
10. The window's size and position remembered between launches ([DES-0146](../design/0146-window-size-and-position-remembered-in-milestone-1.md)).
11. "Open file" and "Show in Finder" in a file's right-click menu ([DES-0147](../design/0147-open-file-and-show-in-finder-in-milestone-1.md)).
12. The default window's layout, a topic to resolve: the default window opens in the compact graph layout ([DES-0148](../design/0148-open-default-window-layout.md), open).

Not decided: how many further feature iterations there are, how the topics are split between them, and their order. These are settled in the interview that precedes each iteration ([ADR-0074](0074-interview-through-the-question-dialog.md)).

## Consequences

- The order of milestone 1 becomes: the further feature iterations, then the code review and documentation iterations with the security pass, then the maintainer's trial on the Mac and in the Windows virtual machine, then version 1.0.0 ([ADR-0126](0126-number-the-first-further-feature-iteration-0-6-0.md)).
- The sentence "Milestone 1 is built in iterations 0 to 5" of [ADR-0024](0024-build-milestone-1-as-a-read-only-viewer.md) no longer holds; that record is amended by this one. The rest of it, the four milestones and the rule that milestone 1 never writes, stands.
- The code review and documentation iterations still close milestone 1 ([ADR-0075](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md)); they now come after the further feature iterations.
- Eleven other features were placed after milestone 1, with no milestone chosen ([DES-0149](../design/0149-read-only-features-after-milestone-1.md)).

## As built

The first of the further feature iterations, iteration 6, is built: 0.6.0 was released on 2026-12-16 (tag `v0.6.0`). The second, version 0.7.0, is not built.

## Related

- [ADR-0024: Build in four milestones, starting with a read-only viewer](0024-build-milestone-1-as-a-read-only-viewer.md), which this record amends
- [ADR-0075: Add code review and documentation iterations, with a security pass, before milestone 1 is complete](0075-hold-review-and-documentation-iterations-before-milestone-1-ends.md)
- [ADR-0126: The first further feature iteration of milestone 1 is version 0.6.0; 1.0.0 comes after the reviews](0126-number-the-first-further-feature-iteration-0-6-0.md)
- [DES-0069: Milestone 1 ends with one or more iterations of code review and documentation](../design/0069-closing-milestone-1.md)
- The [roadmap](../../project/roadmap.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator. The maintainer's exact words were not written down, apart from the word "iterations"; the decision is given here as the orchestrator relayed it.
