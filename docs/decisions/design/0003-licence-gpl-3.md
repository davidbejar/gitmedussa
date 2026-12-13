# DES-0003: gitMedussa is GPL-3.0 and its repository is public

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-11-30 |
| Decided by | The maintainer |
| Area | Project |
| Applies from | The design round, before iteration 0 |

## Context

The licence decides who may use, change and share the program. It was settled with the product's other basic facts in the first design interview. It is recorded among the design decisions because that interview was where it was asked, not because it is a design matter.

## Options considered

The record names no alternatives.

## Decision

Licence: GPL-3.0, public repository.

## Consequences

The source is open to read on GitHub, and so is the record of how it is built, these decision records included.

## As built

The workspace `Cargo.toml` states the licence as `GPL-3.0-only`, and the repository holds the GPL version 3 text in `LICENSE` ([`Cargo.toml`](https://github.com/davidbejar/gitmedussa/blob/main/Cargo.toml), [`LICENSE`](https://github.com/davidbejar/gitmedussa/blob/main/LICENSE)).

## Related

- [DES-0001: The product is named gitMedussa, with a double "s"](0001-product-name.md)

Source: the former design decisions file, section "Product", row "Licence". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
