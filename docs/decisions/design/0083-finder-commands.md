# DES-0083: The finder's commands are what the app can do, plus the mockup's write commands greyed out

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Search and finder |
| Applies from | Iteration 4 (version 0.4.0) |

## Context

The finder mockup lists commands that write to the repository (stage, stash, branch and others). Milestone 1 is read-only.

## Options considered

The chosen option is quoted: "Same, plus writes greyed out". The other options are not recorded.

## Decision

Commands: What the app can do: open repository, close tab, switch tab, refresh, focus commit search, show or hide the details panel, diff mode unified/split/inline, word diff, ignore whitespace, Path/Tree, copy the selected commit's hash, quit. Plus the mockup's write commands listed greyed out ("Same, plus writes greyed out"). A greyed-out command cannot run.

## Consequences

The user can see what is coming. The names of the commands were chosen when they were built ([DES-0090: How the finder lists and opens repositories, refs, files and commands](0090-finder-sources-package-13.md)).

## As built

In 0.5.1 eighteen commands run (among them "About gitMedussa" since 0.4.1 and "Show/Hide branches panel" since 0.5.1) and twelve write commands are shown greyed out ([`finder/commands.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/finder/commands.rs)). See [search and the finder](../../guide/search-and-finder.md).

## Related

- [DES-0082: One finder box offers repositories, branches, tags, stashes, changed files and commands](0082-finder-contents.md)
- [DES-0090: How the finder lists and opens repositories, refs, files and commands](0090-finder-sources-package-13.md)
- [DES-0094: About is reached from the Mac's application menu and from a finder command on both systems](0094-reaching-about.md)

Source: the former design decisions file, section "Iteration 4: search, finder, command palette, tabs", row "Commands". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
