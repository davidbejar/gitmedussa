# DES-0098: The About card paints the logo as paths, is 320 px wide and blocks the keys behind it

| Field | Value |
|---|---|
| Status | Working choice, not confirmed |
| Date | 2026-12-11 |
| Decided by | The author of package 2 of the 0.4.1 round (not asked, not decisions) |
| Area | Theme and logo |
| Applies from | Fix round after iteration 4 (version 0.4.1) |

## Context

The maintainer decided what the About card holds and how it is reached ([DES-0093: The version is shown in an About card with the logo, the name, the version line and a link](0093-about-dialog.md), [DES-0094: About is reached from the Mac's application menu and from a finder command on both systems](0094-reaching-about.md)). Taken by the author of package 2 of the 0.4.1 round; the maintainer has not decided them.

## Options considered

For the logo: drawing the SVG as an image was tried and rejected because it added 1.8 MB to the release binary; painting the paths adds 16.7 KB. No alternatives are recorded for the other choices.

## Decision

| Topic | Working choice | Date |
|---|---|---|
| Logo | The approved full mark `docs/design/logo/gitmedussa-mark.svg`, 84 px, painted as 35 paths from a constant table, in its own colours. The parts the SVG fills with the dark ground colour (the eyes of the five snake heads, the almond eyes of the face, the gaps where two snakes cross and the centres of the three nodes) are painted in the card's own colour. Drawing the SVG as an image was tried and rejected: it added 1.8 MB to the release binary; the paths add 16.7 KB. Nothing is decoded or held while the card is closed. | 2026-12-11 |
| Link | The text is `github.com/davidbejar/gitmedussa`; a click opens `https://github.com/davidbejar/gitmedussa` through `cx.open_url`. Pointer cursor, underline on hover, no tooltip. | 2026-12-11 |
| Card | Centred in the window over the finder's dimmed scrim, 320 px wide, with the finder card's radius, border, colours and shadow. The version line is not selectable or copyable. | 2026-12-11 |
| Behind the card | While About is open, Cmd/Ctrl+P, Shift+P, O, W, F and the tab keys do nothing, as with the finder, and the wheel and hover behind it reach nothing. Opening About while the finder is open closes the finder and shows About; opening it twice does not stack two. The keyboard goes back to where it was. | 2026-12-11 |
| Command and key | No key is bound to About and its finder command shows none. The command reads "About gitMedussa", described as "The version of the program and its web page". | 2026-12-11 |
| Menu | The separator between About and Quit in the Mac's application menu follows the Mac convention; the maintainer asked for About above Quit only. | 2026-12-11 |

## Consequences

The release binary stays small, and the card holds no picture in memory while it is closed. Opening the finder or the About card closes an open right-click menu ([file menu note](../../design/notes/file-context-menu.md)).

## As built

The logo is painted by [`logo.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/logo.rs); the card is [`about.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/about.rs). The logo still builds its paths each time it is drawn, but it is drawn only in the About card ([icon cache note](../../design/notes/icon-cache-and-panel-controls.md)).

## Related

- [DES-0093: The version is shown in an About card with the logo, the name, the version line and a link](0093-about-dialog.md)
- [DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](0016-logo-concept-d.md)

Source: the former design decisions file, section "About dialog: working choices (not asked, not decisions)", all six rows. Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
