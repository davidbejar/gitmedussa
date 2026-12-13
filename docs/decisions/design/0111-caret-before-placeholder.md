# DES-0111: The caret of an empty text box is drawn before the placeholder, not over its first letter

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Interaction |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

An empty text box (the search box, the left panel's filter, the finder) shows a grey placeholder such as "Search commits". When it has the keyboard, a blinking caret is drawn too, and it was drawn on top of the placeholder's first letter.

## Options considered

The record names no alternatives.

## Decision

Text box caret: The caret of an empty focused text box is drawn before the placeholder text, not on top of its first letter.

## Consequences

The placeholder stays readable while the box has the keyboard.

## As built

The caret is drawn by [`shell/text_input/caret.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/text_input/caret.rs). See [search and the finder](../../guide/search-and-finder.md).

## Related

- [DES-0079: Searching commits highlights matches and dims the rest; the graph is not filtered](0079-search-highlights-not-filters.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "Text box caret". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
