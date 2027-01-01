# DES-0147: "Open file" and "Show in Finder" in a file's right-click menu are placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 (design decided 2027-01-01) |
| Decided by | The maintainer (the design: interview for iteration 7, 2027-01-01) |
| Area | History and blame |
| Applies from | The second further feature iteration (version 0.7.0, [ADR-0127](../adr/0127-number-the-second-further-feature-iteration-0-7-0.md)) |

## Context

In early GitKraken, right-clicking a file in a commit's file list gave "File History", "File Blame", then "Show in Finder" (the Mac wording) and "Open file" ([research](../../research/early-gitkraken-features-and-design.md)). On 2026-12-11 the maintainer chose a right-click menu on files with exactly "File history", "File blame" and "Copy file path", and decided that "Open file" and "Show in Finder" are not built ([DES-0099](0099-history-ways-in.md)). The maintainer placed them in milestone 1 because they only read, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

Milestone 1 adds "Open file" and "Show in Finder" to the right-click menu on files. This reverses the part of [DES-0099](0099-history-ways-in.md) that says they are not built. The rest of DES-0099 stands: the other ways into a file's history, and the finder, which keeps opening diffs and does not open file histories or list tracked files.

Decided on 2027-01-01:

- **A past commit.** "The working-copy file; disabled if absent": both items act on the file in the working folder, and nothing is extracted or written.
- **The menu.** "\"Show in Explorer\" on Windows; after a divider": File history, File blame, Copy file path, a divider, Open file, Show in Finder (Show in Explorer on Windows).
- **A file that may run.** "Open file" asks first ([DES-0167](0167-ask-before-opening-a-file-that-may-run.md)).

## Consequences

DES-0099 is amended, not replaced. Both items start another program of the system: the file's default application, or the system's file browser. The rule that gitMedussa never runs a program that a repository names ([ADR-0070](../adr/0070-never-run-programs-a-repository-names.md)) and the threat model for reading a repository ([ADR-0080](../adr/0080-threat-model-for-reading-a-repository.md)) were written before this decision. On 2027-01-01 the maintainer decided the protection of "Open file" ([DES-0167](0167-ask-before-opening-a-file-that-may-run.md)), and both records carry a dated note.

The design decided on 2027-01-01 is planned for [iteration 7](../../project/iterations/iteration-7.md).

## As built

Not built. The menu of 0.5.1 has "File history", "File blame" and "Copy file path" ([file menu note](../../design/notes/file-context-menu.md)).

## Related

- [DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](0099-history-ways-in.md), which this record amends
- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [ADR-0070: Never run programs that a repository's configuration names](../adr/0070-never-run-programs-a-repository-names.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.

The decisions of 2027-01-01 are from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them. The quoted words are the chosen options' labels; the rest is the text of those options in the main agent's words. The other options offered in the question dialog are not recorded here.
