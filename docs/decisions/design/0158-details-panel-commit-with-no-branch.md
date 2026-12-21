# DES-0158: The details panel shows a dimmed eye and viewfinder for a commit with no branch

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-16 |
| Decided by | The maintainer |
| Area | Panels |
| Applies from | Fix round 0.6.1 |

This record decides what the details panel shows in place of the branch chips when the selected commit has no branch. It is decided and built in fix round 0.6.1.

## Context

In the details panel the label chips carry the eye and the viewfinder (Hide and Solo) of a branch ([DES-0138](0138-hide-and-solo-branches-in-milestone-1.md)). A commit that no branch reaches has no chip, so the two icons would not be there. This came up on 2026-12-16 together with the row menu of [DES-0157](0157-right-click-menu-on-a-commit-row.md).

## Options considered

The question dialog offered options; the record holds only the one chosen, "Disabled icons + tooltip".

## Decision

For a commit with no branch, a dimmed eye and a dimmed viewfinder stay where the label chips normally are. Their tooltip says "This commit has no branch".

## Consequences

The panel keeps the same shape for every commit, and the user sees why Hide and Solo are not available.

## As built

Built in fix round 0.6.1 (package P2), in `crates/gitmedussa/src/shell/commit_details/view.rs`.

- The labels row under the message is now always drawn for a selected commit. When no label on the commit is a local or remote branch, the row ends with a dimmed eye and a dimmed viewfinder (opacity 0.4, the size of a chip's icons) whose tooltip is "This commit has no branch". They have no click handler and do nothing.
- "No branch" means no local or remote branch label. A commit with only a tag, or only HEAD, counts: the tag chip is drawn as before and the two dimmed icons follow it.
- The grid's label column is at least 76 points wide and its labels never wrap, so "Co-authors" stays on one line and every value starts at the same place.
- Stash rows have their own panel, which has no labels row, and a comparison of several commits shows no labels row today; both are unchanged. Nothing is shown with no commit selected.
- The dimming and the icons' look are painting the test platform cannot observe; the tests check that the icons exist, where they are, the tooltip text and that a click changes nothing.
- **Seen on the real window, 2026-12-21, and changed; spacing and dimming alone did not solve it.** The pictures showed the two icons small and faint, with nothing beside them, so they read as two stray icons. Two things differed from a chip's icons and were changed on the maintainer's word: the icons had no space between them (a chip puts 4 points between its eye and viewfinder, so they stood 18 points apart instead of 22), and the dimming was a bare 0.4. The icons now stand 22 points apart, as in a chip, and are dimmed with the product's own disabled look, `dimmed` / `theme::DISABLED_OPACITY` (0.42, used by the toolbar's disabled buttons, the steppers and the finder). Size (18-point box, 13-point icon), height (a 24-point row, the icons centred in it) and the row's place were already equal to a chip's; the new test `the_no_branch_icons_are_the_size_height_and_spacing_of_a_chips_icons` holds all of them equal. The colour of the icon over the panel's background (`#262a32`) goes from about `#545a65` (0.4) to about `#575d68` (0.42): almost no change, because 0.4 was already the product's disabled look, so the icons still read as small and faint. The row menu's disabled item was not copied: it draws its icon in the full muted colour, the same as a live chip's, so the icons would look enabled. Still nothing clickable, no pointer cursor, no hover, the tooltip unchanged. Pictures to be retaken. **Decided by the maintainer on 2026-12-21 (question dialog): add the words "No branch"**: muted text at the left, where a chip's name would be, then the two dimmed icons; the tooltip stays. Not built in P9: to be built in this round by a following package. The painting exception covers only the dimming; the spacing is tested.

## Related

- [DES-0157: A right-click on a commit row opens a menu with Hide and Solo for its branches](0157-right-click-menu-on-a-commit-row.md)
- [ADR-0130: Iteration 6's fix round is version 0.6.1, and its scope is decided](../adr/0130-fix-round-0-6-1-and-its-scope.md)

Source: the maintainer's answer of 2026-12-16 in the question dialog, as the orchestrator relayed it.
