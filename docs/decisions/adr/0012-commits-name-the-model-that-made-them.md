# ADR-0012: Commits name the model that made them

| | |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | The start of the project |

This record makes each commit's `Co-Authored-By` line name the model of the subagent that made it.

## Context

The repository shows which model did which work. Claude Code's default attribution names the model of the session that runs the tool, which for a subagent's commit would wrongly credit the main session.

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md`:

> - **Commits name the model that made them.** Each commit's `Co-Authored-By` line names the model of the subagent that actually made it, for example `Co-Authored-By: Claude Haiku 5.5 <noreply@anthropic.com>`, not the main agent's model.

## Consequences

- The history can be read for who did what: for example merges into an iteration branch carry Haiku, sensitive code carries Opus.
- Every subagent brief has to state the attribution line to use.

## As built

The rule is in [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md) (added in commit `11d527df`, 2026-11-30).

## Related

- [ADR-0008](0008-name-every-subagents-model-and-effort.md).

Moved from the old decisions file: `CLAUDE.md`, Models. The [source map](source-map.md) lists where every part of that file went.
