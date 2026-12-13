# DES-0090: How the finder lists and opens repositories, refs, files and commands

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-11 |
| Decided by | The author of iteration 4's package 13 (not asked, not decisions) |
| Area | Search and finder |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

The maintainer decided what the finder offers ([DES-0082: One finder box offers repositories, branches, tags, stashes, changed files and commands](0082-finder-contents.md), [DES-0083: The finder's commands are what the app can do, plus the mockup's write commands greyed out](0083-finder-commands.md)). Package 13 of iteration 4 built the finder's sources and commands, and had to decide many details: what choosing each item does, which files are listed, how paths look, what each item is called.

## Options considered

The record names no alternatives, except that the mockup's descriptions "Check out" and "File history and blame" were not used.

## Decision

The working choices, sentence by sentence as recorded:

- Choosing an open repository switches to its tab; a recent one opens in a new tab.
- A recent that is also open is listed once, as open.
- Choosing a branch, tag or stash jumps to its commit by the same call as a click in the left panel.
- Choosing a changed file opens its diff by the same call as a click in the right panel (the caller's own choice, not the maintainer's).
- The files are those of the list the right panel shows: the selected commit, the selected stash, or the three lists of the work in progress (a folder of untracked files is not listed); with nothing selected there are none, and at most 5,000 are listed.
- Repositories show their path with the home folder shortened to `~` (on Windows `~` and backslashes, names compared without regard to case); the status bar and other places keep their full path.
- The finder matches the folder name only, not the path.
- Descriptions are "Open tab · path", "Recent · path", "Checked-out branch", "Local branch", "Remote branch", "Tag", "Stash", "Detached HEAD", and for files the change ("Modified") or the list ("Staged"); the mockup's "Check out" and "File history and blame" do not say what Enter does here.
- Commands named by the package author: Search commits, Close tab, Next tab, Previous tab, Diff layout: unified / split / inline, Show changed files as a path list / as a tree, Copy the commit hash, Quit gitMedussa; "Hide details panel" and "Show details panel", "Turn word diff on" and "off", "Ignore whitespace in diffs" and "Stop ignoring whitespace in diffs" change with the state.
- The diff and file-layout commands work with no repository, because they set choices for the whole app.
- Pull and Push are listed greyed out beside the mockup's write commands.
- Greyed-out commands show no key, since the mockup's keys are not bound.
- Copy the commit hash needs a selected commit.

## Consequences

The finder and the panels share one call for each action, so a branch chosen in the finder and a branch clicked in the left panel behave the same.

## As built

In use in 0.5.1. Iteration 5 made the home-folder shortening a decision ([DES-0110: The finder shortens the home folder to "~" in repository paths](0110-finder-home-tilde.md)). Since 0.5.1 the details command and the new branches command both show their key, and the branches command works with no tab open ([side panels note](../../design/notes/side-panels.md)). The code is in [`finder/sources.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/finder/sources.rs) and [`finder/commands.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/finder/commands.rs). See [search and the finder](../../guide/search-and-finder.md).

## Related

- [DES-0082: One finder box offers repositories, branches, tags, stashes, changed files and commands](0082-finder-contents.md)
- [DES-0083: The finder's commands are what the app can do, plus the mockup's write commands greyed out](0083-finder-commands.md)
- [DES-0084: The finder's files are those of the selection, and greyed-out commands rank lower](0084-finder-working-choices.md)
- [DES-0110: The finder shortens the home folder to "~" in repository paths](0110-finder-home-tilde.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Finder source working choices, package 13 (not asked, not decisions)". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
