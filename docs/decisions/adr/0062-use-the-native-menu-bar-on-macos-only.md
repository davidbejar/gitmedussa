# ADR-0062: Use the native menu bar on macOS and keyboard shortcuts on Windows

| Field | Value |
|---|---|
| Status | Working choice, not confirmed (a proposal in use) |
| Date | 2026-12-05 (first written down) |
| Decided by | Working choice of the orchestrator or a package author, not yet confirmed by the maintainer |
| Area | Architecture |
| Applies from | Iteration 2 |

This record uses the native menu bar on macOS and, because the pinned GPUI has none on Windows, keyboard shortcuts and tab buttons there. Built in iteration 2, awaiting the maintainer's confirmation.

## Context

Iteration 2 added opening another repository (File > Open Repository, Cmd+O or Ctrl+O, the "+" beside the tab and Close repository, decided 2026-12-04). The pinned GPUI ([ADR-0040](0040-pin-gpui-to-one-zed-commit.md)) offers a native menu bar on macOS only.

## Options considered

The iteration 2 table records no alternative.

## Decision

From the iteration 2 table, row "Menus and shortcuts":

> Native menu bar on macOS (the application menu holds About gitMedussa above Quit with Cmd+Q; the separator between them is a working choice that follows the Mac convention, see the design decisions). None on Windows in the pinned GPUI: Ctrl+O and the tab "+" open, the tab "×" closes. Opening the folder already open reloads it.

The behaviour "opening the folder already open reloads it" was replaced in iteration 4: it now switches to its tab ([ADR-0101](0101-keep-background-tabs-loaded.md)).

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- Windows has no menu bar; its commands are reached by keys and buttons.

## As built

See [The interface on GPUI](../../architecture/ui-gpui.md) and the [design records](../design/index.md), for example [DES-0044](../design/0044-opening-on-windows-no-menu-bar.md) (opening on Windows, no menu bar) and [DES-0094](../design/0094-reaching-about.md) (reaching About).

## Related

- [ADR-0101](0101-keep-background-tabs-loaded.md).

Moved from the old decisions file: PROPOSAL table, row "Menus and shortcuts". The [source map](source-map.md) lists where every part of that file went.
