# DES-0149: Eleven features of early GitKraken are placed after milestone 1, with no milestone chosen

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 |
| Decided by | The maintainer |
| Area | Features |
| Applies from | After milestone 1; no milestone or iteration is chosen |

## Context

On 2026-12-13 the maintainer went through the read-only features of early GitKraken that gitMedussa 0.5.1 does not have. Some were placed in milestone 1 ([ADR-0125](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)); the eleven of this record were placed after it. Two of them, opening the remote in a web browser and opening a terminal, were added later the same day. The research gives this background for each ([research](../../research/early-gitkraken-features-and-design.md)):

| Feature | In early GitKraken |
|---|---|
| Label icons that show whether a branch is local, remote or both | Label chips showed a remote or host icon and a laptop icon; the research gives no version |
| Tag folders: tags split into folders at `/` | 1.9.0 to 1.9.3 (November to December 2016) |
| An external diff tool, opened with Cmd/Ctrl+D | External diff and merge tools in 3.1.0 to 3.3.2; Cmd/Ctrl+D from 3.2.0 |
| Search prefixes `sha:`, `message:`, `author:` and `email:` | 0.8.1 (4 March 2016) |
| A shortcuts overview, opened with Cmd/Ctrl+/ | The shortcuts modal of 1.3.0 (9 May 2016) |
| A key to focus the left panel's filter | Cmd+Shift+F in the January 2017 list (2.4.0 says Cmd+Option+F); the filter itself came in 1.8.0 |
| The details panel pinned to the bottom of the window | 3.1.0 (3 October 2017): the panel could pin right or bottom |
| A settings screen | Preferences, opened with Ctrl+, on Windows from 1.5.4 |
| Copy branch name | 3.1.0 to 3.3.2 (October to December 2017) |
| Open the remote in a web browser | "Open in web browser" in the remote's menu, from 1.3.0 (9 May 2016) |
| Open a terminal | File > Open Terminal (Alt/Opt+T), 2.0.0 (January 2017) |

## Options considered

The record names no alternatives.

## Decision

These eleven features come after milestone 1: label icons that show whether a branch is local, remote or both; tag folders (tags split at `/`); the external diff tool (Cmd/Ctrl+D); the search prefixes `sha:`, `message:`, `author:` and `email:`; a shortcuts overview (Cmd/Ctrl+/); a key to focus the left panel's filter; the details panel pinned to the bottom; a settings screen; copy branch name; opening the remote in a web browser; and opening a terminal. No milestone or iteration is chosen for any of them.

## Consequences

They are listed as future work on the [roadmap](../../project/roadmap.md#read-only-features-placed-after-milestone-1). The external diff tool starts a program the user configures; gitMedussa today never runs an external diff program ([ADR-0045](../adr/0045-never-run-external-diff-programs-or-textconv.md)) nor a program a repository names ([ADR-0070](../adr/0070-never-run-programs-a-repository-names.md)). How the tool would fit those rules is not decided. Opening the remote in a web browser and opening a terminal also start other programs of the system; how they would fit these rules is not decided either.

An idea, not a decision: the maintainer raised the possibility of opening an AI coding tool beside the terminal, "like codex or grok build, or claude code, or something like that", and said it is not part of milestone 1. It is noted on the roadmap as a possibility only.

Not covered by this record, and not decided: localised dates. Decisions that stand unchanged: the search does not look in the message body ([DES-0080](0080-search-fields.md)), a binary file shows its sizes and hashes rather than an image preview ([DES-0025](0025-binary-files-sizes-and-hashes.md)), the theme is dark only ([DES-0011](0011-dark-theme-only.md)), submodules are not in the vision ([DES-0008](0008-not-in-the-vision.md)), and syntax colouring waits for a later milestone ([ADR-0031](../adr/0031-leave-syntax-colouring-out-of-milestone-1.md)).

## As built

None of the eleven is built in 0.5.1. The About card already opens the project's web page in the browser ([tour](../../guide/tour.md)); that is not the remote of a repository.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)
- [ADR-0045: Never run external diff programs or textconv filters](../adr/0045-never-run-external-diff-programs-or-textconv.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator after the documentation push, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.
