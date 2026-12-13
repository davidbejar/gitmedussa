# ADR-0032: Give the agents rust-analyzer, the GPUI test skill and a project GPUI rules skill

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Decided by | The maintainer |
| Area | Process |
| Applies from | Iteration 0 |

This record gives the coding agents three tools: Anthropic's rust-analyzer plugin, a vendored copy of the Zed team's GPUI test skill, and a project GPUI rules skill.

## Context

GPUI is documented mostly by its source ([probe results](../../research/ui-toolkit-probe-results.md), "A caution for the roadmap"), and its README promises "often breaking changes". Iteration 0's package e gave the purpose: "Give subagents the GPUI knowledge that the documentation lacks." Where Rust workflow commands belong is part of the decision itself.

## Options considered

The record names no alternatives. For the test skill the roadmap set a condition: vendor it only if its licence allows, otherwise write our own.

## Decision

> Anthropic's rust-analyzer plugin; a copy of the Zed team's GPUI test skill in this repository's skills folder, if its licence allows; a project GPUI rules skill of our own, each rule checked against GPUI's source. Rust workflow commands are not added to CLAUDE.md: they belong in subagent briefs and CI.

## Consequences

- The licence allowed vendoring (GPL-3.0-or-later, inferred from the repository's statements), so the test skill is a copy.
- Each rule of the GPUI rules skill is checked against the pinned GPUI, so a pin move means checking the rules again ([ADR-0040](0040-pin-gpui-to-one-zed-commit.md)).
- Installing the rust-analyzer plugin is the maintainer's own step.

## As built

The skills are `.claude/skills/gpui-rules` and `.claude/skills/gpui-test`; see [Agent tooling](../../development/agent-tooling.md).

## Related

- [ADR-0022](0022-use-gpui-for-the-interface.md), [ADR-0040](0040-pin-gpui-to-one-zed-commit.md).

Moved from the old decisions file: Decided table, row "Agent tooling". The [source map](source-map.md) lists where every part of that file went.
