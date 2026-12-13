# DES-0065: After 30 seconds of silence from a command the user started, gitMedussa asks "Keep waiting or stop?"

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-06 |
| Decided by | The maintainer (the rule for loading a large history was a PROPOSAL, later settled) |
| Area | Interaction |
| Applies from | Iteration 3 |

## Context

A Git command can hang: a slow network drive, a lock, a huge repository. Stopping it silently could lose work the user wanted; waiting forever leaves the user with no answer.

## Options considered

The record names no alternatives.

## Decision

Git not answering: A command the user started: after 30 seconds without output a notice asks "Git is not answering. Keep waiting or stop?", and nothing is stopped without the user's click. PROPOSAL: loading a large history is not cut off while rows keep arriving.

## Consequences

The user decides. A long load that keeps producing rows is never interrupted.

## As built

The notice has "Keep waiting" and "Stop" ([`shell/git_prompt.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/git_prompt.rs)). The rule for a large history was settled in the interview of 2026-12-08: it is not cut off while rows keep arriving; only 30 seconds without any output asks the question. An automatic refresh's command is stopped after 45 seconds without output and retried once after 3 minutes (architecture decisions). Git's silence note is cleared on every tab switch ([DES-0091: How tabs are added, closed, sized, scrolled and matched to repositories](0091-tabs-working-choices.md)).

## Related

- [DES-0064: The status bar says when automatic refresh is off, and "Refreshing…" during a catch-up](0064-status-bar-notes.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Git not answering". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
