# DES-0093: The version is shown in an About card with the logo, the name, the version line and a link

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Features |
| Applies from | Fix round after iteration 4 (version 0.4.1) |

## Context

On 2026-12-11 the product got versions: iteration 4 is 0.4.0, its fix round 0.4.1. A user needs to see which version and which build they run. Decided by the maintainer on 2026-12-11.

## Options considered

The record names no alternatives.

## Decision

About dialog: The application shows its version in an About dialog: a card inside the main window, on the overlay layer the finder uses. It holds the logo, the name gitMedussa, the version line and a link to the GitHub repository. No author. The version line reads "Version 0.4.1 (e7dfba7)": the version and the short commit of the build.

## Consequences

The card is not a separate window. The details of its build are in [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md).

## As built

In 0.5.1 the line reads the current version and commit in the same form ([`about.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/about.rs), [`version.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/version.rs)). See the [tour](../../guide/tour.md).

## Related

- [DES-0094: About is reached from the Mac's application menu and from a finder command on both systems](0094-reaching-about.md)
- [DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it](0098-about-dialog-working-choices.md)
- [DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](0016-logo-concept-d.md)

Source: the former design decisions file, section "Fix round after iteration 4 (0.4.1): About, search arrows, saved root", row "About dialog". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
