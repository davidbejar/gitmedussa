# Notice: provenance of `SKILL.md`

`SKILL.md` in this folder is a verbatim copy of a file written by the Zed team. It is **unmodified**:
it is byte-identical to the source file (checked with `cmp`). Our own notes about it are in
[PINNED-VERSION-NOTES.md](PINNED-VERSION-NOTES.md), never in `SKILL.md`.

| | |
|---|---|
| Repository | https://github.com/zed-industries/zed |
| Path in that repository | `.agents/skills/gpui-test/SKILL.md` |
| Commit | `0b8d056a5f11bb26f25ab3370523102612b20d84` (2026-12-05), the exact commit gitMedussa pins for GPUI (first copied at `7ac54b354902618be46dccf90c06edffdf0b87dd`; the file is the same at both) |
| Last commit that touched the file | `9b4737b0d78b17ee33f8d916a946bc6c34cd9742`, "Introduce a skill for `#[gpui::test]` (#57806)", Lukas Wirth, 2026-05-27 |
| Copied on | 2026-12-03, from the local cargo checkout `~/.cargo/git/checkouts/zed-*/7ac54b3/`; compared on 2026-12-10 with `cmp` against `~/.cargo/git/checkouts/zed-*/0b8d056/`, identical |
| Copyright | Zed Industries, Inc. and its contributors |
| Licence | GPL-3.0-or-later (see below) |

## Why the licence is GPL-3.0-or-later

The file itself carries no licence header, so the licence comes from the repository:

- The repository root has exactly two licence files, `LICENSE-GPL` (GPL version 3) and
  `LICENSE-APACHE` (Apache-2.0, "Copyright 2022 - 2025 Zed Industries, Inc."). There is no AGPL
  file, and `script/check-licenses` fails the build if one appears or if any first-party
  `Cargo.toml` mentions AGPL.
- `README.md` ("Licensing") says: "Zed source code is licensed primarily under GPL-3.0-or-later,
  with Apache-2.0 components where marked."
- "Marked" means a `LICENSE-APACHE` or `LICENSE-GPL` symlink inside a crate folder, plus the
  `license` field of its `Cargo.toml` (`crates/gpui` is `Apache-2.0`, `crates/zed` is
  `GPL-3.0-or-later`). `.agents/` is not a crate and holds no licence marker, so the repository
  default applies: GPL-3.0-or-later. It is not Apache-2.0 material, and it is not AGPL.

GPL-3.0-or-later may be included in a GPL-3.0 project. This notice keeps the copyright holder,
the source and the licence with the file, as the licence requires. The licence text for GPL-3.0 is
the repository's own `LICENSE` file.

This is a reading of the repository's own statements, not legal advice. Had the file been marked
Apache-2.0 the result would be the same (also GPL-3.0 compatible); only an AGPL-only marking
would have blocked it, and none exists at this commit.
