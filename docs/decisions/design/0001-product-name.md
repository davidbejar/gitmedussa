# DES-0001: The product is named gitMedussa, with a double "s"

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Features |
| Applies from | The design round, before iteration 0 |

## Context

The project needed a name before anything was designed. It is a desktop Git client inspired by the early, free versions of GitKraken, whose name and mascot are a kraken. The maintainer's logo brief (see [DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](0016-logo-concept-d.md)) answers the kraken with a Medusa, the creature of Greek myth with snakes for hair.

## Options considered

The record names no alternatives.

## Decision

Name: gitMedussa. The double "s" is intentional.

## Consequences

The spelling "Medussa" is not a typing error and must not be corrected to "Medusa" in the product, the documents or the code. The Greek figure itself is still written Medusa when it is meant.

## As built

The application calls itself gitMedussa in its window, its About card ([DES-0093: The version is shown in an About card with the logo, the name, the version line and a link](0093-about-dialog.md)) and its menus ("About gitMedussa", "Quit gitMedussa"). The wordmark writes "git" in green and "Medussa" in bold white.

## Related

- [DES-0016: The logo is concept D, a Medusa whose snakes rise like the branches of a graph](0016-logo-concept-d.md)
- [DES-0013: gitMedussa uses only its own brand assets, never GitKraken's](0013-own-brand-assets.md)

Source: the former design decisions file, section "Product", row "Name". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
