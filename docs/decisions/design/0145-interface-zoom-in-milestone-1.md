# DES-0145: Interface zoom is placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 (design decided 2027-01-01) |
| Decided by | The maintainer (the design: interview for iteration 7, 2027-01-01) |
| Area | Layout |
| Applies from | The second further feature iteration (version 0.7.0, [ADR-0127](../adr/0127-number-the-second-further-feature-iteration-0-7-0.md)) |

## Context

Early GitKraken 1.3.0 (9 May 2016) brought UI zoom; its January 2017 shortcut list has Cmd+= / Cmd+- / Cmd+0 to zoom in, zoom out and reset, with Ctrl equivalents on Windows ([research](../../research/early-gitkraken-features-and-design.md)). gitMedussa 0.5.1 has no zoom ([What is not there yet](../../guide/limits.md#look-and-comfort)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

Milestone 1 gets zoom of the whole interface.

Decided on 2027-01-01: "10 % steps, 70 to 200 %, remembered". Zoom is changed with Cmd/Ctrl + =, - and 0, from the View menu and from the command palette; the level is shown briefly when it changes, and is remembered. On what scales, the maintainer chose "Panels scale with the zoom; the window does not" ([ADR-0137](../adr/0137-zoom-scales-the-panels-not-the-window.md)).

## Later decision (2027-01-01)

Decided later the same day, after a probe found that the pinned GPUI has no zoom of the interface:

- **Route.** The main agent recommended a zoom factor in the product, built in a package alone after the other feature lanes; the alternatives were a patch to GPUI or moving zoom out of 0.7.0. The maintainer answered, in their own words: "i follow your recommendation. Don't move zoom out of 0.7.0, cap the zoom where the panels stop fitting, if the minimum is 100% so be it, zoom only magnifies, if it can go lower, then good too." Zoom is to be a factor in the product, with no GPUI fork, and it stays in 0.7.0.
- **Cap.** The zoom is to be capped at the largest level at which the open panels fit the current window (the main agent's reading of the sentence quoted).
- **Limits.** This amends "70 to 200 %" above. 200 % stays the upper limit, subject to the cap. The main agent's reading of the sentence quoted: levels below 100 % are wanted only if they come without trouble, so the lower limit is 70 % if that is feasible, else 100 %.
- **Controls.** The maintainer chose "Also a clickable percentage". On both systems: keyboard shortcuts and the command palette; the percentage in the status bar is to show the real level, and a click on it is to open a small menu with Zoom in, Zoom out and Actual size. macOS is also to have the View menu items. Windows has no menu bar ([ADR-0062](../adr/0062-use-the-native-menu-bar-on-macos-only.md)).

Open question for the maintainer: the decision above says the level is shown briefly when it changes, and the later answer on the controls puts the level in the status bar without saying whether the brief display stays. It is not decided.

## Consequences

The design was decided in the interview of 2027-01-01 and is stated above. It is planned for [iteration 7](../../project/iterations/iteration-7.md).

## As built

Not built.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.

The decisions of 2027-01-01 are from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them. The quoted words are the chosen options' labels; the rest is the text of those options in the main agent's words. The other options offered in the question dialog are not recorded here.

Of the later decision, the answer on the route, cap and limits was given as text, and the one on the controls in the question dialog, as the orchestrator relayed them.
