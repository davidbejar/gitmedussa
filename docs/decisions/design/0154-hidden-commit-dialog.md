# DES-0154: A jump to a hidden commit opens a dialog that gives the reason and asks "keep hidden" or "show all"

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-15 |
| Decided by | The maintainer |
| Area | Graph |
| Applies from | Iteration 6 (version 0.6.0) |

This record says what happens when something asks the graph to show a commit that hidden branches have removed from view.

## Context

With hiding and soloing ([DES-0138](0138-hide-and-solo-branches-in-milestone-1.md)), a commit can be absent from the graph although a jump ("Show in graph" and the like) wants it.

## Options considered

The record names no alternatives.

## Decision

A jump to a hidden commit opens a modal dialog that gives the reason and asks "keep hidden" or "show all". The two answers are the maintainer's own wording; the rest of the dialog's text and layout were still to be confirmed when this was written. The dialog opens on every jump ("Show in graph" and the others) except a click on the hidden branch's own row. The search looks only in visible commits.

## Consequences

The user is never taken to a commit that is not on the screen without being told why.

## As built

Built in iteration 6 (version 0.6.0), in `crates/gitmedussa/src/main_window/hidden_dialog_slot.rs`.

- A jump that the graph cannot make because hidden branches keep the commit out of the rows opens a modal card titled "This commit is hidden", with the text "Only branches you have hidden lead to it. Show all branches to go to it." and two buttons, "Keep hidden" and "Show all". The jumps are those of the finder and the branches panel (`jump_to_commit`) and "Show in graph" on the file history screen. A click on a hidden branch's own row does nothing and opens no dialog. A jump to a shown commit opens none either.
- "Keep hidden", Escape and a click outside the card close the dialog and change nothing. "Show all" shows every branch and then selects the commit.
- Only one dialog is open at a time. Opening it closes the finder and the file menu; the About card replaces it (as "Keep hidden"); switching tabs or closing the tab drops it.
- The text and layout beyond the two answers are the writer's reading, not the maintainer's words. The look of the card is pixel painting, which the test platform cannot observe; its parts and what a click on them does are tested in `tests/hide_solo_window.rs`.

## Related

- [DES-0138: Hiding or soloing a branch in the graph, with "Show all", is placed in milestone 1](0138-hide-and-solo-branches-in-milestone-1.md)
- [ADR-0128: Hide and solo with an index of visible rows over the one table](../adr/0128-hide-and-solo-with-an-index-of-visible-rows.md)

Source: the maintainer's answers of 2026-12-15 in the interview for iteration 6 (question dialog), as the orchestrator wrote them down. The maintainer's exact words were not all kept; where the text below is the orchestrator's reading, it says so.
