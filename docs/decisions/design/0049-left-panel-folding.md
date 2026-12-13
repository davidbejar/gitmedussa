# DES-0049: On first open only Local is unfolded, and folds are kept until the program quits

| Field | Value |
|---|---|
| Status | Amended by [DES-0087](0087-saved-between-launches.md) |
| Date | 2026-12-06 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Iteration 3; folds saved between launches from iteration 4 |

## Context

The sections and folders of the left panel fold. The question was what is open when a repository is first shown, and how long the user's folding lasts.

## Options considered

The record names no alternatives.

## Decision

Folding: On first open, Local is open with its folders open, and Remote, Stashes and Tags are folded. What the user folds is remembered until the program quits, not saved to disk.

## Consequences

A new repository opens on its local branches.

## As built

The first-open rule stands. Since iteration 4 the folds are saved per repository between launches ([DES-0087: Open tabs, recent repositories and view choices are saved between launches](0087-saved-between-launches.md), [DES-0092: What is saved, when it is written, and how a settings file is restored](0092-saving-restoring-working-choices.md)). See [panels and layout](../../guide/panels-and-layout.md).

## Related

- [DES-0087: Open tabs, recent repositories and view choices are saved between launches](0087-saved-between-launches.md)

Source: the former design decisions file, section "Iteration 3: left panel, uncommitted changes, automatic refresh", row "Folding". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
