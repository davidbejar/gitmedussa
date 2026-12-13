# ADR-0105: Redact the start of the path in published screenshots

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Documentation |
| Applies from | Iteration 4 |

This record requires that the start of the file path in the status bar is redacted in every committed or published screenshot of the application.

## Context

The status bar shows the full path of the open repository, which on the maintainer's machine begins with a home folder and a user name. Screenshots go into the README and the documents, which are public.

## Options considered

The record names no alternatives.

## Decision

As written in `CLAUDE.md` (added 2026-12-10, commit `635ca1f7`):

> - **Published screenshots hide the start of the path.** In any screenshot of the application that is committed or published (the README, the documents), the beginning of the file path shown in the status bar is redacted with a black box or a blur, so that the path is readable only from the repository's folder onwards and never shows a home folder or a user name. Whoever takes the screenshot applies this, and whoever reviews it checks it before the image is committed. This rule gives no permission to capture the screen: that still needs the maintainer's explicit permission each time.

## Consequences

- Every screenshot has a redaction step and a review check.
- The documentation push's pictures follow it ([ADR-0117](0117-show-more-pictures-of-the-application.md)).

## As built

The rule is in [`CLAUDE.md`](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md).

## Related

- [ADR-0117](0117-show-more-pictures-of-the-application.md).

Source: `CLAUDE.md`, Working method. This decision was not in the old decisions file; it is taken from `CLAUDE.md`, which still holds it.
