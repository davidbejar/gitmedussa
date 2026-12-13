# DES-0029: The commit-graph hint has a copy button only; gitMedussa does not run the command

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-04 |
| Decided by | The maintainer |
| Area | Interaction |
| Applies from | Iteration 2 |

## Context

A large repository without Git's commit-graph file loads more slowly. Since iteration 1 gitMedussa shows a hint with the Git command that writes that file. After trying iteration 1 the maintainer asked about a copy button, and about letting gitMedussa run the command itself from a button on the hint.

## Options considered

Running `git commit-graph write --reachable` from a button on the hint was considered and refused on 2026-12-04: milestone 1 stays read-only (roadmap, open points).

## Decision

Copy button on the commit-graph hint: A copy button only. gitMedussa does not run the command.

## Consequences

gitMedussa never writes into a repository in milestone 1, even to speed itself up. The user runs the command in a terminal if they want to.

## As built

The hint appears when the repository has no commit-graph file and at least 10,000 commits have loaded; its text is in [`shell/messages.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/messages.rs). See [limits](../../guide/limits.md).

## Related

- [DES-0027: Commit details let you jump to a parent, copy the hash and see lines added and removed per file](0027-commit-details-extras.md)

Source: the former design decisions file, section "Iteration 2: commit details and the diff views", row "Copy button on the commit-graph hint". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
