# ADR-0089: Require Git 2.31.0 or newer

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-08 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Iteration 1 (proposed), kept for iteration 3 |

This record sets the oldest Git that gitMedussa runs with: 2.31.0. An older Git is refused at start-up with a clear message.

## Context

gitMedussa uses the user's own Git and checks its version at start-up ([ADR-0015](0015-use-the-git-installed-on-the-machine.md)). The Git engine package of iteration 1 proposed 2.31.0 on 2026-12-04, because the engine opens a repository with `git rev-parse --path-format=absolute` (2.31.0). Iteration 3 added a second hard requirement, `GIT_CONFIG_COUNT` (2.31.0), which switches off filter drivers ([ADR-0076](0076-switch-off-every-filter-driver-for-working-file-reads.md)).

## Options considered

From the section's "For the maintainer to decide": keep 2.31.0; raise it for security (for example to the Git Apple ships for macOS 27, not checked, at the cost of refusing older command line tools); or lower it to 2.25.0 by dropping `--path-format`, which is no longer possible because the iteration 3 reads need `GIT_CONFIG_COUNT`.

## Decision

From the old "Open" list:

> The minimum Git version: Git 2.31.0, proposed by iteration 1's package 4 (Git engine), in use (`MINIMUM_GIT_VERSION`) and kept by the maintainer on 2026-12-08. Evidence below.

Item 32 of the decisions of 2026-12-08:

> Minimum Git stays 2.31.0, confirmed by the maintainer (no change was proposed; the engine's use of `GIT_CONFIG_COUNT` means it cannot go lower).

The section "Decided: minimum Git version 2.31.0", with its evidence, follows unchanged:

Proposed 2026-12-04 by the Git engine package of iteration 1. Kept by the maintainer on
2026-12-08: no change was proposed, and the engine's use of `GIT_CONFIG_COUNT` means it cannot go
lower. gitMedussa refuses an older Git at
start-up with "Git X is installed, but gitMedussa needs Git 2.31.0 or newer".

**What the engine and the loader use, and since when.** Hard requirements fail on an older Git;
soft ones are ignored by an older Git, which then simply lacks that protection. Versions were
checked against Git's release notes (`Documentation/RelNotes`) or, where the notes are silent, by
finding the release tag that first contains the commit (GitHub compare of the merge commit
against the tags).

| Feature | Used for | Since | Kind | Evidence |
|---|---|---|---|---|
| `git rev-parse --path-format=absolute` | Opening: absolute git dir, common dir and `objects/info` in one run | 2.31.0 | hard | RelNotes 2.31.0: "git rev-parse can be explicitly told to give output as absolute or relative path with the `--path-format=(absolute\|relative)` option" |
| `git rev-parse --show-object-format` | Refusing SHA-256 repositories | 2.25.0 | hard | Commit 2eabd38313 "rev-parse: add a --show-object-format option", merged by 28014c1084, first in v2.25.0 (not in v2.24.0) |
| Incremental `--topo-order` / `--date-order` walk with a commit-graph | First rows before the walk ends (`--date-order` sets `topo_order` in `revision.c`) | 2.20.0 | soft (slower before) | Commit b45424181e "revision.c: generation-based topo-order algorithm", merge 62ca33e02a, first in v2.20.0 |
| Split commit-graph (`commit-graph-chain`) | Reporting a chain as present | 2.23.0 | soft | Merge 92b1ea66b9 `ds/commit-graph-incremental`, first in v2.23.0 |
| Generation numbers v2 (corrected commit dates) | Faster ordered walks with clock skew | 2.31.0 | soft | RelNotes 2.31.0: "The commit-graph learned to use corrected commit dates instead of the generation number" |
| `--no-optional-locks` / `GIT_OPTIONAL_LOCKS` | Reads take no locks | 2.15.0 | soft | RelNotes 2.15.0 |
| `core.fsmonitor` as a boolean | Neutralised with an empty value, which means "off" in every version (a hook path before 2.36, a boolean since) | 2.36.0 | none | `config.c` at v2.31.0 treats an empty value as no hook; merge 439c1e6d5d `jh/builtin-fsmonitor-part2`, first in v2.36.0, made it a boolean |
| `safe.directory` (refusal of a repository owned by someone else) | Recognised and explained (`Error::DubiousOwnership`) | 2.35.2, backported to 2.30.3, 2.31.2, 2.32.1, 2.33.2, 2.34.2; reworked in 2.30.4 to 2.35.3; worded "detected dubious ownership" from 2.38.0 ("unsafe repository" before) | soft | RelNotes 2.35.2 ("merges up the fixes that appear in v2.30.3, v2.31.2, v2.32.1, v2.33.2 and v2.34.2 to address ... CVE-2022-24765"), RelNotes 2.36.0 (the fixes "common with versions of Git 2.30.4, 2.31.3, 2.32.2, 2.33.3, 2.34.3, and 2.35.3"); `setup.c` at v2.35.2, v2.36.0, v2.37.0 and v2.38.0 for the wording |
| `GIT_NO_LAZY_FETCH` | A partial clone never fetches during a read | 2.45.0 | soft (`GIT_ALLOW_PROTOCOL=none` covers older Git; `-c protocol.allow=never` alone does not, because a repository's `protocol.<name>.allow` beats it) | RelNotes 2.45.0: "git --no-lazy-fetch cmd" ...; merge 2c206fc82a `jc/no-lazy-fetch`, first in v2.45.0 |
| `protocol.allow` | No transport at all during reads | 2.12.0 | soft | Commit f1762d772e "transport: add protocol policy config option", merge 9d540e9726, first in v2.12.0 |
| `GIT_ALLOW_PROTOCOL` | No transport during reads, whatever the repository's `protocol.<name>.allow` says | 2.3.10, 2.4.10, 2.5.4, 2.6.1 | soft | RelNotes 2.6.1 (same text in 2.3.10, 2.4.10, 2.5.4): "Restrict the allowed protocols to well known and safe ones" (CVE-2015-7545); `git help git` documents that it overrides any existing configuration |
| `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_<n>`, `GIT_CONFIG_VALUE_<n>` | Switching off every filter driver for runs that read working files (iteration 3); a name with `=` or capitals, which `-c` cannot carry, passes as it is | 2.31.0 | hard (an older Git ignores the variables, so its `status` would run the filters) | RelNotes 2.31.0: "Two new ways to feed configuration variable-value pairs via environment variables have been introduced"; `Documentation/git-config.txt` at v2.31.0 |
| `status --porcelain=v2 -z --branch --no-ahead-behind --untracked-files=normal --ignored=no --find-renames --ignore-submodules=dirty` | The status of the work tree (iteration 3) | 2.31.0 or older | hard | `Documentation/git-status.txt` at v2.31.0 lists each option |
| `check-attr -z --stdin`, `ls-files --debug -z`, `ls-files --others --exclude-standard -z`, `git --literal-pathspecs`, `config -z --includes --get-regexp` | Attributes of working files, recorded sizes, untracked folder listing, filter drivers (iteration 3) | 2.31.0 or older | hard | `Documentation/git-check-attr.txt`, `git-ls-files.txt`, `git.txt` and `git-config.txt` at v2.31.0 |
| `log -g --ignore-missing` on `refs/stash` | Listing every stash without the `stash` or `reflog` commands (iteration 3) | 2.31.0 or older | hard | `Documentation/rev-list-options.txt` at v2.31.0 (`--walk-reflogs`, `--ignore-missing`); `revision.c` at v2.31.0: a missing argument under `--ignore-missing` still counts as given, so nothing else is walked |
| `for-each-ref --format` with `%(HEAD)`, `log -z --format=%H %P %an %ae %at %s` | The loader's ref list and walk | 1.9 and older | hard | RelNotes 1.9.0 (`%(HEAD)`) |
| `for-each-ref --format=%(refname)%00%(objectname)%00%(upstream)%00%(upstream:track) -- <ref names>` | Counting ahead and behind in batches, by exact ref name (fix round after iteration 3) | 2.31.0 or older | hard | `Documentation/git-for-each-ref.txt` at v2.31.0 (`%(upstream)` with `:track`, `%(objectname)`; a pattern matches "completely or from the beginning up to a slash", so the caller keeps only the names it asked for); `builtin/for-each-ref.c` at v2.31.0 calls `parse_options` with no flags, so `--` ends the options |

**What users have.**

| Source | Git |
|---|---|
| This Mac (macOS 27, current command line tools) | 2.54.0 (Apple Git-157) |
| Apple's open-source Git releases (`apple-oss-distributions/Git` tags, `GIT-VERSION-GEN`) | Git-130: 2.30.1; Git-132: 2.32.0; Git-133: 2.32.1; Git-136: 2.37.0; Git-137.1: 2.37.1; Git-143: 2.39.2; Git-145 and Git-146: 2.39.3; Git-154: 2.39.5; Git-155: 2.50.1 |
| Apple, "About the security content of Xcode 14.1" (for macOS Monterey 12.5 and later) | "updating to git version 2.32.3" |
| Last Xcode for macOS 12 Monterey (Apple developer forum) | Xcode 14.2 |
| Git for Windows, latest release (GitHub, 2026-11-30) | v2.56.1.windows.2 |
| GitHub-hosted CI runners (`spikes/git-cost`, 2026-12-01) | 2.56.1 on macOS, 2.56.1.windows.1 on Windows |

**Reading.** The binding requirements are `--path-format=absolute` and, from iteration 3,
`GIT_CONFIG_COUNT` (both 2.31.0). Without `GIT_CONFIG_COUNT` a Git older than 2.31.0 would run a
repository's clean filters during a status read, so the minimum can no longer be lowered. Every
Apple Git from Git-132 (2.32.0) on passes, and so does any Git for Windows of the last five years.
Since 2026-12-05 the minimum macOS is 27, so the macOS 12 case that this table once covered (a Mac
on macOS 12.0 to 12.4 with old command line tools, possibly Git-130, 2.30.1) no longer applies.
Which Git Apple ships for each macOS 27 release is not checked; the one data point is this Mac
(2.54.0, Apple Git-157). Whether every Mac on macOS 27 passes 2.31.0 is therefore not checked.

**Not covered by a version number.** Git's security fixes are backported to older release lines
(for example the `safe.directory` check reached 2.30.3 and 2.31.2), so a version triple cannot
say whether an installed Git has a given fix; Apple also patches its own builds. gitMedussa does
not try to judge that; the engine's own protections (see `GitCommand` in
`crates/gitmedussa-core`) do not depend on it.

**For the maintainer to decide.** Keep 2.31.0, or raise it for security (for example to the
Git that Apple ships for macOS 27, which is not checked, at the cost of refusing older command
line tools). Lowering it to 2.25.0 by dropping `--path-format` is no longer possible: the
working-tree reads of iteration 3 need `GIT_CONFIG_COUNT` (2.31.0).

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- Every Apple Git from Git-132 (2.32.0) on passes, and so does any Git for Windows of the last five years.
- Whether every Mac on macOS 27 ships at least 2.31.0 is not checked; the one data point is the maintainer's Mac (2.54.0).
- Features newer than 2.31.0 are used only where an older Git simply lacks the protection (soft requirements), such as `GIT_NO_LAZY_FETCH` (2.45.0).
- Options used by later runs (blame, file history) were checked only on 2.54; see [Blame in the core](../../architecture/notes/blame-core.md) and [The file history runs](../../architecture/notes/file-history-runs.md).

## As built

`MINIMUM_GIT_VERSION` in [`crates/gitmedussa-core/src/git/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/mod.rs); see [The Git process](../../architecture/git-process.md).

## Related

- [ADR-0015](0015-use-the-git-installed-on-the-machine.md), [ADR-0052](0052-require-macos-27.md), [ADR-0076](0076-switch-off-every-filter-driver-for-working-file-reads.md).

Moved from the old decisions file: Open list, "The minimum Git version"; Decided: minimum Git version 2.31.0; Decisions of 2026-12-08, item 32. The [source map](source-map.md) lists where every part of that file went.
