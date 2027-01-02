# DES-0142: "View all files" of a past commit, its whole tree, is placed in milestone 1

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-13 (design decided 2027-01-01) |
| Decided by | The maintainer (the design: interview for iteration 7, 2027-01-01) |
| Area | Panels |
| Applies from | The second further feature iteration (version 0.7.0, [ADR-0127](../adr/0127-number-the-second-further-feature-iteration-0-7-0.md)) |

## Context

The 3.1.0 redesign of early GitKraken (3 October 2017) added a "View all files" checkbox for past commits ([research](../../research/early-gitkraken-features-and-design.md)). In gitMedussa 0.5.1 a commit's file list shows only the files it changed, and history and blame open only from a list of changed files ([What is not there yet](../../guide/limits.md#diffs-history-and-blame)). The maintainer placed it in milestone 1 because it only reads, the same reason that moved file history and blame into milestone 1 ([ADR-0024](../adr/0024-build-milestone-1-as-a-read-only-viewer.md)).

## Options considered

The record names no alternatives.

## Decision

Milestone 1 gets "View all files" for a past commit: the whole tree of that commit, not only the files it changed.

Decided on 2027-01-01:

- **Where.** "A switch above the file list", beside Path / Tree: the whole tree, with folders opened on click and read folder by folder; changed files keep their marks.
- **A click on an unchanged file.** "Show the file as it was": the File view of the file history, with history and blame in its menu.
- **Which lists.** "Past commits and stashes".

## Consequences

The design was decided in the interview of 2027-01-01 and is stated above. It is planned for [iteration 7](../../project/iterations/iteration-7.md).

## As built

The interface is not built.

## As built (reader)

The core part, built in iteration 7 (package P3): [`crates/gitmedussa-core/src/tree_listing.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/tree_listing.rs).

- **One folder at a time.** `list_folder` lists a folder by its tree id, with one read; each folder entry holds the id for the next click. `list_folder_at` takes a commit (a stash is one) or a tree, and a path: one read for the commit, one for its root folder and one for each part of the path. Nothing below or beside is read.
- **No new process.** It uses the `ObjectReader` of its caller ([ADR-0046](../adr/0046-serve-file-contents-through-one-cat-file-per-repository.md)). Names and paths are only compared with names in the trees; they are never given to `git`.
- **Order.** The files of a folder first, then its folders, each in byte order of their names; links and submodules count as files. This is the builder's reading, not a decision of the maintainer, and it is open. It follows the Tree shape of the changed-file list, which puts the files without a folder first and then one row per folder path, in byte order. That list is one level deep, so it does not settle the order inside a folder of a whole tree.
- **Names.** Listed byte for byte, also those that are not UTF-8 or not safe as a path on disk (`..`, `.git`, a name with a `/`). Nothing here checks that a name is safe on disk: code that makes a path on disk from one must check it first. An entry with a `/` in its name can be opened by its id only, not by a path.
- **Limits.** A folder listing over 64 MiB is refused, the same limit as when blame looks a path up. SHA-256 repositories are refused when they are opened.
- **Stashes.** A stash id lists the work tree as it was stashed: the tracked files, staged new files included. The untracked files are in a commit of their own (`Stash::untracked_commit`) and are not mixed in, so showing them too takes a second listing.

Tests: the unit tests of the module and `crates/gitmedussa-core/tests/tree_listing.rs`.

## Related

- [ADR-0125: Add further feature iterations to milestone 1 before its code review and documentation iterations](../adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md)
- [DES-0006: The feature scope is the 2016 core of early GitKraken plus its 2016 to 2017 refinements](0006-base-scope-early-gitkraken.md)

Source: the maintainer's decisions of 2026-12-13, taken in conversation with the orchestrator, and recorded on the [roadmap](../../project/roadmap.md). The maintainer's exact words were not written down; the decision is given here as the orchestrator relayed it.

The decisions of 2027-01-01 are from the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them. The quoted words are the chosen options' labels; the rest is the text of those options in the main agent's words. The other options offered in the question dialog are not recorded here.
