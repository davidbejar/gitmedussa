# DES-0009: gitMedussa is pure Git, with no accounts or sign-in

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Features |
| Applies from | The design round, before iteration 0 |

## Context

Early GitKraken made an account mandatory from version 1.5 (July 2016), and integrated with hosting services (GitHub, Bitbucket, later GitLab) for pull requests. The research records that users later cited the mandatory account against it ([research](../../research/early-gitkraken-features-and-design.md)).

## Options considered

The record names no alternatives.

## Decision

Integrations: Pure Git with no accounts or sign-in: any remote through the user's existing Git credentials and SSH keys. Hosting integration (pull requests and similar) is a later roadmap item.

## Consequences

gitMedussa never asks for a password, a token or a login of its own. Whatever the user's Git can reach, gitMedussa can reach, with the same credentials. Pull requests and other hosting features are not designed for milestone 1.

## As built

Version 0.5.1 only reads repositories. Its code has no network code, and every Git run it starts is told not to use the network. The one link out is the GitHub address in the About card, opened in the browser on a click ([DES-0093: The version is shown in an About card with the logo, the name, the version line and a link](0093-about-dialog.md)). How the application handles your data is in [data handling](../../security/data-handling.md).

## Related

- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the former design decisions file, section "Feature vision", row "Integrations". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
