# DES-0021: A repository is opened with the system folder picker, from a welcome screen, or by a path on the command line

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Interaction |
| Applies from | Iteration 1 |

## Context

Iteration 1 had to let the user point gitMedussa at a repository before anything else could be shown. Early GitKraken used a full-window Open, Clone and Init view ([research](../../research/early-gitkraken-features-and-design.md)); cloning and creating repositories write to disk and are outside milestone 1.

## Options considered

The record names no alternatives. Drag and drop of a folder was left out "yet".

## Decision

Opening a repository: With the system folder picker, from a welcome screen, or by a path on the command line. No drag and drop yet.

## Consequences

The welcome screen is the first thing a new user sees. Ways to open another repository from a running window came in iteration 2 ([DES-0030: Another repository is opened from File > Open Repository, Cmd+O / Ctrl+O or the "+" beside the tab](0030-opening-another-repository.md)).

## As built

The welcome screen has an "Open repository" button that opens the system folder picker ([`shell/welcome.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/welcome.rs)); `gitmedussa <folder>` opens a folder from the command line. Dropping a folder on the window does nothing. See [installing gitMedussa](../../guide/install.md) and the [tour](../../guide/tour.md).

## Related

- [DES-0030: Another repository is opened from File > Open Repository, Cmd+O / Ctrl+O or the "+" beside the tab](0030-opening-another-repository.md)
- [DES-0086: A background tab stays loaded, and opening an open folder switches to its tab](0086-tabs-background-loaded.md)

Source: the former design decisions file, section "Iteration 1: opening a repository", row "Opening a repository". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
