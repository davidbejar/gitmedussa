# DES-0109: On Windows the native title bar is forced dark to match the app

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-11 |
| Decided by | The maintainer |
| Area | Theme and logo |
| Applies from | Iteration 5 (version 0.5.0) |

## Context

gitMedussa is dark only ([DES-0011: gitMedussa has a dark theme only](0011-dark-theme-only.md)). On Windows the title bar was white above a dark window.

## Options considered

A self-drawn title bar was the other way; the record says the decision is "not a self-drawn title bar", with no further reasons.

## Decision

Windows title bar: The native bar is forced dark with a Windows call and its colour is set to match the app. It is not a self-drawn title bar.

## Consequences

The window keeps the system's own title bar behaviour on Windows. The roadmap notes that on Windows 10 before build 18985 the colours may stay light.

## As built

The call is made in [`title_bar.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/title_bar.rs). The maintainer saw the dark title bar of 0.5.0 on 2026-12-12 and said it looks good.

## Related

- [DES-0011: gitMedussa has a dark theme only](0011-dark-theme-only.md)
- [DES-0002: gitMedussa is built for Windows and macOS; Linux carries no weight](0002-platforms-windows-and-macos.md)

Source: the former design decisions file, section "Iteration 5: file history and blame", row "Windows title bar". Where each part of the former design decisions file (`docs/design/decisions.md`) went is in the [source map](source-map.md).
