# ADR-0111: Force the native Windows title bar dark and colour it to match

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Architecture |
| Applies from | Iteration 5 (0.5.0) |

This record makes the Windows title bar dark and matching the application, by setting the system's own bar through Windows calls, not by drawing a bar of our own.

## Context

The application is dark. GPUI at the pinned commit sets only the dark-mode switch, from the system's appearance, so a Windows in light mode got a white title bar above the dark interface. Decision 10 of the iteration 5 interview settles it.

## Options considered

- **Force the native bar dark and colour it** (taken).
- **A self-drawn bar** (`appears_transparent`), not taken: "It is not a self-drawn bar".

## Decision

From the interview for iteration 5:

**Windows title bar.** The native bar is forced dark with a Windows call and its colour set to
match the app, not drawn by the application.

From "Iteration 5: the native title bar on Windows":

Decided by the maintainer on 2026-12-11 (decision 10 of the iteration 5 interview): force the
system's own title bar dark and colour it to match the application. It is not a self-drawn bar, and
the window keeps its native bar (`appears_transparent` stays false). Everything below that says
"working choice" is the author's, not the maintainer's.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- On a Windows in light mode the bar can still be light for a moment when the window opens: the call narrows that gap and cannot close it.
- On Windows 10 only the dark switch works; the colours are Windows 11 only.
- Not seen on a Windows machine beyond the maintainer's look at the dark bar.

## As built

The mechanism, timing, colours, Windows 10 behaviour, crates and tests: [The native title bar on Windows](../../architecture/notes/windows-title-bar.md). Code: [`crates/gitmedussa/src/title_bar.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/title_bar.rs). See [The interface on GPUI](../../architecture/ui-gpui.md).

## Related

- [ADR-0022](0022-use-gpui-for-the-interface.md), [ADR-0040](0040-pin-gpui-to-one-zed-commit.md).

Moved from the old decisions file: Decisions of 2026-12-11, Windows title bar; Iteration 5: the native title bar on Windows. The [source map](source-map.md) lists where every part of that file went.
