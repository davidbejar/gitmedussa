# ADR-0134: Ship a third-party notices file beside the program, for the shipped crates

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Release |
| Applies from | Iteration 7 (version 0.7.0) |

This record decides what the third-party notices file covers and where it is.

## Context

The installers hold no third-party notices file. On 2027-01-01, answering the open questions of [round 0.6.2](../../project/iterations/round-0-6-2.md#assumptions-and-open-questions-for-the-maintainer) (questions 16 and 17), the maintainer decided that 0.7.0 adds one, and left open how it treats a crate that is not shipped, such as `unicode-properties` with its Unicode-3.0 licence.

## Options considered

The other options offered in the question dialog are not recorded here.

## Decision

On what the file covers, the maintainer chose "Shipped crates only; build-only named in the docs": the file is generated at build time for each platform and checked in CI, and `unicode-properties` is named on a documentation page.

On where it is, the maintainer chose "A file beside the program, linked from About".

## Consequences

The notices that travel with the program list what is in the program; crates used only to build it are named in the documentation.

## As built

Built in iteration 7, package P8.

- `packaging/notices/notices.py`, a script of our own (Python's standard library and cargo), makes
  `THIRD-PARTY-NOTICES.txt` for one target while the installer is built; the file is not
  committed. The crates are those `cargo tree` lists for `gitmedussa` on that target without dev
  dependencies, build dependencies and procedural macros: 230 for macOS and 202 for each Windows
  target when it was built. `cargo-about`, the usual tool, was not used: it would be one more tool
  to build and pin in the release path.
- The file holds the crates with their licence and notice texts, each text once; the Rust standard
  library; code copied from others inside a crate (AccessKit's Chromium code, Dmitry Vyukov's queue
  in `futures-channel`, and in GPUI code from Windows Terminal, Slug, Ghostty and the display-link
  crate); and gitMedussa's GPL-3.0-only with its source address. The entries for copied code are
  kept by hand.
- A shipped crate with no licence text fails the installer build. Crates that publish no text have
  theirs from their repository in `packaging/notices/texts/`, named per version in
  `supplement.json`.
- macOS: `gitMedussa.app/Contents/Resources/`, put there before signing. Windows: the
  installation folder. The smoke tests fail without it.
- The About card's link **Third-party notices** opens it (`crates/gitmedussa/src/third_party.rs`).
- The crates used only to build the program are listed on
  [Third-party software](../../security/third-party-software.md), written by the script and checked
  in CI. `unicode-properties` is named there too.
- A note of fact, 2027-01-02: the question put to the maintainer on 2027-01-01 said that
  `unicode-properties` is in the build and not in the shipped programs. `cargo tree` for each of the
  three released targets, build and dev dependencies included, does not find it: only GPUI's web
  platform uses it, so it is in none of those builds. The recorded answer is left as given.

## Related

- [ADR-0135](0135-check-licences-and-advisories-with-cargo-deny.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
