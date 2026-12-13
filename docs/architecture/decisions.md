# Architecture and technology decisions

Decisions agreed with the maintainer after the stack research
([docs/research/desktop-git-client-stack-options.md](../research/desktop-git-client-stack-options.md)).
Design decisions are in [docs/design/decisions.md](../design/decisions.md).

## Decided

| Topic | Decision | Date |
|---|---|---|
| Core language | Rust, for the core (Git access, commit graph, data). No garbage collector, the lowest memory floor of the options researched. | 2026-11-30 |
| Git engine | The `git` program does the Git work, as in GitHub Desktop, VS Code, Zed and GitKraken. Reads go through a long-lived `git` process (see "Git read path" below). | 2026-11-30 |
| Which Git | The Git already installed on the machine. gitMedussa bundles none; it checks the version at start-up and says clearly when Git is missing or too old. | 2026-11-30 |
| Platforms | macOS on Apple Silicon; Windows on x64 and ARM64. Intel Macs are not supported; a fork can add them. Linux is out of scope. | 2026-11-30 |
| Releases | Unsigned builds published on GitHub. Code signing and notarisation can be added later without changing the application. | 2026-11-30 |
| Accessibility | Screen-reader support is not a goal of the application. | 2026-11-30 |
| How the UI toolkit is chosen | By measurement: the same small throwaway probe is built in GPUI and in Slint and measured on a Mac and in a Windows 11 ARM virtual machine. Numbers from the virtual machine are indicative only. | 2026-11-30 |
| Probe pass marks (on the Mac, 100,000-commit data) | First drawn rows in under 300 ms warm and under 1 s cold. Under 100 MB of memory idle, and under 10% growth after five minutes of scrolling. 95% of scroll frames within one screen refresh and none over 33 ms. Drag onto a row and the right-click menu work on both systems. | 2026-11-30 |
| Probe decision rule | A candidate that misses a pass mark on the Mac drops out. If both pass, the maintainer chooses on look and feel, how the test-first behaviour went, and how well Claude worked with each toolkit. If both fail, work stops and Tauri or two native front ends are reconsidered. | 2026-11-30 |
| Probe code | Lives under `spikes/` in this repository. Kept as frozen reference only: it may be read, not copied into the product, and is not maintained. The product starts clean and test-first. | 2026-11-30, kept as reference 2026-12-03 |
| Testing in probes | Shared core code is test-driven as usual. Each probe has one interface behaviour written test-first (drag a row onto a row); the rest of the probe UI is untested throwaway code. This exception covers probes and spikes only. | 2026-11-30 |
| UI toolkit | GPUI. The maintainer is happy with how it runs, judged further measuring to be effort spent on edge cases of very large repositories that most people will not notice, and prefers how GPUI draws the commit graph: in the Slint probe the branch lines look stepped, on Windows and on the Mac. Read strictly, the probe decision rule said "both fail: stop and reconsider" (GPUI missed the two frame-timing marks, Slint missed start-up and idle memory). The maintainer set the frame-timing marks aside for GPUI after watching it scroll, judging them stricter than the goal needs. This is a maintainer decision that overrides the rule, not a clean pass. Numbers and caveats: [UI toolkit probe results](../research/ui-toolkit-probe-results.md). | 2026-12-02 |
| Git read path | One or a few long-lived `git` processes are kept open for reads (objects, diffs, blame input). Writes such as commit or push start `git` each time. No in-process Git library. Starting `git` costs about 9 ms on macOS, 34 ms on Windows x64 and 46 ms on Windows ARM64 (GitHub-hosted machines); an open process answers in about 0.05 ms. | 2026-12-03 |
| Milestones and milestone 1 scope | Four milestones. 1: a read-only viewer (graph, commit details, diff views, left panel, uncommitted changes read-only, automatic refresh, search, fuzzy finder, repository tabs, file history and blame). 2: stage, commit, branches, fetch, pull, push. 3: right-click and drag-and-drop actions. 4: merge conflict tool and interactive rebase. File history and blame moved from 4 into 1. Milestone 1 is built in iterations 0 to 5. See the [roadmap](../roadmap.md). | 2026-12-03 |
| Iteration branch flow | One go covers one whole iteration. Subagents work in parallel on small branches, each in its own worktree; reviewed work is merged into `iteration/<n>-<name>`, never into main. The maintainer gets one pull request into main, with a summary and builds to try. | 2026-12-03 |
| Independent review | Every piece of work is reviewed by a second subagent that did not write it before it is merged into the iteration branch. Sensitive code keeps the stricter rule: Opus writes it, a separate reviewer checks it. | 2026-12-03 |
| Park and continue | The main agent does not block on a question while other work can go on. It takes the conservative choice or leaves that piece, lists every open question and assumption in the end-of-iteration report, and stops only for something risky or irreversible, or when nothing else can move. | 2026-12-03 |
| Installers from the start | Every iteration ends with a runnable application on both systems, built by CI: a `.dmg` for macOS and a Windows installer for x64 and for ARM64, unsigned. | 2026-12-03 |
| Speed gates and who benchmarks | Gates per iteration (limits lifted on 2026-12-10, see the decisions of iteration 4 below; they were 300 ms and 100 MB until then): first rows under 350 ms warm, idle memory under 120 MB, memory growth under 10% after five minutes of scrolling. Frame timing is recorded and a clear drop is flagged, but it does not fail an iteration. No timing checks in CI. At the end of each iteration the main agent runs one benchmark script on the maintainer's Mac (100,000-commit data) and records the figures in the repository. A missed gate means a retry; after three failed attempts the figures become recorded, not gated, and the maintainer decides. Conditions are in the [roadmap](../roadmap.md). | 2026-12-03 |
| Component library trial before adoption | `gpui-component` (Longbridge) gets a time-boxed trial first, at the start of iteration 0, in `spikes/trial-gpui-component/` as one last probe. It is adopted only if the cost is small. | 2026-12-03 |
| Syntax colouring in diffs | Not in milestone 1. A later milestone, measured against the memory budget before adoption. | 2026-12-03 |
| Agent tooling | Anthropic's rust-analyzer plugin; a copy of the Zed team's GPUI test skill in this repository's skills folder, if its licence allows; a project GPUI rules skill of our own, each rule checked against GPUI's source. Rust workflow commands are not added to CLAUDE.md: they belong in subagent briefs and CI. | 2026-12-03 |
| Benchmark results | Results are recorded in the repository under `docs/benchmarks/`, one folder per iteration attempt, with an index in its README. See [docs/benchmarks/README.md](../benchmarks/README.md). | 2026-12-03 |
| Parallel work | Parallel subagents work in separate git worktrees under `.worktrees/`, each with its own build folder, at most two builds at once. See [parallel-work.md](../development/parallel-work.md). | 2026-12-03 |
| UI parts | UI parts are built by us on Zed's GPUI. `gpui-component` is not adopted: the trial put it outside all three limits (start-up, idle memory, binary size), see `spikes/trial-gpui-component/NOTES.md`. | 2026-12-04 |
| GPUI pin | The GPUI pin stays on the Zed commit in use, `7ac54b354902618be46dccf90c06edffdf0b87dd`, the same as the probe. Moved on 2026-12-10 to `0b8d056a5f11bb26f25ab3370523102612b20d84`: see "Decision of 2026-12-10 (fix round after iteration 3): the GPUI pin" at the end. | 2026-12-04 |
| Milestone 1 never writes into a repository | When the commit-graph file is missing, the history loads slower and, when the history has 10,000 commits or more (the maintainer's decision of 2026-12-05), the application shows a hint with the Git command that creates it. It does not create the file itself. Measured on the Mac, first commit after about 65 to 95 ms with the file and 520 to 630 ms without it (`spikes/git-cost/README.md`). | 2026-12-04 |
| When the long-lived `git` process is built | The long-lived `git` process for single-object reads is built in iteration 2, together with its first user (commit details and diffs). Iteration 1 reads the history with one streaming `git` run per load. This refines the "Git read path" row above, which stays as decided. | 2026-12-04 |
| Test-first exception | Code that GPUI's test platform cannot observe (pixel painting, window size and placement, the program entry point, quit behaviour) may be written without a test. Everything else stays test-first, and each end-of-iteration report lists exactly which code used this exception. This is a standing exception to test-driven development, approved by the maintainer; it is also in `CLAUDE.md`. | 2026-12-04 |
| Diff engine | Git lists the changed files and hands over file contents. Rust computes the line diff with `imara-diff` (the library gitoxide uses; as built, its maintained copy `gix-imara-diff` 0.3.4, see the iteration 2 proposals below), plus word-level changes and ignore-whitespace in Rust. | 2026-12-04 |
| Diff safety | External diff programs and textconv filters are never run. Every diff-related `git` run passes `--no-ext-diff --no-textconv`. | 2026-12-04 |
| Long-lived `git` process | One `git cat-file --batch` per open repository serves file contents (measured 0.01 to 0.07 ms per request in `spikes/git-cost/README.md`). It is shut down when the repository is closed. | 2026-12-04 |
| Merge commits | A merge commit is compared with its first parent. | 2026-12-04 |
| Large diffs | Very large diffs are not loaded until the user asks. | 2026-12-04 |
| Binary file hashes | The MD5 of a binary file is computed only on request (a click). | 2026-12-04 |
| File watcher | Our own thin calls to the operating system, not the `notify` crate: FSEvents on macOS (one stream on a dispatch queue, no thread of ours), `ReadDirectoryChangesW` on Windows (one thread, one handle for the whole tree, 64 KiB buffer). Picked by measurement under the maintainer's rule of 2026-12-06: on the benchmark repository `notify` costs about 0.5 MB more physical footprint (2.2 MB against 1.7 MB, three runs each), which is within 1 MB, so the option with fewer dependencies wins (none new, against 4 new crates on macOS and 3 on Windows). `notify` also adds 3 threads instead of 1 and makes about 14 context switches a second at idle, the native option none. Method and figures: [watcher-comparison.md](watcher-comparison.md). Open for the maintainer: the cost of owning the unsafe calls, and Windows code that was only compiled and self-checked in CI, not run here. | 2026-12-06 |

## Open

Waiting for the maintainer's confirmation:

- PROPOSALS of iteration 2, all in use: see "PROPOSAL, in use: iteration 2 diff and details
  choices" below.
- PROPOSAL: large diffs are not loaded above 20,000 lines or 5 MB until the user asks. See the
  [roadmap](../roadmap.md), iteration 2 assumptions. *As built:* 5 MiB (5,242,880 bytes), and
  "Load anyway" is refused above 500,000 lines in total and above 1 GiB a side.
- PROPOSAL: the changed-file list uses one short `git` run per selected commit, because the
  long-lived form has no end-of-reply mark. See the [roadmap](../roadmap.md), iteration 2
  assumptions. *As built:* two concurrent `git diff-tree` runs per commit, one for the list and one
  for the counts.
- The crate layout (`gitmedussa-core`, `gitmedussa`): proposed and in use.
- The macOS bundle identifier `io.github.davidbejar.gitmedussa`: proposed and in use. (The
  minimum macOS is no longer part of this proposal: it is decided, see the next entry.)
- Minimum macOS 27.0: decided by the maintainer on 2026-12-05. GPUI itself would allow 12.0.
- Windows installer technology: Inno Setup 6, chosen by package d and in use, awaiting the
  maintainer's confirmation.
- `panic = "abort"` in the release profile: in use, and a panic in our own background code ends
  the app.
- The minimum Git version: Git 2.31.0, proposed by iteration 1's package 4 (Git engine), in use
  (`MINIMUM_GIT_VERSION`) and kept by the maintainer on 2026-12-08. Evidence below.

## Decided: minimum Git version 2.31.0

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

## PROPOSAL, in use: graph layout and benchmark window rules

Built in iteration 1 (packages 8 and 9), in use, awaiting the maintainer's confirmation.

- **Graph layout.** The graph view switches to the mockup's compact layout (no header, and one
  relative-date column on the right) when the centre is narrower than 734 px, and shows six columns
  with a header (branch and tag labels, graph, message, author, date, SHA) when it is wider
  (`columns::budget` in `crates/gitmedussa/src/graph/columns.rs`; see `crates/README.md`).
- **Benchmark window.** Benchmark runs pin the window to 1280 by 800 logical points and lift the
  frame cap of an inactive window (`PINNED_WINDOW` and `inactive_frame_interval = None` in
  `crates/gitmedussa/src/bench/mod.rs`).
- **When a benchmark run is not official.** A run with a frame interval of 1 s or more (the window
  stopped drawing), with a window that is not the pinned size, or (scroll) with a window that is
  not the active one at the end, is reported as a problem of the result
  (`tools/bench/analyze.py`; see `docs/benchmarks/README.md`, "Window").

## PROPOSAL, in use: iteration 2 diff and details choices

Built in iteration 2 and awaiting the maintainer's confirmation. Figures were measured on the
maintainer's Mac unless said otherwise. Windows was not measured. The outcome and the open points
are in the [roadmap](../roadmap.md).

| Topic | Choice taken | Alternative |
|---|---|---|
| Diff library and crates | `gix-imara-diff` 0.3.4 (gitoxide's maintained copy of `imara-diff`), because `imara-diff` 0.2.0 takes quadratic time on repeated lines. Also `md-5` 0.10.6, `embed-resource` 3 at build time for the Windows icon, and `bstr`. | `imara-diff` 0.2.0 |
| Large-diff limit | 20,000 lines or 5 MiB (5,242,880 bytes), old plus new. "Load anyway" loads it. | A different limit |
| Ignore whitespace | Ignores space, tab, CR and LF, as Git's `-w` does for these. | |
| Algorithm above 100,000 lines | Myers instead of histogram (`HISTOGRAM_MAX_LINES`). 1,000,000 lines a side with evenly spaced changes went from 22.5 s to 91 ms. | Histogram everywhere |
| Refusing "Load anyway" | Above 500,000 lines in total (`MAX_FORCED_LINES`) and above 1 GiB a side, because Myers is slow on one input: both sides drawn from 16 repeated lines took 1.17 s at 250,000 lines a side and 9.2 s at 1,000,000. | A larger limit |
| Cancelling a running diff | Not possible, because the library has no hook. A diff runs on its own thread, one running and one waiting, and stale results are dropped. | Fork the library to add a cancel check (not done without approval) |
| Changed-file list | Two concurrent `git diff-tree` runs per commit, for the list and for the counts. A 3-file commit: list 12.7 ms, counts 13.5 ms, against 12.7 ms for one run. 20,000 files: list about 31 ms against about 800 ms. | One run per commit, as the roadmap assumed |
| Reader processes during a diff | Two more `git cat-file` processes (about 11.5 MiB) while a diff is open, closed when it closes. The first file after that pays about 65 ms. | Keep them until the next commit is selected |
| Cancelling a `git` read | A newer request cancels a read only after it has been stuck for 100 ms (`STALLED_READ_AFTER`). Large reads and MD5 streams are cancelled at once. Not measured on Windows or on large repositories. | Cancel at once |
| Closing a diff | Selecting another commit, the work-tree row or nothing closes it. | |
| Word-level marks | Words inside strings and comments are marked. Lines are paired by similarity above 40% within a window of 16. Blocks over 64 lines, and lines over 4,096 bytes or 1,024 tokens, get no marks. | |
| Commit details | A fixed header, a scrolling message block and a separately scrolling, virtualised file list. The commit-object parser lives in the details worker, because the store has no message body. | |
| Menus and shortcuts | Native menu bar on macOS (the application menu holds About gitMedussa above Quit with Cmd+Q; the separator between them is a working choice that follows the Mac convention, see the design decisions). None on Windows in the pinned GPUI: Ctrl+O and the tab "+" open, the tab "×" closes. Opening the folder already open reloads it. | |
| Memory after a large diff (macOS) | The heap is freed (live heap 5.1, 43.6 and 5.1 MB over five cycles, with a counting allocator in tests) but the process footprint stays above its starting level. A review with the real worker on a 200,000-line file: 27.1 MB before any diff, then about 15, 22 and 26.5 MB above that after cycles, then flat. The official benchmark (a different run, 100,000-commit repository open): 95.4 MB before, 97.5, 122.2, 115.4, 122.8 and 114.0 MB closed. Both show the macOS allocator keeping freed buffers. Presizing buffers is an open question. This is in iteration 3 (decided 2026-12-06). | |

Not done in iteration 2, now decided for iteration 3 (see "Iteration 3: left panel, uncommitted
changes, automatic refresh" below): protection of working-tree diffs against clean filters;
`stash` and `reflog` have no safe builder. Still open, not decided there: signature display would
start `gpg.program`; the work-tree check and replacing `GIT_IMPLICIT_WORK_TREE` with `--bare`.
A hung `git --version` or `git rev-parse` in the open step cannot be cancelled by the program,
but since iteration 3 it is stopped like every other run: one-shot, streamed or on a long-lived
reader, a run has a silence watchdog (the user is asked after 30 seconds without output, a
refresh is stopped after 45; see `git/silence.rs`). `DRAIN_LIMIT` (1 MiB) is an estimate.

Since then, in iteration 3 (package 2): the work-tree check is done (see "Which work tree is
read" below); replacing `GIT_IMPLICIT_WORK_TREE` with `--bare` was not needed by the iteration 3
reads and is left as is.

## Iteration 3: left panel, uncommitted changes, automatic refresh

Decided in the interview of 2026-12-06. Full text and work packages are in
[docs/roadmap.md](../roadmap.md). Items marked PROPOSAL are the working choice until the maintainer
confirms them; items marked TO VERIFY are settled by a package and reported.

| Topic | Decision | Date |
|---|---|---|
| What is watched | Both the `.git` folder and the working files. Events from ignored folders are discarded without running Git. A burst of events is grouped into one refresh. | 2026-12-06 |
| When a refresh runs on macOS | While any part of the window is visible (macOS reports a fully covered window). One refresh happens when the window comes back. | 2026-12-06 |
| When a refresh runs on Windows | Only while gitMedussa is the active window (Windows reports minimised and hidden windows, not covered ones). One refresh happens when the window comes back. | 2026-12-06 |
| Keeping the user's place | A refresh keeps the selected commit selected and in place on screen. If it no longer exists, the selection moves to `HEAD` and the details panel says the commit is gone. An open diff stays open if its file still exists. | 2026-12-06 |
| A folder that cannot be watched | The manual Refresh still works, and the window still refreshes once each time it becomes active. The user sees a note in the status bar (see the design decisions). | 2026-12-06 |
| Watcher library comparison | A first package measures the Rust `notify` crate against calling macOS and Windows directly, for memory and threads, on the benchmark repository against the 100 MB idle-memory gate. The subagent picks and reports. | 2026-12-06 |
| Pick rule | PROPOSAL: lower idle memory wins; within 1 MB, the option with fewer dependencies. | 2026-12-06 |
| Git time-out, user's command | After 30 seconds without output the user is asked "Git is not answering. Keep waiting or stop?"; nothing is stopped without the user's click. Decided 2026-12-08: loading a large history is not cut off while rows keep arriving; only 30 seconds without any output asks the question. | 2026-12-06 |
| Git time-out, automatic refresh | A command started by the automatic refresh is stopped by itself after 45 seconds without output, with a note in the status bar. Decided 2026-12-08, changed from the first proposal: it is retried once by itself after a pause of 3 minutes (a parameter in code, 3 minutes for now); if that retry is stopped too, nothing more is tried until the next change on disk or a manual Refresh. | 2026-12-06 |
| Repository-configured programs | Programs named by the repository's configuration (clean filters, Git LFS for example) are never run. Sensitive code: Opus writes it, tests first, and a second Opus reviews it. | 2026-12-06 |
| To verify | TO VERIFY, settled by the first Opus package and reported: whether `git status` itself runs a repository's filters for some files; how older stashes are listed safely, since the safe command builder refuses `stash` and `reflog` today. | 2026-12-06 |
| To verify, settled: filters | Settled by package 2: yes, `git status` and a working-tree diff run a repository's clean filter (and process filter) for a file whose stat data changed but whose size did not, or that is racily clean. Experiment on Git 2.54 and the 2.31 source (`ie_modified` → `ce_modified_check_fs` → `ce_compare_data` → `index_fd` → `convert_to_git` → `apply_filter`). Stopped by switching every driver off through `GIT_CONFIG_COUNT`; details in "PROPOSAL, in use: iteration 3 safe reads of the work tree and the stashes" below. | 2026-12-07 |
| To verify, settled: stashes | Settled by package 2: every stash is listed with `git log -g --ignore-missing ... refs/stash` through the safe log builder; `stash` and `reflog` stay refused. Details below. | 2026-12-07 |
| Speed gates | The three existing gates (first rows, idle memory, growth) stay and run on the unchanged `synthetic-100k` data, now with the watcher running and the left panel filled. | 2026-12-06 |
| Speed, recorded and not gated | The time from a change on disk to the view showing it, idle processor use with the watcher on, and the time for the ahead and behind counts. | 2026-12-06 |
| Second data set | A data set with 500 branches, 500 tags and a few stashes is added. The same measurements on it are recorded without gating. | 2026-12-06 |
| Watcher tests | The logic (filtering events, grouping a burst, incremental update) is test-first with injected events. A few end-to-end tests use real files on macOS arm64, Windows x64 and Windows ARM64, with generous timeouts. No new test exception. | 2026-12-06 |

## PROPOSAL, in use: iteration 3 safe reads of the work tree and the stashes

Built in iteration 3 (package 2) and awaiting the maintainer's review. Git versions below are
2.31.0 (the source read) and 2.54.0 (this Mac, where the experiments ran).

**Do `git status` and a working-tree diff run filters? Yes.** Experiment: a file with a clean
filter whose modification time changed but whose size did not (or a racily clean one) makes a
plain `git status` and a plain `git diff` run the clean filter, twice. The 2.31.0 source says
why: `ie_modified` (`read-cache.c`) finds the stat data changed and calls
`ce_modified_check_fs`, then `ce_compare_data`, then `index_fd` (`object-file.c`), then
`convert_to_git` (`convert.c`), which runs `apply_filter`. That is the clean command or the
long-running process. The same path runs for `ls-files --modified` and for the "is this
submodule dirty" check, which runs `git status` inside each submodule with the submodule's own
config.

**How it is stopped.** `apply_filter` runs nothing when the command is empty (`cmd && *cmd`,
`drv->process && *drv->process`). Before each run that reads working files (`status`,
`ls-files`), gitMedussa lists the filter drivers the repository's config knows
(`git config -z --includes --get-regexp '^(filter\..+|core\.autocrlf)$'`) and sets, for each
one, `clean`, `smudge` and `process` to empty and `required` to `false` (a required filter that
runs nothing makes Git stop with "clean filter failed"), through `GIT_CONFIG_COUNT` and its pairs.
Environment pairs are not split at `=`, so any driver name passes. `core.useBuiltinFSMonitor` is
also set to `false`. Submodules: `--ignore-submodules=dirty` stops Git from running `status`
inside them; a new commit checked out in a submodule is still shown. These are fixed parts of the
typed runs `Status`, `IgnoredFolders`, `IndexSizes` and `Untracked` (package 2b; `IgnoredFolders`
from iteration 3): no caller can add an option or a variable to them, and a `ConversionConfig`
can only come from the config read itself.
Proven by tests that first show plain Git running each trap (`tests/work_tree_runs.rs`,
`tests/work_tree_traps.rs`, and the engine's `git/run/hostile.rs`).

**What it costs.** Without the filter, a filtered file whose stat data changed but whose content
did not shows as modified (Git LFS files after a checkout, for example). gitMedussa leaves such an
entry out when only the filter could tell: a plain unstaged modification of a regular file whose
`filter` attribute names a driver with a clean or process command, and whose size recorded in the
index (`ls-files --debug`) is 0 or equals its size on disk (a size of 0 for the empty blob with a
non-empty file is a change and is listed). These are counted (`WorkTreeStatus::filtered_unknown`);
racily clean files, written in the same second as the index, are among them. A file whose size did
change is listed. Its diff is "not available" (`WorkTreeDiff::UsesFilter`), as is one with a
`working-tree-encoding` other than UTF-8 (`UsesEncoding`). The diff of the file on disk is made by
gitMedussa from the index blob and the file it reads itself, with Git's line-ending and `ident`
conversion ported from `convert.c`.

**Only the runs the product needs.** Package 2b replaced the allow-list and its option checks
with typed runs (see "Typed runs" in the threat model below): the engine can start only the
command lines of its own fixed templates, so `diff`, `difftool`, `grep`, `hash-object`, `stash`,
`reflog`, any other subcommand, any option such as `--output`, `--remerge-diff`, `-v` on
`status` or `--edit` on `config`, and any format or variable a caller would add can no longer be
expressed at all.

**Which work tree is read.** Only one whose own `.git` is this repository's git dir (the folder,
or a "gitdir:" file), and only when the opened folder is inside it. A `core.worktree` naming a
folder above or beside the opened one is not read.

**Residual gap.** The config is read once before each run; a change between that read and the run
(a new driver) is not covered.

**Stashes.** `stash` and `reflog` are never run. Every stash is read with the typed run `git log
--no-ext-diff --no-textconv --submodule=short -g -z --ignore-missing
--format=%H%x00%P%x00%ct%x00%gd%x00%gs refs/stash --`. An entry whose commit does not have two or
three parents is left out. Each number comes from `%gd`, since Git skips an entry whose commit is
missing without renumbering the others. The base of a stash is its first parent, and it may be on
no branch (its branch was deleted, or it was made on a detached `HEAD`). The graph loader walks
only `--branches --remotes --tags`, so such a base is not in the graph unless the stash bases are
added as extra starting points of the walk (the base ids, not `refs/stash`, which would also bring
in the helper commits for the index and the untracked files).

How the history load finds its stashes in the files and the reftable format is decided in items
1 to 4 of the decisions of 2026-12-09 (stash gaps); how the fixes package built it follows them, as
a working choice.

## PROPOSAL, for the maintainer: threat model for reading a repository

Proposed in iteration 3 (package 2). Not yet confirmed. The maintainer did not accept the residual
cases as decided on 2026-12-08: it stays a proposal until the security pass in the code review and
documentation iteration at the end of milestone 1, where it is decided. The environment rule inside
it is decided (see below).

**Defended.** Opening and refreshing a repository someone else made (cloned, downloaded,
unpacked) must not:

- run any program its config, attributes or hooks name (filters, textconv, external diff,
  fsmonitor, hooks, pager, signature programs), nor one named by a submodule's config;
- write to it (no index refresh, no lock files, no reflog);
- read, through gitMedussa's own reads, files outside the opened work tree (a `core.worktree`
  elsewhere, a symlink or junction in the work tree). Git itself still reads the files the
  config names (`include.path`, `core.attributesFile`, `core.excludesFile`,
  `objects/info/alternates`), and the object reader can show objects found through alternates;
  none of these runs a program;
- use the network (no lazy fetch in a partial clone, no transport).

**Not defended.** Someone who can write to the repository or the work tree while gitMedussa reads
it:

- the config race: a filter driver added between the config read and the `git` run;
- the swap of a folder in the middle of a path for a symlink (macOS) or a junction (Windows)
  between the check of each folder and the open of the file. The last part of the path is opened
  without following a link on both systems; the folders before it are only checked.

**Residual case.** A folder above the opened one is still read when the repository's
`core.worktree` names it and that folder holds its own `.git` (a file, or a symlink) naming this
git dir: it then claims the repository as its work tree, as a linked worktree or a separate git
dir does.

**Typed runs (package 2b).** Nobody outside the Git engine can express a Git run. The engine
(`crates/gitmedussa-core/src/git/run.rs`) holds a closed set of typed runs, one per run the product
makes: `--version`, the open (`rev-parse`), the history (`log`), the refs, `HEAD`, the remotes,
four tracking listings (`for-each-ref`: the upstreams with every tip, every count, the count of one
branch, and the count of a batch of named branches), the two object readers (`cat-file --batch` and
`--batch-check`), `check-attr`, the conversion config read (`config`, which since the fix round
after iteration 3 also reads `core.ignoreCase`), the `core.ignoreCase` read (`config --type=bool
--get`, added by fixes package B; since the fix round, made only for a value whose meaning differs
between the supported Git versions or that Git refuses), the changed files (`diff-tree`, two runs),
the stashes (`log -g`, which the history load runs in a reftable repository only), the ref format
(`rev-parse --show-ref-format`), `status`, the ignored folders for the file watcher (`status
--ignored=matching`), the index sizes and the untracked folder (`ls-files`). It builds every command
line from a fixed template; a caller passes typed values only: object ids (hex by construction), a
ref name checked like `git check-ref-format` and never starting with `-` (a single ref name on a
command line starts with `refs/heads/` by construction; the batch count's names follow `--`, are
under `refs/heads/` or `refs/remotes/`, contain no glob character, and are at most 64 names and
8 KiB, well inside the 32,767 characters of a Windows command line), paths (after `--`, with
`--literal-pathspecs`, or through stdin), numbers and closed enums. There is no public builder, no
option or format string, no environment variable and no feature flag. The engine guarantees, for
every run:

- an explicit `--format` with a `%` wherever Git would read `format.pretty` or a `pretty.<name>`
  alias; no `%G` or `%(signature)`, no `--show-signature`, `--output`, `-O`, `--remerge-diff`,
  `-v` on `status`, `--ext-diff` or `--textconv`; `config` only in two fixed read forms (the
  conversion keys with `core.ignoreCase`, and `core.ignoreCase` alone);
- `--no-ext-diff --no-textconv --submodule=short` right after `log` and `diff-tree`; every
  filter driver switched off for `status` and `ls-files`, and `--ignore-submodules=dirty` on
  `status`;
- paths read as names, never as patterns or pathspec magic: tests list `[a].txt` beside `a.txt`
  and, on unix, folders named `:(glob)x`, `:` and `:!x`, and fail without
  `--literal-pathspecs`;
- the environment: the process environment without every `GIT_*` variable (in any case) and without
  `LANGUAGE`, `PAGER`, `EDITOR`, `VISUAL` and `SSH_ASKPASS`; then the engine's fixed variables
  (`GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_LAZY_FETCH=1`,
  `GIT_ALLOW_PROTOCOL=none`, `LC_ALL=C`); then the run's own fixed ones (`GIT_IMPLICIT_WORK_TREE=0`
  without a work tree, `GIT_FLUSH=0` for the history, the `GIT_CONFIG_COUNT` filter overrides for
  working-tree runs). Inherited on purpose: the rest of the user's own environment, which the
  user's Git reads too: the home and profile variables (`HOME`, `XDG_CONFIG_HOME`, `USERPROFILE`,
  `APPDATA`), `PATH`, the temporary folder, the loader variables (`DYLD_*`, `LD_PRELOAD`) and the
  proxy variables. Because every `GIT_*` variable goes, a user's `GIT_CONFIG_GLOBAL`,
  `GIT_CONFIG_SYSTEM` or `GIT_CONFIG_NOSYSTEM` goes too: Git then reads the default user and system
  config even if the user redirected them. Decided 2026-12-08: Git inherits the environment except
  every `GIT_*` variable and the pager and editor variables, which are removed; gitMedussa then
  sets its own fixed ones. The alternative, an allow-list of inherited variables, closer to "a
  fixed list" but at risk of breaking Git for Windows, which CI covers and this Mac cannot, was
  refused.

A table test pins the exact command line, environment, starting folder and stdin of every run. A
new run does not compile until the test's chain of samples and its list of kinds have an arm for
it; an arm that ends the chain early would hide it, so the test also counts the variants declared
in `run.rs` and fails unless the chain reaches every one. Its sample then needs a pinned row of
its own kind with the command line it builds. A second test scans the product sources for
`Command::new`, `process::Command` and `process::{..Command..}` and compares the files that name
them with an exact list. Another test runs each run against a
repository armed with trap programs (textconv, external diff, merge driver, signature programs,
pager, clean, smudge and process filters, fsmonitor, an ssh command and an upload-pack) and hostile
data (a branch `--output=x`, a tag `-t`, a remote `--upload-pack=x`, a branch `evil` beside a
`pretty.evil` alias and `format.pretty=evil`, a stash message of format directives, paths starting
with `-` or holding a line feed): no trap fires, nothing in the folder changes, no file is written.
A source scan pins the engine's command file as the only product code that starts a process (test
code and the benchmark's `footprint` and `ps` reads are listed by name).

What the engine does not guarantee: Git still reads the files a config names (included config
files, `core.attributesFile`, `core.excludesFile`, `info/attributes`) and objects through
alternates; reading is not running. The `core.worktree` residual case above stands. The config race
above stands. Before Git 2.45, `GIT_NO_LAZY_FETCH` is not honoured: in a partial clone, a read that
needs a missing object starts a `git fetch` child process, which `GIT_ALLOW_PROTOCOL=none` and
`protocol.allow=never` stop before it reaches a transport (that refusal was tested on Git 2.54
only). `Git::at(program)` runs the program the user names: that is the user's own setting, not the
repository's.

**Known gap.** In a reftable repository (Git 2.45 and newer), `CHERRY_PICK_HEAD` and
`REVERT_HEAD` are not files. A single-commit cherry-pick or revert that stops then shows no notice;
one of several commits is still found through `sequencer/todo`.

## Decisions of 2026-12-08 (iteration 3)

Answered by the maintainer in an interview after packages 8, 10b, 10c and 15. These are decisions,
except where an item says it stays a proposal (the threat model, item 31).
Items marked "fixes package" are new packages inside iteration 3, before its
close-out. The maintainer gave the go for them on 2026-12-08 and they are built; the
[roadmap](../roadmap.md) says which package built which item.

**Memory**

1. The one-time memory step after the first refresh that reads history (about 2 to 4.5 MB, kept by
   the allocator): look for the cause in the loader and reduce it if possible; in any case give the
   loader its own memory zone.
2. Memory kept after closing a large diff (about 40 MB, partly returned after 20 s): one
   investigation covers the loader and the diff path together. Find where the pages are kept,
   measure what a separate zone for each returns to the system, and build it where it measurably
   works. If a zone cannot capture a dependency's allocations, the measured options go back to the
   maintainer.

**Refresh behaviour**

3. A minimised window never refreshes; a manual Refresh runs even when the window is hidden.
   Accepted.
4. Visible rows freeze during a rebuild until the anchor row arrives again. Accepted.
5. A rebuild that fails part way keeps the partial rows and shows "Refresh failed. What is shown
   may be out of date."; it cannot keep the old view. Kept as it is.
6. A repository that cannot be watched: no catch-up refresh on window return when a refresh ran in
   the last 1.5 minutes. The period is a parameter in code (90 s for now). It applies only to
   unwatched repositories; a watched repository keeps its cheap catch-up on every return. (Fixes
   package.)
7. A labels-only change waits for the full comparison (about 0.6 s on 100,000 commits). The faster
   path (labels at once, verify afterwards) goes to a later optimisation round.
8. Ahead/behind counts started by an automatic refresh run with the Refresh origin (they stop by
   themselves after 45 s with a note); at first open and on a manual Refresh they stay the user's.
   (Fixes package.)
9. Signal-to-view times (edit about 350 ms, new branch about 960 ms, commit about 935 ms, manual
   refresh about 605 ms): left as they are. An optimisation round is to be considered in the
   roadmap for milestone 2 or 3. (Data set not confirmed; package 14b measures a small and a large
   repository.)

**Stashes**

10. The 250 ms stash wait and its behaviour when exceeded (stashes drawn as ordinary commits for
    that load, history compared again until resolved). Accepted.
11. Repositories in the reftable format show no stashes: accepted for now; fixes package.
12. A branch or tag pointing at a stash's own commit draws that stash as an ordinary commit with
    its helper commits visible. Known issue. (Research found no source for how GitKraken or other
    clients draw this case.)
13. An unusual stash record (a link, a FIFO, oversize, malformed) shows no stash rows. Known
    issue; to consider in a fixes package.
14. A hand-edited or crafted stash record line can show a commit no branch reaches. It shows more,
    never hides, and Git's own stash list would list it. Accepted and documented (threat model
    residual).
15. Stash details are capped at 1,000 files. Accepted.

**Watcher**

16. Ignored folders: the list is connected through a small watcher change: a separate class for
    changes to ignore-rule files: any `.gitignore` in the work tree, `.git/info/exclude` and
    `.git/info/sparse-checkout`. The global ignore file outside the repository is not watched; the
    window-return catch-up and a manual Refresh cover it. The folder read runs after open, on
    INDEX, on that class, on RESCAN, on the window-return
    catch-up and on a manual refresh; an ordinary file edit costs one status read. (Fixes
    package.)

    Built in the fix round after iteration 3, for item 5 of the answers of 2026-12-09 (package
    `it3f/ignored-gaps`). The watcher hears only the path of a folder that is made, renamed or
    moved, never what moved with it. So when that path is a listed folder, or a folder that holds
    one, the watcher now adds the ignore-rules class to the work files, and the refresh reads the
    list again. What raises it: on Windows a record that says the path was added or renamed
    (old or new name); on macOS an event flagged created or renamed. The cost: one folder read
    (usually two `git` processes; one when the case guard fires, three for a rare
    `core.ignoreCase` form) on top of the status read, one more status read when the new list
    lost a folder, and at most one folder read per signal however many such events it groups.
    Gap 1 (a renamed folder that held a `.gitignore` and a listed folder below it) and gap 2 (a
    listed folder made again, renamed, or replaced by a file) are closed, and with gap 2 the
    Windows gap: a file that replaced a listed folder leaves the new list, so its edits are heard
    again. Still without a folder read: any change inside a listed folder, a change of a listed
    folder's metadata, and on Windows a record that only says such a folder was modified. Gap 3
    stays a known limit: an excludes file (`core.excludesFile`) inside the work tree is an
    ordinary work file to the watcher, so editing it does not read the list again; the
    window-return catch-up and a manual Refresh do.

    Two choices of the package's author, confirmed by the maintainer on 2026-12-10 in the question
    dialog with the answer "Both stand (Recommended)":

    - (a) A deletion alone, of a listed folder or of a folder that holds one, does not read the
      list again, although the package brief listed "deleted" among the changes that should.
      Nothing is left at that path to change, and whatever is made there later does read the
      list again. Reading it on the deletion would drop `target` from the list right after
      `cargo clean` (or `node_modules` after removing it), so the rebuild that follows would
      cost a status read for each signal until the next read of the list. The cost of the
      choice: the list keeps an entry for a path that is gone, which drops nothing. On macOS a
      folder deleted a few seconds after it was made may still cost one folder read, because
      FSEvents repeats the creation flag (measured: made 5 s before the deletion, reported made
      and removed; made 20 s before, removed only).
    - (b) A folder moved to a new place that Git ignores as a whole is not added to the list
      until the next read of the list. This costs extra status reads for changes inside it,
      never a hidden change. It happens when the place it left held no listed folder (a folder
      renamed to a name a rule ignores), and on Windows also when a listed folder, or a folder
      that holds one, is moved into another folder inside the work tree (`target` to
      `old/target`): `ReadDirectoryChangesW` is expected to report such a move as removed and
      added, not as a rename, so neither record raises the class. That Windows behaviour is
      expected from the documented records, not verified on a Windows machine. macOS reports
      both paths of the move as renamed, which raises the class.
17. A deleted ignored folder replaced by a file of the same name is missed until the next change
    (`IgnoredDirs::covers` matches the folder's own path). Known issue; fixed in the same watcher
    change as item 16.
18. Windows: a renamed or moved repository folder is detected by checking `still_valid()` on window
    return and on each refresh, then showing "This repository is no longer there."; the
    documentation is corrected. (Fixes package.)
19. Windows 8.3 short names of `.git` are misclassified as working files. Known limitation; nothing
    built.
20. A repository with `core.ignoreCase=false` on a case-insensitive volume: guard (report no
    ignored folders). (Fixes package.)
21. Network volumes are refused by the watcher. Accepted; goes into the documentation of
    limitations.
22. A change to `config` causes a full rescan. Accepted.
23. A needless rescan when the repository was written about 100 ms before opening. Documented as a
    known behaviour; nothing built.
24. On Windows a repository folder cannot be deleted while gitMedussa has it open. Accepted.

**Git time-out**

25. Texts accepted as written: "Git is not answering. Keep waiting or stop?" with "Keep waiting"
    and "Stop"; "Git did not answer. Refresh stopped."; "Git did not answer, so the changed files
    were not read. Select the commit again to try once more."; "Git did not answer, so these
    changes may be out of date. They show as they were."
26. A stopped or failed history load keeps the full error page. The page gains a second button
    next to "Retry", "Show the rows loaded" (working label), which switches to the partial graph;
    the partial graph carries a small "incomplete" note. (Chosen over an error bar above the
    rows.) Still a fixes package of iteration 3.
27. A Git process that cannot be killed is given up after 30 s and stays a zombie until exit on
    macOS. Accepted; documented.
28. Only a real Windows machine can show that Stop kills the real `git.exe`. Accepted.

**Earlier packages**

29. Ahead/behind default is Auto: count for all branches; past 500 ms, show counts only for the
    checked-out branch for the rest of the session. Replaced on 2026-12-10: the count runs in
    batches with a 3 s safety net, and a fallback is tried again on the next refresh (see
    "Decisions of 2026-12-10 (fix round after iteration 3, ahead and behind)").
30. Filtered (Git LFS) files: a same-size change cannot be judged; it is counted and the count is
    shown. Accepted.
31. The Git engine's environment rule is decided: Git inherits the environment except every
    `GIT_*` variable and the pager and editor variables, which are removed; gitMedussa then sets
    its own fixed ones. The threat model for reading a repository stays a proposal until the
    security pass at the end of milestone 1 (see "PROPOSAL, for the maintainer: threat model for
    reading a repository").
32. Minimum Git stays 2.31.0, confirmed by the maintainer (no change was proposed; the engine's use
    of `GIT_CONFIG_COUNT` means it cannot go lower).
33. Uncommitted row: its own free column, a solid ring, the four "not available" texts. Accepted.
34. Left panel deviations from the mockup (uniform 28 px rows, chevrons, "gone" text, Escape in two
    steps). Accepted for now.
35. One-column graph: the diff follows the selection; a renamed file is not followed. Accepted.

## Decision of 2026-12-09 (iteration 3): memory kept by a refresh

Answered by the maintainer in the question dialog. It replaces the zone part of item 1 of the
decisions of 2026-12-08 ("give the loader its own memory zone"): the investigation measured that a
separate zone returned nothing.

1. Reduce at the source, no zone: smaller or reused buffers for the history load that a refresh
   compares with the rows shown, with a speed check so a refresh does not get slower.

How package H built it (a working choice, not part of the decision):

- No arena, mmap or other allocator was built.
- A comparison load reads the whole history and keeps none of it, so its batches after the first
  are cut to 512 commits instead of 4,096 (`COMPARE_BATCH`). Rows and result are the same. The
  first load of a repository and a rebuild that fills the visible store keep the full size.
- The size is a field of the running load that its consumer can change
  (`LoadHandle::set_compare_batches`). A session sets it when it becomes a comparison and sets it
  back when the comparison turns into a rebuild; batches already started by then stay small.
- Measured on the 100,000-commit synthetic repository, Apple M1 Pro, footprint above the first
  load at rest (4 runs of 30 refreshes, 1 s rest after each step): after the first comparison
  refresh +0.46 to +0.53 MB instead of +1.57 to +1.66 MB; after 10 refreshes +0.77 to +0.85 MB
  instead of +1.97 to +4.68 MB; after 30 refreshes +0.39 to +0.51 MB instead of +0.62 to
  +5.00 MB. Time of a comparison load, 36 runs alternating old and new on a quiet machine: median
  596.5 ms against 599.5 ms (quartiles 590.5 to 603.4 ms against 590.7 to 605.3 ms): no slower.

## Decisions of 2026-12-09 (iteration 3, stash gaps)

Answered by the maintainer on the design of the fixes package for items 11 and 13 above.

1. Repositories in the reftable format: the history run starts first; one listing run (`git log
   -g refs/stash`) starts right after it, only in reftable repositories; the ids go to the
   history's stdin when the listing ends. The rule for Git runs for the stashes becomes "none in
   an ordinary repository; in a reftable repository the format check and one listing, after the
   history has started".
2. The gate is a separate new typed run, `rev-parse --show-ref-format`, started only when an entry
   named `reftable` exists in the common dir. The open run of ordinary repositories stays exactly
   as pinned.
3. A late listing: the history rows wait for the listing, also past 250 ms, so stashes are right
   on first show.
4. An unusual stash record line: Git's own line rule is followed exactly (a port of
   `show_one_reflog_ent`): what Git skips is skipped and the rest kept, so the list and the
   `stash@{n}` numbers match `git stash list`.

How the fixes package built it (a working choice, not part of the decision):

- **Files format.** No Git run for the stashes, before the history or beside it. The ids, numbers
  and messages come from the reflog file `logs/refs/stash`, read only as a plain file in plain
  folders (a link, a pipe, a folder or a file over 16 MiB means no stashes, and none of them is
  handed to Git). A line is read as Git's files backend reads it (`show_one_reflog_ent` in
  `refs/files-backend.c`, the same in 2.31.0 and 2.56.1); a CR at the end of a message is
  dropped.
- **The gate.** Any answer of the format run other than `reftable` (the option printed back by a
  Git before 2.45, or a failure) is read as the files format, handled as before. A files
  repository with a planted `reftable` entry therefore costs one format run, and its reflog file
  is never handed to Git.
- **The listing.** Read with a 16 MiB cap; every entry is kept whatever its parents; the number
  comes from `%gd`, the message from `%gs`. The history waits for it as long as it takes; the
  bound is the silence watchdog of the load's origin and the stopping of the load. A listing that
  fails, is stopped, is over the cap or has another shape: the history's stdin is closed, the load
  goes on with no stash rows, and it is not marked unresolved.
- **The refs wait.** In a reftable repository the 250 ms wait for the refs counts from the end of
  the listing, since no row is read before; in the files format it counts from the start of the
  load, as before.
- **The refresh's stash record** is read the same way: the format run and the listing, in the
  refresh's origin (the record at rest, read after a load by nobody's request, as a refresh's). A
  listing that fails is no stashes, as in the load, so a failure that repeats does not make every
  refresh compare the history again. A format run or listing that the silence watchdog stopped is
  the record's error, so the refresh ends as stopped and reads nothing more until the next change
  or a manual Refresh.
- In both formats the list only names extra starts of the walk: what is hidden is decided by the
  log's own records and the refs, never by the list (see the invariant in `load/stashes.rs`).
- **Known difference from Git.** When no line of `logs/refs/stash` can be read, Git falls back to
  `logs/refs/refs/stash`; gitMedussa does not, and shows no stashes there.

## Decisions of 2026-12-09 (iteration 3, close-out)

Answered by the maintainer in the question dialog, after the fixes packages and the memory
investigation. What stands under "decided" is the maintainer's answer. Anything else is labelled.

**Memory kept after a large diff is closed.** The maintainer's answer, verbatim: "2 and document
that behavior in windows is unknown but maybe try to make an educated guess and document the
assumed behavior." Option 2 was: leave it as a known issue (no arena, no mmap). Decided:

- Known issue on macOS, nothing built. The allocator keeps about 48 MB after a diff of 200,000
  lines is closed (measured by the memory investigation). Only an arena, or mapping buffers of
  64 KiB and more, would return it at once. Neither is built.
- Windows: not measured.

Working choice, not part of the decision: the assumed behaviour on Windows, written as the
maintainer asked. It is an assumption. The Windows heap is expected to return blocks above roughly
0.5 to 1 MB to the system when they are freed, so the large buffers of a big diff should be
returned and the effect should be smaller than on macOS. To verify on a real Windows machine.

**Other answers of the same day.**

- Memory of the history load that a refresh compares: "Reduce at source, no zone". This is the
  decision already recorded above, and package H built it.
- The third drawing buffer (a third window drawing buffer of about 16 MB was seen in the memory
  investigation; what triggers it is not established): first "Investigate now" (package I), then,
  because the investigation could not finish, "Move it out of iteration 3". Package I is owed;
  it was later given to iteration 4 (see below). Update 2026-12-10: moved to iteration 5.
- The Retry button on the error page: "Keep Retry".
- The close-out: "Prepare now, bench later". The recorded measurements of package 14b: "Later
  today, with the benchmark".

**Answers of the same day, after the close-out (benchmark and follow-ups).** Each is the
maintainer's answer in the question dialog, in the words given:

- Timing of the benchmark and of 14b: "We do this later tonight", then "go, run the benchmarks
  now".
- The idle memory gate risk (98.3 to 102.9 MB after refreshes in the memory investigation, against
  the 100 MB gate; the official run read 79.8 to 80.5 MB): "I am currently ok with this, let's see
  if this becomes a problem later."
- Package I, the investigation of the third window drawing buffer: "Iteration 4." It needs its own
  explanation and go there. This replaces "no new home assigned". Update 2026-12-10: moved to
  iteration 5 ("Postpone it to iteration 5", see the decisions of iteration 4 below).
- The four commits of package C's branch that hold a stray file Windows cannot check out: "Merge as
  usual". A known oddity of the history, nothing rewritten.
- Follow-ups from the open questions: "A fix round after iteration 3". It needs its own
  explanation and go, together with the findings from trying the product by hand on Windows.
- Question rounds on the open questions: "After the benchmark tonight".
- Trying the product on a real Windows machine: "will try after we merge iteration 3, we may add a
  bug fixing round before iteration 4."
- Exit code 12 of the benchmark script (its personal-data check matched the machine's short host
  name inside the recorded hardware model identifier; no personal data was in the files): "Keep
  run, fix check after". The check was then fixed (working record, see the roadmap outcome).

**A local macOS CI (2026-12-09).** From about 15:10 UTC GitHub gave the macOS arm64 jobs no runner;
each was cancelled after 15 minutes in the queue with no step run. Windows x64 and Windows ARM64
were green. The maintainer's words: "could we setup a local ci to run the mac CI? if so we can put
it in the code, build it and test it for iteration 4, so we only rely on github for windows, and
then for now we assume mac ci working since windows does work. my assumption is that mac resources
are expensive and in high demand hence github  rations their availability". Decided: a local macOS
CI is owed to iteration 4 and needs that iteration's explanation and go; whether it is a script in
the repository or a self-hosted runner is not decided. Update 2026-12-10: a script in the
repository, to be built in iteration 4 (package 2), not a self-hosted runner. Working choice of
the main agent, not part of the decision: for now, the merge of 14b (`8a24442`) and of the document update went in on green
Windows CI plus the full local checks on macOS on the merge result (fmt, clippy, 2,538 Rust tests
passed with 17 ignored, 259 Python tests, the orphans check). The rule "CI green on three platforms
before a merge" was not met for macOS for these two merges.

**The question rounds of the night of 2026-12-09.** The old list of open questions of the iteration
3 outcome held 20 entries (19 bullets and the stray-file history). Of these, 17 became 18 of the
rows below (some bundled bullets split in two, three stash bullets share item 17), one was not asked
(see below), and two stayed open. Items 13 and 16 are new. That is 20 items: 18 from the old list
and 2 new, put to the maintainer in the question dialog. The answers are quoted. The meaning after
each answer is the main agent's reading. Items for the fix round after iteration 3 are candidates,
not planned work: the round needs its own explanation and go.

1. The watcher pick rule ("lower idle memory wins; within 1 MB, fewer dependencies") and the native
   watcher: "Rule and pick stand". The rule is no longer a PROPOSAL. Windows stays unmeasured.
2. Move the GPUI pin past the upstream display-sleep fix: Asked "In the fix round" with a benchmark
   before and after; answer: "1, but we dont need to rerun the benchmarks". In the fix round, with
   the full tests (the option's text said "with the full tests and a benchmark run before and
   after"), without an extra benchmark run. (Note: superseded on 2026-12-10: the pin move is now a
   larger package with a benchmark before and after; see the GPUI pin decision of 2026-12-10
   below.)
3. The extra `git config` run for `ignoreCase`: "Fold into existing run". The value is read in the
   run that already reads the conversion settings, in the fix round. The `ignoreCase` cache was not
   built, because it cannot be exact.
4. An index change costs 5 Git processes instead of 2: "Accept, look at 14b figures". Accepted. The
   option's text said: "Accept it for now. The new change-to-view and idle processor measurements
   will show whether it matters; reduce it only if they do." The 14b change-to-view runs create a
   new untracked file, so they do not exercise an index change; the 5-process cost itself is not
   measured by them.
5. Ignored-folder gaps: "Fix 1 and 2 in the fix round". In the fix round: a rename of a folder that
   holds a `.gitignore`, and a change on a listed folder's own path (which closes the Windows gap).
   An excludes file inside the work tree stays a known limit.
6. A stopped or failed read of the ignored folders in an automatic refresh (one retry after 3
   minutes, then wait; a failed read empties the list; after a refresh that Git stopped, a manual
   one or the retry itself, a stale folder list reads nothing until a change on disk, a lost watch
   or a manual Refresh): "It stands". No change.
7. "The repository is gone" needs both an invalid watcher and a missing path (on Windows x64 a
   repository folder cannot be renamed while a Git child holds it): "It stands". No change.
8. Manual Refresh: button placement (the toolbar button has no place in the mockup), Cmd+R and F5 in
   the filter box, the glyph: "Accept, check glyph on Windows". Accepted. The chosen option's text
   said: "if it renders badly, the fix round replaces it with a drawn icon".
9. The error page disappears when a background refresh succeeds: "Yes, it vanishes". No change.
10. The labels "Show the rows loaded" and "History is incomplete.", and two notes at once: "Keep
   labels, one note at a time". In the fix round the status bar shows only the more important note,
   incomplete history first.
11. Smaller batches for the first load and a rebuild: "Measure first, in the fix round". A
   measurement first, in the fix round.
12. Git's fallback file for an unreadable stash log: "No, keep as it is". A known, rare difference
   from `git stash list`.
13. Ahead and behind falling back at 400 tracking branches (new, from the refs run): "Look at it in
   the fix round". In the fix round. A note: the question as put to the maintainer said "the full
   count took about 540 ms", which was imprecise. The 539.7 ms is the step's own time in
   checked-out-only mode: the 500 ms budget was reached, the full count was cut, and the product
   fell back to the checked-out branch. The full count's own time was not measured.
14. Two silence questions in a row in a hanging reftable repository: "Accept it". No change.
15. A stash whose place in the graph is not known: "A note in the status bar". In the fix round.
16. The snake-head idea (new): "Iteration 4". Owed to iteration 4, which still needs its own
   explanation and go (see below). It was built in the fix round after iteration 3 instead.
17. Five stash reading details: a stopped stash read shows the refresh as stopped; a failed read
   shows no stashes; an unknown storage format means the files format; in a reftable repository the
   250 ms wait starts after the listing ends; a Git too old for a reftable repository shows Git's
   own text: "All five stand". No change.
18. A catch-up always re-reads the status, and the folder list is handed to the watcher only when it
   changed: "Both stand". No change.
19. The "automatic refresh is off" note during the catch-up after a lost watch: `3, "Refreshing" or
   something like that and refresh is off until the watch is back`. The wording changes in the fix
   round (something like "Refreshing" while the catch-up runs). Automatic refresh stays off, and the
   off note shows, until the watch is back. The exact wording and behaviour are confirmed when the
   fix round is explained; no final wording is set.
20. The stray-file history: "Merge as usual" (answered earlier, see above). A known oddity of the
   history, nothing rewritten.

Not asked, and so working choices of the authors and not decisions: the stash record at rest uses
the Refresh origin; stash entries are kept whatever their parents; a CR at the end of a stash
message is stripped; the tests hard-fail without reftable support unless
`GITMEDUSSA_TEST_NO_REFTABLE=1`; oversize, links and FIFO handling are unchanged; a subtree rescan
on a listed folder costs a status read. The full list is in the roadmap outcome.

Still open and not asked: the threat model section stays a PROPOSAL until the end-of-milestone
security pass; only a hand test on a real Windows machine shows that Stop kills the real `git.exe`.

The snake-head idea (item 16) is a design idea, first owed to iteration 4 and built in the fix
round after iteration 3: snake heads with the tongue
out, from the logo, in place of the dotted hollow circle of the work-in-progress row. Its questions
(placement, size at row height, the one-column graph, stash rows, both platforms by eye) are in the
roadmap outcome.

**Leftover test processes.** The maintainer approved stopping three test processes left over
from 2026-12-07 (stash listing runs blocked on a pipe, from an early version of a test). They were
stopped. The test now cleans up after itself (package F's `Unblock` guard).

## Decisions of 2026-12-10 (fix round after iteration 3, ahead and behind)

Answered by the maintainer in the question dialog, after item 13 of 2026-12-09 ("Ahead and behind
falling back at 400 tracking branches"). Each is recorded with the chosen option, verbatim. They
replace item 29 of the earlier packages, which stays above as it was.

1. How to count: "Batches, parallel, cache". The counts are made in batches: the checked-out
   branch first, then the rows in view, then the rest. Up to four Git processes run at once. The
   counts are cached by the two commit ids (the branch tip and the upstream tip), so a refresh
   counts again only what moved.
2. Count limit: "3 second safety net (Recommended)". The 500 ms rule is replaced. A budget of 3 s
   covers the whole batched count: past it, the running batches are stopped, nothing more
   starts, the counts already in stay, and the checked-out branch is counted alone.
3. Fallback: "Retry on the next refresh (Recommended)". A repository whose count fell back is not
   kept on the checked-out branch for the session: each later refresh tries the batched count
   again, and the counts already cached are kept, so repeated attempts go further.

Not asked, and so working choices of the build (package 6b of the fix round), not decisions:

- 25 branches per batch, from measurements on the 100,000-commit data set with 400 tracking
  branches: smaller batches pay process start-up, larger ones delay the first counts.
- The engine's bounds for one batch run: at most 64 ref names and 8 KiB of names.
- The cache: at most 4096 pairs (about 230 KB); after each listing it keeps only that listing's
  pairs, and past the bound new pairs are not stored. It is kept in memory per open repository
  and dropped on close. Counts are stored only when the batch run itself showed both tips as the
  listing did.
- Before the list has been laid out, its first 40 rows count as the rows in view.
- A branch whose name is not UTF-8, is not a valid ref name, or does not fit in one run is shown
  without counts and never goes to Git.

Known limits of the build, not decisions: a branch whose upstream lies outside `refs/heads` and
`refs/remotes` (a fetch refspec that maps elsewhere) is never cached, because the listing does not
give that tip and neither the listing nor the batch run is widened for it; and past 4,096 pairs
(more than about 4,000 branches tracking a remote branch) new pairs are not cached. In both cases
an unmoved branch shows no counts on a refresh until its batch is in again. Git reads each name of
a batch run, and the one name of the single-branch count, as a pattern that also matches the refs
below it, so a repository with many refs below a branch name makes one run list and count each of
them, and none of those lines is kept. The 3 s safety net bounds that work for the batch runs.
The count of the checked-out branch alone (`Run::TrackingOf`), which also runs after the net has
run out, has no budget: the end of the budget does not stop it (`run` in
`crates/gitmedussa-core/src/panel/tracking.rs`). Only the number of refs below that one branch
name bounds it. Corrected on 2026-12-10: the sentence before said that only the net bounds that
work.

## Decision of 2026-12-10 (fix round after iteration 3): the GPUI pin

On 2026-12-10 the maintainer chose the option "Do it now, larger package". That option was put to
him as including a benchmark run before and after, by the main agent. The pin moves past the
upstream fix for a macOS window that stops drawing after an external display sleeps and wakes, in
the fix round, with what that forces: the product opens its window asynchronously and the test
helpers are reworked.

- The pin is Zed commit `0b8d056a5f11bb26f25ab3370523102612b20d84` (2026-12-05), "gpui_macos:
  Rebuild the view's display link when a window becomes visible (#67878)": the smallest commit that
  contains the fix. `spikes/` keeps the old pin.
- Every commit with the fix also contains #66285: `App::open_window` returns a `Task` and opens the
  window when that task runs. The product's `open_main_window*` return that task.
- Working choice of the package's author, not a decision of the maintainer: what the application
  wires to the window handle (the first-frame line, the Git silence watch, the bench, the diff
  demo, activation) runs in a defer registered by the open's build closure, in the open's own
  update, after its first draw, in the same turn of the main queue. Awaiting the task, as Zed's own
  call sites do, would add one more turn.
- Dependencies, all through GPUI: `chrono`, `iana-time-zone` and `iana-time-zone-haiku` are gone;
  `jiff`, `jiff-core`, `jiff-static`, `jiff-tzdb` and `jiff-tzdb-platform` are new; `taffy` moves
  from 0.15.0 to 0.16.1. No direct dependency changes.

## Decisions of 2026-12-10 (fix round after iteration 3): the third window drawable

The two idle memory levels of a macOS window (about 78 and about 95 MB) differ by one window
drawable of 16,646,144 bytes; the evidence is in
[the research note](../research/gpui-third-drawable.md). The maintainer decided, in the question
dialog:

1. The buffers: "1 and 4, in the sense that we go with 1 but we also report to upstream and see if
   we get an answer before iteration 4 tackles this." Iteration 4 measures two drawing buffers
   properly; the evidence is prepared so that the maintainer can raise it with the GPUI project.
2. The idle memory gate: "Decide with the buffer question in iteration 4".

Nothing is built for either. Both were owed to iteration 4; on 2026-12-10 the maintainer moved the
buffer question to iteration 5 and lifted the gate (see the decisions of iteration 4 below).

## Decisions of 2026-12-10 (interview for iteration 4): gates, tabs, saving, matcher

Answered by the maintainer in the question dialog. Text in quotes is the maintainer's own wording.
The maintainer gave the go for the iteration as explained ("ok, undertood. Go.").

**Gates.**

- Idle memory: lifted from 100 MB to 120 MB, from iteration 4 on ("Lift to 120 MB now"). The
  maintainer: "Probably for 100k repo, we should lift a bit the gates, I am quite happy with the
  speed and memory footprint of the app so far." 1 MB stays 1,000,000 bytes.
- First rows: lifted from 300 ms to 350 ms ("Lift to 350 ms"). The analyser's rule on which figure
  is compared is unchanged; only the limit moves.
- Memory growth: unchanged, under 10%.
- The first-rows cost of the collapsed start (about 16 ms at the median) is accepted and not
  investigated: "Frankly 16ms are not something a human notices, not worth bothering".
- No measurement step before the work. The end-of-iteration benchmark gates on 350 ms and 120 MB
  and records, without gating: search time on 100,000 commits, memory with three tabs open, and
  first rows with restored tabs.
- Package I, the third window drawing buffer, moves from iteration 4 to iteration 5: "Postpone it
  to iteration 5, hopefully by then there's something in the discussion, otherwise we reconsider
  between options 1, 2 and 3, or others" (1: measure only; 2: measure, then patch our GPUI pin if
  clean; 3: drop it). The upstream discussion (zed-industries/zed discussion 68093) had no reply on
  2026-12-10. The idle gate no longer waits for it.
- At most two builds or test runs at once stays the rule (measured in iteration 0).

**Tabs.**

- A background tab stays loaded, so switching is instant. File watching goes on, but the refresh
  runs only when the tab is selected again. The idle gate stays measured with one repository.
- Opening a folder that is already open in a tab switches to that tab: no second tab, no reload.
  A subfolder of an open repository counts as the same repository.

**Saving between launches.**

- Saved: the open tabs, the active tab, 10 recent repositories, and the view choices (diff mode,
  word diff, ignore whitespace, Path/Tree, column widths, panel folding).
- Where: one small file in the per-user application folder (macOS:
  `~/Library/Application Support/gitMedussa`; Windows: `%APPDATA%\gitMedussa`), in our own simple
  line-based text format, written and parsed by us. No new dependency. Never inside a repository.
- At launch only the tab that was active loads. Each other tab shows its name and loads its history
  the first time it is selected.
- A saved tab whose folder is gone, or is no longer a Git repository, keeps its tab and shows the
  existing message page when selected, with Close and Choose folder.
- Working choice (not asked, not a decision): view choices and column widths are saved once for the
  app, not per repository.
- A settings file that cannot be read at start is kept, not replaced (decision of the maintainer,
  2026-12-11, iteration 5: "keep the unreadable file aside as a backup and show a notice"). It
  closes the open point of iteration 4. A file that was read but is not ours is moved aside inside
  the settings folder and a notice names the backup; a file that could not even be opened is left
  where it is and nothing is saved in that run. The backup name, the cap of five and the text of
  the notice are working choices of the package; see
  [the settings file](../development/settings-file.md).

**Matcher.** The `nucleo-matcher` crate alone, without `nucleo` and without rayon. The package
measures the binary size before and after; more than 300 KB added comes back to the maintainer.
No rayon thread pool in the product.

**Search.** In the first message line, the author and the hash; not the message body. Working
choices (main agent's, not asked): substring match, case-insensitive; the hash matches by prefix;
results grow while the history loads.

**Also in iteration 4.** A local macOS CI as a script in the repository (not a self-hosted
runner): the same steps as CI (format check, clippy, tests, smoke test), run by subagents before a
merge. The flaky tests are investigated and fixed.

**Windows, tried by the maintainer on 2026-12-10.** gitMedussa's own repository (1,334 commits)
opened on Windows: the first recorded run of a real repository there. Task Manager showed 34.7 MB
(its default column, the private working set, which is not the same measure as the macOS
footprint). The general view and the "Show details" tooltip looked right: "I have not found
anything, this screenshot shows the tooltip and the general view, it looks good to me". On the Mac
with the same repository Activity Monitor showed 84.7 MB at first and 51.1 MB after a while; not
investigated. Still untried: close and quit, glyph edges at scaling, right-to-left text, emoji,
display sleep and wake, and that Stop kills the real `git.exe`.

## Decision of 2026-12-10 (iteration 4, package 8): the finder's matcher

The decision (maintainer, 2026-12-10): "nucleo-matcher, no rayon": the `nucleo-matcher` crate
alone, not the high-level `nucleo` crate, and no rayon thread pool in the product. Condition: if
the dependency adds more than 300 KB to the stripped release binary, that comes back to the
maintainer. The rest of this section is the package author's finding, not a decision.

| Topic | Finding |
|---|---|
| Crate | `nucleo-matcher` 0.3.1 (latest on crates.io; published 2024-02-20), licence MPL-2.0, which is compatible with GPL-3.0 (its section 3.3 allows a combination under the GPL). It declares no minimum Rust version; it builds with the pinned 1.100.1. |
| Dependencies | Only `memchr` (already in the lock file at 2.8.3, so the versions unify) and, optionally, `unicode-segmentation`. The lock file gains one package: `nucleo-matcher`. No `nucleo`, no rayon. |
| Features | Default features off; `unicode-casefold` (smart case) and `unicode-normalization` (`e` finds `é`) on. `unicode-segmentation` is off on purpose: with it the matcher counts graphemes, so match positions would not be character indices. |
| Stripped release binary | Before: 7,421,584 bytes. After, with nothing calling the module: 7,421,584 bytes (+0; the linker drops the unused code). After, with a throwaway call that keeps the matcher and the ranking linked in: 7,570,336 bytes, +148,752 bytes (about 145 KB), under the 300 KB limit. The probe was not committed. |
| rayon | In the lock file and in `cargo tree` through GPUI's `image` crate; no occurrence of the word `rayon` in the stripped binary strings, before or after. |
| Matching time (macOS, release, 5,000 candidates: 500 names, 4,500 paths) | Score all, best of 30: query `d` 157 us, `mw` 175 us, `diff` 346 us, `sync vi` 197 us, `src gra` 591 us, no match 65 us. `top 50` adds 2 to 28 us (the most for an empty query, which has nothing to select); by group the same within 5 us. Well under a millisecond: no slicing is needed on the main thread. Not measured on Windows. |
| Case and accents | Smart case, per query word; normalisation on (one way). |
| Order | `tier`, score, caller's order, shorter text, list position. |

## Decisions of 2026-12-11 (fix round after iteration 4): versions, tags and releases

Decided by the maintainer on 2026-12-11. The round is version 0.4.1.

**Versions.**

- The product carries versions from now on. Iteration 4 is version 0.4.0 and its fix round is
  0.4.1. Milestone 1 will be version 1.0.0. Looking back, iteration 3 was 0.3.0 and its fix round
  0.3.1; nothing in the past is changed or re-tagged for them.
- The examples give a pattern, `0.<iteration>.0` for an iteration and `0.<iteration>.<n>` for its
  fix rounds, and `1.0.0` at milestone 1; the pattern is a reading of them, not a separate
  decision. Versions after 1.0.0 are not decided.
- The version lives in one place, the workspace version in `Cargo.toml`. The installers' file names
  follow it. The application shows it as "Version 0.4.1 (e7dfba7)": the version and the short
  commit of the build. Where the application shows it is in the
  [design decisions](../design/decisions.md).

**Tags and releases.**

- Each version from 0.4.1 on gets a git tag `v<version>` on main and a GitHub release with the
  three installers (the `.dmg`, and the Windows installers for x64 and ARM64).
- The tag `v0.4.0` marks the main of 2026-12-11 (commit `e7dfba7`, the merge of pull request #25).
  It has no release. The first public release is 0.4.1.
- A release is made by a CI workflow that runs when the tag is pushed. It checks that the tag
  equals the version in `Cargo.toml` and that the commit is on main, builds the three installers
  from that commit and publishes the release. The workflow is described in
  [packaging and installers](../development/packaging.md).
- Every release below 1.0.0 is marked as a pre-release, with a note that the installers are
  unsigned and how to open them on macOS and Windows.
- Claude (a subagent) pushes the tag, but only on the maintainer's explicit word each time, after
  the maintainer has merged the pull request (for example when the maintainer says to release
  0.4.1). Never without that instruction.

## Decisions of 2026-12-11 (interview for iteration 5): file history and blame

Answered by the maintainer in the question dialog on 2026-12-11. The user-facing decisions are in
the [design decisions](../design/decisions.md). The runs in the core and the history screen are
built (the sections at the end of this file); the other parts of the iteration are described when
they are built.

**Reading the history of a file.**

- The history of one path is a streamed `git log --follow`, which works for a single path only.
  A second run, in the background, looks for later commits of the file between the commit the user
  came from and the checked-out commit (HEAD); the screen offers them as "Show N later commits".
- Measured on the maintainer's Mac (M1 Pro) with git 2.54, on Zed's repository (41,203 commits, no
  commit-graph file): the log of one file with `--follow` gives its first byte after about 20 ms
  and ends after about 0.8 s. It walks the whole history even for a file with one commit.

**Blame.**

- Blame is a streamed `git blame --incremental`. `--porcelain` prints nothing until it ends, so it
  cannot show partial results. `--incremental` reports lines out of order, newest commits first,
  and does not include the file's text; the text is read separately.
- Measured on the same machine and repository, for a 13,462-line file with 2,815 commits: the first
  bytes after about 25 ms and the end after 3.1 s; with the moved-lines switch (`-M`) 5.6 s; with
  the copied-lines switch (`-C`) 13.7 s and about 600 MB in the git process.
- The two switches are off at every start. Closing the screen or selecting another commit stops the
  git run.

**Settings file.** A settings file that cannot be read at start is kept aside as a backup and a
notice is shown. It is not silently replaced by defaults.

**Windows title bar.** The native bar is forced dark with a Windows call and its colour set to
match the app, not drawn by the application.

**Benchmark.** History and blame figures are recorded, not gated. The synthetic dataset gains one
long file with a long history and a rename. Recorded: the time to the first history entry, to the
full list, to the first blame result and to complete blame, and the idle memory with the history
screen open. The three existing gates stay the only gates.

**Third window buffer.** Postponed again; it is not in this iteration. The chosen option was
"Postpone again, not in iteration 5": leave it out and look at the discussion again when the review
iterations are planned (the clause is from the option's text). The benchmark reports the
window-buffer (IOSurface) memory beside the footprint. The upstream discussion
(zed-industries/zed, discussion 68093) had no reply on 2026-12-11; see the
[research note](../research/gpui-third-drawable.md).

**Version.** 0.5.0, in the workspace `Cargo.toml` only. It is released later, on the maintainer's
word; no subagent tags or releases anything in this iteration.

## Iteration 5: the native title bar on Windows

Decided by the maintainer on 2026-12-11 (decision 10 of the iteration 5 interview): force the
system's own title bar dark and colour it to match the application. It is not a self-drawn bar, and
the window keeps its native bar (`appears_transparent` stays false). Everything below that says
"working choice" is the author's, not the maintainer's.

- **Mechanism.** The code is `crates/gitmedussa/src/title_bar.rs`. On Windows it calls
  `DwmSetWindowAttribute` on the window's `HWND` (taken from GPUI's `Window` through
  `raw-window-handle`) with three attributes, in this order: `DWMWA_USE_IMMERSIVE_DARK_MODE` set
  to TRUE (dark bar and light buttons; Windows 10 from build 18985 and Windows 11),
  `DWMWA_CAPTION_COLOR` and `DWMWA_TEXT_COLOR` (Windows 11, build 22000 and later).
- **Why a call of our own.** GPUI at the pinned commit sets only the dark-mode switch, from the
  system's appearance, so a Windows in light mode gets a white bar above the dark interface. It
  never sets the two colours for the main window and has no way to force dark.
- **When it runs.** Once, as the first statement of the closure that builds the window's root view
  (`open_window` in `graph/wiring.rs`), and again from `observe_window_appearance`. GPUI shows the
  window before that closure runs, with its own switch set from the system's appearance, so on a
  Windows in light mode the bar can still be light for a moment: the call narrows that gap and
  cannot close it. A possible follow-up for the maintainer, if a flash is still seen: open the
  window with `show: false` and activate it after the call. It is not built. GPUI re-applies its
  own switch in the handler of the system's theme change (`ImmersiveColorSet`) and only spawns the
  task that tells the observers, so the observer runs after GPUI's call and the bar stays dark.
  GPUI also tells the observers once after the root view is built (`App::open_window_sync`). Test
  windows have no handle (`TestWindow::window_handle` gives `NotSupported`), so the call returns
  at once there. This order is read from the GPUI source, not seen on a Windows machine.
- **Colours (working choice).** The bar takes the colour of the tab strip right below it
  (`theme::background`, `#16181d`) and the title takes the primary text colour (`theme::text`).
  The window border (`DWMWA_BORDER_COLOR`) is left to the system: setting it would be one more
  thing to check on a machine we cannot see. My reading, not seen, is that the system's border
  follows dark mode.
- **Windows 10 (working choice).** The two colour calls fail with an error code and are ignored,
  one by one, without a notice and without a version check. The dark switch still works, so the bar
  is dark with the system's own dark colour. Before build 18985 the switch itself may fail and the
  bar stays light. Not seen on a Windows machine.
- **Crates.** `windows-sys` 0.61.2 (feature `Win32_Graphics_Dwm`) and `raw-window-handle` 0.6,
  both under `cfg(windows)`. Both were already in the lock file; no package is added. `windows-sys`
  rather than `windows`: a flat declaration of one function, no wrapper code, and the core already
  uses it for the file watcher.
- **Tests.** The colour conversion (`COLORREF`, `0x00BBGGRR`, alpha dropped) and the list of
  settings are pure and tested on every platform. A Windows-only test checks the attribute numbers
  against `windows-sys` and that a handle that is not a window gives an error, not a panic. The
  call on a real window is not tested.
- **Things to know on Windows 11 (not seen).** The caption and text colours replace the user's
  setting "Show accent colour on title bars", and may remove the visible difference between an
  active and an inactive window. The folder picker is the system's own dialog and follows the
  system theme, not the application's.

## Blame in the core (iteration 5, package 3)

What was built and which options the runs use. Choices marked "working choice" were made by the
package's subagent and are open to the maintainer's change. Nothing here is a decision of the
maintainer unless it says so.

**The runs.**

```text
git <global -c options> -c blame.showRoot=false blame --incremental --no-textconv \
    --diff-algorithm=myers --indent-heuristic --no-ignore-revs-file [-M] [-C] <commit> -- <path>
git <global -c options> --literal-pathspecs ... the same without <commit>   (the file on disk)
```

- The commit is a validated full object id (40 hex digits), so it cannot be read as an option,
  and the path comes after `--`. The path is bytes, never a lossy string, and must be one file
  name (not empty, no NUL, no empty, `.` or `..` part).
- `-M` and `-C` are two separate switches, both off by default. Git's `-C` includes `-M`, so the
  switches are not independent inside Git. `-M` needs a moved block of 20 or more alphanumeric
  characters, `-C` 40 or more, and the source file must be changed in the same commit.
- The file on disk is blamed as a change on top of `HEAD`. Lines changed on disk or staged are
  reported under the all-zero id, which the model keeps as "not committed yet", not as a commit.
  Git does read the index, to find the path and its mode, but blames the file on disk, so staged
  changes are not told apart from other uncommitted ones. The run is a work-tree run: it needs
  `work_tree()` and neutralises filter drivers.
- During a merge Git adds `MERGE_HEAD` as a parent of the file on disk: lines that came from the
  merged branch are blamed on their commits, and in a conflicted file both sides keep their
  commits and only the markers are not committed. This is Git's behaviour. It is not changed
  here, and a test pins it so the view's author knows. A file that is new on the merged branch
  is not in `HEAD`, so `blame_file_on_disk` says `NotInHead` for it although Git would blame
  it (working choice: the conservative answer).
- A work-tree run does not start for a path that the disk check refuses (not a file or a link
  inside the work tree, a link to another folder on the way, a clean or process filter, a
  `working-tree-encoding`). Without this check Git, given the path, reads through a link to a
  folder outside the work tree and blames that file (the lines it counts and which of them match
  the history leak; the content does not). The check is the same one `blame_file_on_disk` makes,
  and it runs in `BlameRun::start`.
- The text of the file is looked up through the long-lived object reader (commit, tree, entries),
  so no command line holds the path and no new run is needed. It uses the diff view's limits and
  rules and no second ones.

**Why each option (all working choices).** Checked on Git 2.54 (Apple Git-157) with a
repository that sets each value.

- `--no-textconv`: plain blame runs `diff.<driver>.textconv` programs. Pinned off.
- `--diff-algorithm=myers`, `--indent-heuristic`: `diff.algorithm` and `diff.indentHeuristic`
  change which lines are blamed. The command line wins over the config.
- `--no-ignore-revs-file`: `blame.ignoreRevsFile` changes the attribution, and when it names a
  file the repository does not have (a common global setting) every blame fails. `-c
  blame.ignoreRevsFile=` does not reset it (the empty entry sorts first), and
  `--ignore-revs-file=` does not either (its empty entry comes after the config's in the same
  list, and Git opens the missing file). `--no-ignore-revs-file` clears the list before any file
  is read. Found in review; in Git's source at v2.31.0 it is a string-list option that is cleared
  when negated.
- `-c blame.showRoot=false`: with `true` the `boundary` line is not printed. The model keeps the
  mark.
- Not pinned, since they changed nothing in `--incremental` output: `blame.coloring`,
  `blame.date`, `blame.markIgnoredLines`, `blame.markUnblamableLines`.
- `--end-of-options` is not used. The commit cannot be an option and the path follows `--`.
- A known difference: Git applies `.mailmap` to blame's names even with `log.mailmap=false` and
  `mailmap.file=/dev/null`. It cannot be switched off. The gutter can show a mapped name where
  the graph shows the recorded one. Working choice: leave it and document it.

**Not verified.** Only Git 2.54 was available. On the minimum Git, 2.31.0, these were not
checked: that `--no-textconv`, `--no-ignore-revs-file`, `--diff-algorithm=myers`
and `--indent-heuristic` are accepted by `blame`, and what `--end-of-options` does there. My
reading is that blame passes unknown options on to the diff option parser, so the first and the
last two are accepted, but that is only a reading. The CI runs on whatever Git the runners have.

**The model.** `BlameModel` holds one `u32` per line (the slot of its entry), the entries (a run
of consecutive lines: source line, count, origin), the origins (commit, file name, previous),
the commits (author index, time, zone, summary offset), the authors and file names once each, and
the gutter runs (a map from the first line of a run to its end and attribution, joined as entries
are applied, so `gutter_run` is a search among the runs and not a walk over entries; a file where
Git prints one entry for each line has one run). Output arrives in any order and is applied as it
comes. For a file of 13,462 lines and 2,815 commits (about 3,000 entries and as many runs, 7
authors, 3 file names, summaries of about 10 bytes) the test measures 638,848 bytes, 47.5 bytes
per line, of which about 120 KB is the runs (counted at 40 bytes each, an estimate). Summaries of
60 bytes would add about 140 KB, about 0.78 MB in all. These figures are the model only. The
parser keeps tables of the commits, authors, file names and origins it has seen until the run
ends, which are extra while the run lasts (my estimate for this file is some 0.2 to 0.3 MB; not
measured). The test asserts under 1 MiB for the model.

**The parser.** `IncrementalParser` takes bytes in any chunking and keeps no more than one
line and one entry, besides those tables. Unknown keys are skipped. Malformed input (a
header-like line before `filename`, a count of zero, a number over 32 bits, a bad quote, a bad
time or zone, an unfinished entry at the end, a line over 64 KiB that is not free text) is an
error and never a panic. A line over 64 KiB that is a commit's subject, or the name or mail of
its author or committer, is cut to its first 64 KiB, and the summary and names are cut again
to their own limits (working choice: the blame of a file does not fail for what somebody
wrote in a message). Authors and summaries that are not UTF-8 are converted with replacement
characters; file names stay bytes. A parse error kills `git` and ends the read at once
(working choice; the read does not wait for Git to finish), and a cancel that comes with it is
still a cancel.

**Windows.** A path with a backslash or a colon is refused where the program runs on Windows,
as the work-tree reads (`disk.rs`) already do. A tree entry whose name holds a colon or a
backslash (made on another system) is therefore `Absent` on Windows. The rule is one function with a
parameter for the platform, so that it is tested on every system.

**Working choices on the text.**

- Binary means a NUL byte in the first 8,000 bytes (the diff view's rule, which is Git's), not
  any NUL byte as a looser reading of "NUL bytes" would have it.
- The line count of the text and of the model agree: both count a last line without an end, and
  an empty file has no lines. CRLF does not change the count.
- A file on disk that a driver converts on the way in (a clean or a process filter), or that
  has a `working-tree-encoding`, is refused (`UsesFilter`, `UsesEncoding`): blame would not be
  the blame of what Git stores. A driver with only a smudge command is not refused. The raw
  bytes on disk are shown otherwise.
- A path that is not a file of `HEAD` is `NotInHead` from `blame_file_on_disk`, before any run
  (untracked, new in the index only, no commit yet). `FileText::link` marks the text of a
  symbolic link (mode 120000 at a commit, a link on disk).
- `diff.algorithm=patience` and `diff.indentHeuristic=false` each have a test with a real pair
  of file versions where plain Git blames other lines, found by a random search.

## Iteration 5 (package 2): the file history runs

Facts about the runs as built (`crates/gitmedussa-core/src/git/run.rs`, `src/file_log/`). The exact
command lines are in the pinning table. Everything here that is not a Git fact is a working choice
of the package's author, not a decision of the maintainer; each is marked.

**The earlier history** is `git --literal-pathspecs log` with the diff-safe options, `--follow
-M50% -l1000`, `--root --diff-merges=first-parent -z --date=raw --format=<the history format>
--name-status --no-relative --ignore-submodules=none`, then `--end-of-options <start> -- <path>`.
Both runs have `-c core.precomposeUnicode=false` before `log`, the earlier history also `-c
diff.renameLimit=1000`. **The later commits** are the same without `--follow -M50% -l1000` and
without the second `-c`, with `--no-renames --no-follow`, and `<start>..<head>` as the revision. **The ancestor check** is `git merge-base --is-ancestor <start>
<head>`.

- `--follow` is the only way Git gives a file's history across renames. It takes one path.
- `--literal-pathspecs` is a global option placed before `log`: the path is no pattern and no
  pathspec magic (a file named `*`, `[a]` or `:(top)x` is that file). Tested with such names.
- `--end-of-options` goes before the revision. The revision is an object id or two joined by `..`,
  hex by construction, so it cannot be read as an option in any case; the option is added because
  the brief asked for the revision to be placed so that it cannot be one. `--` goes before the path.
  `merge-base` gets no `--end-of-options` (two hex ids; the option's version in that command was not
  checked).
- No `GIT_FLUSH=0`, unlike the history run: the entries of one file are few and far between, so Git's
  flush after each commit (the default on a pipe) delivers each as found.
- `--root` is there because `log.showRoot=false` would hide the first commit (tested).
- `--diff-merges=first-parent` (a working choice). Without it `--follow` lists no merge, because it
  prints nothing for a commit with no diff, while a plain path log lists one: the two runs would
  disagree. With it a merge is compared with its first parent, as the changed files of a commit are,
  and is listed once when the file differs from it. Tested on a merge that resolved a conflict, on
  a merge that left the file alone (not listed, also in the later run: there Git prints such a
  merge with no status record, and the parser drops a commit with none), and on clean merges. The visible consequence: an
  ordinary merge of a branch that changed the file is a row of its own beside the branch's commit,
  and a commit listed from the user's changed-file row (which is also against the first parent) is
  always there. The maintainer may prefer no merge rows; that means dropping the option, and
  `--follow` then lists none.
- `-M50%` and `-l1000` are what the changed files use. `-l1000` does not reach the rename search
  of `--follow` (checked on 2.54: with `diff.renameLimit=1` in the repository a rename among several
  files was lost and the history stopped); the config key does, so the earlier history has `-c
  diff.renameLimit=1000` too (tested with six renames with edits in one commit and the limit at
  1). `--no-renames` in the later run fixes `diff.renames`, and `--no-follow` fixes `log.follow=true`
  (which `--no-renames` does not stop; `--no-follow`, the negation of `--follow`, is there since
  2.31.0 at the latest by the review's reading of `diff.c`, not looked up again; the config test
  sets it, on 2.54 only). `--no-relative` and `--ignore-submodules=none` likewise for
  `diff.relative` and `diff.ignoreSubmodules`. A test sets nineteen config keys that change `git
  log` and checks that the entries are the same.
- `-c core.precomposeUnicode=false`: Git on a Mac rewrites a path on its command line to the
  composed Unicode form when that key is on (Git sets it on a Mac), so a decomposed name gave the
  history of another file or none. Tested with a decomposed name alone and beside its composed twin
  (the test sets the key; it can only fail on a Mac). The other runs that put paths after `--`
  (`IndexSizes`, `Untracked`) do not have it and were not changed. Checked by hand on this Mac: a
  path from the work tree is already composed (the index there holds composed names), so those
  runs only meet the problem for an index with decomposed names made on another system, where a
  size or an untracked folder would go missing. Not verified beyond one manual try.
- **Copies** (a working choice): `--follow` detects copies as well as renames and goes on with the
  source's history. An entry of status `Copied` gives the source (`copied_from`), and the older
  entries carry the source's name. Before, a copy was reported as an added file and the old name
  was kept, so the next rows were labelled with the wrong path.
- **The later run follows a move after the start** (a working choice, not a decision of the
  maintainer). Git follows a name back in time, never forward, so the plain later run shows a move
  as a deletion of the old name. When the newest entry of a later run is a deletion, the module
  runs the changed files of that commit (the details panel's run, `-M50% -l1000`), looks for a rename
  whose old path is the file, and if there is one reads the later commits of the new name since
  that commit, then that commit as `Renamed`, then the rest, newest first; repeated up to 32 times.
  Limits: only the newest entry is looked at (a file moved and then re-created under its old name is
  not followed); a rename the changed files do not show, or made on a side branch, stays a
  deletion; each move is one more `git` run. Tested: one move, two in a chain, a chain longer than
  the cap, a real deletion, a deletion followed by a new file of the same name. The same is
  limited on the earlier side: a rename on a side branch while the main line edited the old name
  shows, in the middle of the history, as a deletion of the old name (Git's `--follow`).
- Neither run simplifies history (checked on 2.54): `--follow` lists every commit that changed
  the file, and with `--diff-merges=first-parent` the later run does too: on a merge made with
  `-s ours` the side's commit is listed in both (tested), where a plain path log without the option
  omits it. An earlier text of this section and of the module documentation said the later run has
  Git's default simplification; it does not.
- A start that is the head is a finished run with no entry, no `git` run made (a working choice;
  `None` stays for a start that is not part of the head). The start commit need not be the first
  entry (a merge that took the file unchanged from its first parent is not listed), and the
  caller skips the later run when `HEAD` is unborn: both are in the module documentation.
- Batches (a working choice): the run reads Git's output on a small thread (a 64 KiB block at a
  time, four in flight), so the consumer can wait for output with a time limit. The first batch
  goes as soon as the parsed output is used up; a full batch (512) goes at once; otherwise, when the
  parsed output is used up, the batch goes if the last went 30 ms ago or more (the history load's
  pause), and if not the entries wait for the rest of the pause for more output and go when none
  comes. The parser also stops after the header of a commit when nothing of it is buffered (the
  commit may turn out to have no record about the file, which only the next header tells), so a
  held entry is not stuck behind it. Two earlier forms were dropped. Holding entries until the next
  entry or the end (the history load's rule) left a recently busy file with 1 to 3 rows and the
  rest only when Git ended its walk (40 edits behind 80,000 other commits: 0.45 s). Sleeping out
  the pause held Git back and doubled the time to the end. The cost of the thread: one 64 KiB
  stack and a few blocks of memory per `git` run of a file history.
- A move made by a merge commit is followed (the changed files are against the first parent) and
  the side branch's commit of the same move stays as a deletion row of the old name; a commit that
  two of the runs both found is listed once; a name Windows cannot ask about (a backslash, not
  UTF-8) is not followed and the commit stays a deletion, without failing the run.
- Whether the start is part of the checked-out branch is asked of Git (a working choice): the
  application's commit store holds parents but no id-to-row map, and Git has the commit-graph file.
  Exit code 1 is an answer, not an error. The head is an object id given by the caller, not the word
  `HEAD`.
- A path that is not the name of one file is refused before any process starts, by the blame runs'
  rule (`blame_path_refusal`, shared: empty, a NUL, an empty part, `.` or `..`, and on Windows a
  backslash or a colon), and on Windows also a path that is not UTF-8 (a working choice for Windows,
  where Git reads a backslash as a separator; tested through a parameter on every system, and on
  Windows by CI). Before the merge with the blame package the file-log rule was its own (empty,
  NUL, and on Windows a backslash or not UTF-8); a colon and the empty parts were not refused.
- Git versions: `--end-of-options` since 2.24.0 (RelNotes 2.24.0; `revision.c` at v2.31.0 handles
  it). `--diff-merges=first-parent` is in `Documentation/diff-options.txt` at v2.31.0 and not at
  v2.30.0 (`Documentation/RelNotes/2.31.0.txt`: "git log learned a new --diff-merges=<how> option").
  The other options of the two runs and `merge-base --is-ancestor` are old; their versions were not
  looked up. All of it was run on 2.54.0 only (this Mac); an older Git was not run.
- Measured (release build, M-series Mac, git 2.54.0 Apple Git-157, `synthetic-100k`: 99,052
  commits, commit-graph file; median of five, second review round): the earlier history of a file
  that about one commit in nine changes (9,636 entries, 20 batches) has its first batch after
  12.6 ms and ends after 0.51 s. The later commits from 2,000 commits back (929 entries, 3 batches)
  take 17 ms for the ancestor check, 54 ms to the first batch and 77 ms to the end. A file with 40
  quick edits behind 80,000 other commits (a scratch test, release, a loaded machine): all 40
  rows after 27 to 173 ms (the first batch after 18 to 133 ms), the end after 0.78 to 1.4 s; with
  the previous rule the 40 rows came with the end. (The first version of the later run, which gave
  a row to every merge that Git printed with no record, counted 1,981 entries in the first
  figure's range; the 929 are the commits that changed the file. Before the batches were
  coalesced the earlier history came in 3,389 batches.)

## Iteration 5 (package 5): the file history screen

Where the screen lives, who runs what, and the seams the next packages use. What the user sees and
how it differs from the mockup is in the
[design decisions](../design/decisions.md#the-file-history-screen-as-built-iteration-5-package-5).
The choices below are the package author's working choices unless a decision is named.

**Modules** (`crates/gitmedussa/src/history/`).

- `model.rs`: the list as pure state (items, rows, the selection by commit id, the later line, the
  extra row). No GPUI, no threads.
- `chunk.rs`: the rows, in chunks of one record per row and one byte buffer of text.
- `text.rs`, `list.rs`, `strip.rs`: the words, the rows as elements with a text cache of 512 rows,
  and the strip and banner.
- `sides.rs`: the two blobs of a row, found by walking the commit's trees.
- `source.rs`: what the screen asks of Git and how it is stopped. The real source runs Git; a test
  puts a hand in its place and sends messages in any shape.
- `diff_pane.rs`: the diff view and the worker of the diff for the row shown.
- `view.rs`: the screen (`HistoryView`). `points.rs`: the benchmark's timing points.
- `main_window/history_slot.rs`: opening, closing and the events, in the window.

**Which thread runs what.**

- The foreground thread owns the screen, the model, the pane and the text cache. One task drains the
  screen's channel and applies everything that is waiting as one update (`apply`), so a burst of
  batches is one change of the screen and one draw.
- Three threads of the real source read Git: `file-history-log` (the earlier history),
  `file-history-later` (the ancestor check, then the later commits) and `file-history-sides` (one
  long-lived `git cat-file` for the whole screen). The two log threads convert each batch of the
  core to a chunk, so the conversion is off the foreground thread.
- The diff itself is read by a worker of the screen's own (the details worker the window starts for
  a page), asked for the row's `FileRequest`. Its replies come back on a channel that a second task
  drains.

**The tree walk.** A row knows its commit, first parent, status and paths, not the blobs. The
sides job walks the commit's tree and then each folder of the path with one `cat-file` reader, and
the same for the parent (or the old path of a rename or a copy). It is exact for every status. The
answer carries the job number and is shown only when it is the latest job of the screen.

**The stop contract and its layers.** Every run of the screen is stopped when the screen is closed
(Escape, the X, "Show in graph"), replaced, or dropped with its tab or window.

- `HistoryView::stop` calls `HistorySource::stop`, then the stop hooks registered on the view; the
  view's `Drop` calls `stop`. The window's `drop_page_history` and the page's `close` use them.
- A `Stop` (`source.rs`) holds the kills of the processes of a worker. A worker registers each kill
  when it starts the process; a kill registered after the stop runs at once.
- The core's `FileLogCancel` kills the `git log`. The ancestor check is registered with the same
  cancel before it is waited for (see the seam below), so closing during a slow `merge-base` ends
  the wait and kills it.
- A newer selection cuts the read of the one before only when that read has stalled for 100 ms
  (`ObjectCancel::cancel_if_stalled`, as the details worker does), and a stale answer is dropped by
  its job number. Quick selections therefore do not start a `cat-file` each.
- The stop tests (`tests/history_stop.rs`) use a stand-in `git` written in Rust
  (`examples/history-stand-in-git.rs`), so they run on Windows too, with no `ps`. Run `cargo build
  -p gitmedussa --examples` before `cargo test --test history_stop` (a test target does not build
  examples). Proof on Windows is the CI run.

**One update per drain; selection by id.** The selection is a commit id (or the extra row). A row
click, a key and the later line all go through the model, which keeps the id; the row index is only
a cache moved when rows are added above. Items put above a scrolled list move the scroll offset by
as much, so the screen does not move; at the top nothing is changed.

**The text cache.** The text of a row (subject, second line, short id, initials) is built when the
row first comes into view and kept for 512 rows, so a frame builds no string for a row seen before.

**Memory.** A chunk is sized exactly (`shrink`) and a path that repeats is stored once. A realistic
row (author 18 bytes, subject 68, path 69) takes 158 bytes; before the change it was 264. 100,000
rows are about 15.8 MB (the rows' chunks only).

**Seams for the next packages.** All are on `HistoryView`, which `MainView::history_view()` gives.
`MainView::open_file_history(path, start, kind, window, cx)` is the one way in and does not change.

- `set_extra_row(label, note)` puts a row above everything ("Uncommitted changes", package 4).
  `select_extra` and `select_commit(id)` select as a click does.
- `HistoryEvent::SelectionChanged(HistorySelection)` says what is selected: `Extra`, or `Commit`
  with the id, the first parent, the status, the path and the old path (`SelectedCommit`).
- Package 4's own diff: while the extra row is selected, `show_extra_document(document)` puts a
  `DiffDocument` in the diff view, with the controls alive. Their events come back as
  `HistoryEvent::ExtraDiff(DiffEvent)` for the owner to answer. Or `show_extra_request(header,
  request)` has the screen's worker read a `FileRequest`, and the screen answers "Load anyway",
  "Ignore whitespace" and "Compute MD5" itself. Both give false when the extra row is not the
  selection.
- Package 6: `set_file_view(view)` shows the Diff / File switch and the File side;
  `set_header_extra(view)` puts the blame switches in the header. The list keys act only when the
  list has the keyboard, so the File view takes its own keys (Escape still closes the screen).
  `add_stop_hook(hook)` runs `hook` once when the screen is stopped, by any way of closing or by
  `Drop`, so that the File view's runs end with the screen.
- The core's seam for this package: `FileLogCancel::new()` and `FileLogRun::start_later_with(repo,
  request, &cancel)`. `start_later` is `start_later_with` with a new cancel. The ancestor check is
  registered with the cancel before it is waited for, and a cancel made before the call starts no
  process. A cancelled check is `Error::Cancelled`.

**Working choices.**

- A diff that the page is asked to show closes the history. "Show in graph" closes it and clears
  the diff that was underneath. This keeps one thing on the right side of the page.
- `HEAD` is read once, when the screen opens, from the graph's refs (the ref that is the head or is
  checked out). When no ref is known yet, the later run starts once when the refs arrive.
- A failed later run shows nothing: no line and no error.
- A merge is diffed against its first parent; a copy against its source.
- The line "Show N later commits" waits for the earlier run's first row or its end.
- After the search box, the left panel's filter or the finder is left, the keyboard goes to the
  history. Whether focusing the search should close the history is a question for the maintainer.

**Limits.**

- All rows are kept in memory (about 158 bytes each). 100,000 rows are 15.8 MB for the chunks alone; a file with more is
  not expected.
- The later run follows at most 32 moves of the file after the start (the core's cap).
- A start that is not on the checked-out branch gets no later commits.
- One `cat-file` per screen; a very deep path is a few reads per side.
- Stopping on Windows is tested through the stand-in `git`; it has run on CI only.
- Typing in the toolbar search while the history is open filters the hidden graph with no feedback.

## Iteration 5 (package 6): the File view and the blame gutter

How the File view is built and stopped. What the user sees and how it differs from the mockup is in
the [design decisions](../design/decisions.md#the-file-view-and-the-blame-as-built-iteration-5-package-6).
The choices below are the package author's working choices unless a decision is named. The core's
blame (`BlameRun`, `BlameModel`) is described in "Blame in the core (iteration 5, package 3)".

**Modules** (`crates/gitmedussa/src/history/file_view/`).

- `words.rs`: every sentence, age, tooltip and colour rule as pure functions. No GPUI.
- `index.rs`: where each line starts and how wide the widest is (the core's `LineIndex`, four bytes a
  line), built once, off the foreground thread.
- `source.rs`: the `FileSource` trait, the messages (`FileMessage`) and the real source. A test puts
  a hand in its place and sends messages in any shape.
- `view.rs`: `FileView`, the state machine. `body.rs`: the elements (the lines in view, the gutter,
  the strip, the panels). `controls.rs`: "Show blame" in the header. `points.rs`: timing points.
- `main_window/history_file_view.rs`: the window's side: the source, the sink, the clock and the
  feeding of the automatic refresh to the view of the open screen. It adds about 4 lines to
  `history_slot.rs`.

**Which thread runs what.**

- The foreground thread owns the view, the text, the index and the blame model. One task drains the
  view's channel and applies everything that is waiting as one update and one draw (`receive`
  per message, one `notify`).
- `file-view-text`: one thread with one long-lived `git cat-file` (an `ObjectReader`), for the text
  at a commit; the file on disk is read by the thread itself. The thread builds the line index. It
  is made by the first read, not by opening the screen.
- `file-view-blame`: one thread for each blame run, which runs `git blame --incremental` and sends
  batches. At most one run goes at a time.
- Nothing that grows with the file runs in a frame: a frame builds the lines that meet the viewport
  (a position in `f64` pixels, the diff view's `ScrollState` and scrollbars), reads each from the
  index and shapes only those.

**The stop contract.** Every `git` process of the view ends with the screen, and with whatever made
it stale.

- `FileSource::stop_blame` kills the run in flight. It is called when the selection moves, when the
  Diff side is shown, when "Show blame" is turned off, when the user presses Stop, when a switch
  changes (a new run replaces the old), and when a batch cannot be applied.
- `FileSource::release_text` drops the text worker: its thread ends and its `cat-file` is killed. It
  is called when the Diff side is shown, so a screen that is not showing a file holds no extra
  process or thread. The next read makes them again.
- `FileSource::stop` is the screen's stop hook (`HistoryView::add_stop_hook`, which runs it once
  when the screen is stopped by any way of closing, and when it is dropped). After it nothing starts.
- A `Stop` (the history screen's, `register`) holds the kill of the blame process; a kill registered
  after the stop runs at once, so a stop that comes while `git` is starting kills it. A worker whose
  receiver is gone ends the run too.
- Messages carry numbers. A text answer is shown only when its job number is the latest; a blame
  message only when its run number is the run that goes and has not ended. A newer text request
  cuts the read of the one before only when that has stalled for 100 ms (as in the history screen),
  so quick selections do not start a `cat-file` each.
- Proof: `tests/file_view_stop.rs` runs a real repository with the stand-in `git` (mode
  `hang-blame` or `hang-cat-file`) and looks for processes that still beat after closing the screen,
  closing the tab, selecting another row, showing the Diff side, turning blame off, Stop, and
  changing a switch. It runs on Windows too (the stand-in is a Rust program). Run `cargo build -p
  gitmedussa --examples` first.

**When blame starts.** The text arrives; the frame that shows it is built; after that frame was
presented (`cx.defer` from the render) the view starts the run, after 200 ms when the cause was a
selection (so that a quick walk down the list starts one run) and after 1 s when it was the
automatic refresh. "Show blame" and the switches start at once once the text is shown. A run is
identified by the text's generation and the switches in effect (`copied` implies `moved`): the same
key never starts twice, so a stopped run is not resumed and a refresh that finds the same bytes
restarts nothing.

**Refresh and throttling.** The page's `UncommittedPanel` emits `StatusApplied` for every status it
reads. The window sends it to `FileView::work_tree_changed`, which does nothing unless the File side
shows the file on disk. It then reads the file again; if a read is in flight, one more is queued
after it. If the bytes are the same nothing changes; if not, the new text replaces the old with the
scroll position kept, the gutter is cleared and, only when blame is on, a run starts after 1 s.

**Memory per open view, and when it is freed.** The text bytes, four bytes a line for the index and,
with blame on, one blame model: four bytes a line plus about 40 bytes for each commit's run and the
commit table (the core's figure is about 47 bytes a line). For the measured file of 13,462 lines
and 2,815 commits, the test counts about 0.37 MB for text, index and an empty model, and the model
filled for the whole file is about 0.6 MB. One model is held at a time. The text and the model are
freed when the Diff side is shown, replaced when another file is shown, and dropped with the screen.
The view holds the whole text: a file at the size limit is a few MB.

**The key context and its bindings.** The File view is one element with the key context `FileView`
and its own focus handle; `bind_file_view_keys` (called at start-up with the other bindings) binds up,
down, page up, page down, home and end in that context. When the File side is shown the next frame
gives it the keyboard. Escape is not bound there: it reaches the history screen's own context and
closes the screen. The history list's keys act only when the list itself has the keyboard (a click
on a row gives it back).

**Seams.** `FileViewEnv { source, points, clock }`; `MainView::set_file_view_source`,
`set_file_view_points`, `set_file_view_clock`, `history_file_view()`. `FileView::set_blame(bool)`
is for package 8 ("File blame" opens with blame on). `FileView::receive` takes a message as if the
source sent it (tests).

**Timing points** (`FilePoint`, armed through `set_file_view_points`; nothing is read while no sink
is armed): `TextShown`, `FirstBlameShown`, `BlameComplete`. Each is told from a frame that has been
presented.

**Working choices.** The tooltip is built when shown. The blame model is replaced by a new empty one
whenever a run starts, so one model is held. The stand-in `git` has a `hang-blame` mode. A text
reader is not kept while the Diff side shows.

**Limits.**

- The whole text of a file is held. The size limit of the diff view bounds it.
- The gutter shows an entry at the first line of a run only.
- Run-level behaviour on a real Windows window was not looked at; the tests ran on CI.

## Iteration 5 (package 4): the "Uncommitted changes" row of the file history

What the user sees is in the
[design decisions](../design/decisions.md#the-uncommitted-changes-row-as-built-iteration-5-package-4).
The choices below are the package author's working choices.

**Modules.**

- `history/uncommitted.rs`: pure. `file_of(snapshot, path)` says whether the file has uncommitted
  changes and builds the request. No GPUI, no Git.
- `main_window/history_uncommitted.rs`: the owner of the row, an entity kept alive by the page's
  history subscription (`attach`, called once from `open_file_history`).
- `HistoryView` gets only small additions: the strip of the extra row, the event
  `ShowUncommittedInGraph`, and a fix in `set_extra_row` (see below).

**No core piece.** The diff is a `WorkTreeFileRequest` of the side `Unstaged` whose old side is
`HEAD`'s blob and mode, and whose new mode is the file on disk's (0 for a file gone). The core
already reads the new side of such a request from disk, with the size limit, the binary check, no
symlink followed and no filter run; a core test
(`a_request_with_the_head_blob_as_old_side_is_head_against_the_disk`) pins this.

**The state comes from the panel.** `file_of` reads the snapshot of the uncommitted-changes panel,
which the automatic refresh keeps current, so the row asks for no status run. `HEAD`'s side is the
staged entry's old side, else the unstaged entry's (the index is `HEAD`), and for a conflict the
"ours" side, which is `HEAD`. A staged rename gives `HEAD`'s side under the old name only; the
request keeps that blob and reads the disk under the NEW name (`UncommittedFile.renamed_to`),
which needs no core change because the request names the old side by its blob. The row's strip
says "Renamed to <new path>" through `HistoryView::set_extra_detail`; a new name that is gone
from the disk, or an old name back on disk, is read under that name without a rename. A file
staged for deletion and back on disk counts as on disk also when the status lists it inside an
untracked folder (`dir/` as one item). The panel keeps 1,000 entries of each list, so a file past
that has no row.

**What follows the refresh.** The owner subscribes to the panel's `StatusApplied` (sent on every
read, changed or not) and to the screen's `HistoryEvent`. The row is set with `set_extra_row`;
while the row is selected the diff is read again on every `StatusApplied`, with no loading state,
and a document equal to the one shown (`same_document` of the graph's working-file diff) is not
applied.

**Stopping.** `WorkTreePort::diff_stoppable(request, origin, &Stop)` is a new default method (it
calls `diff`); `RealWorkTree` overrides it. It takes a ticket from the object reader's canceller
and registers the canceller with the `Stop`: a stop that comes while the diff still runs `git
config` and `git check-attr` makes the reader refuse the requests that follow, and one that comes
later kills the `cat-file` that a blocked read waits on. For this the core's `on_disk` now keeps a
ticket the caller gave the reader (it used to take its own, after those runs, which made an early
stop lost; the core test `a_cancel_before_the_reads_start_refuses_them` and the window test
`a_stop_that_comes_while_the_read_is_starting_leaves_no_process` pin it). The screen's stop hook,
a newer read and a selection of a commit call the `Stop`. The read has a thread of its own
(`history-uncommitted-diff`), not the shared pool, because it can wait long on Git. A
reader is for one call: `work_tree_diff` keeps a ticket that is on the reader, so a reader
reused after a cancel refuses the next diff (the port makes a reader for each call). The two
short runs (`git config`, `git check-attr`) are not killed by a stop: they end by themselves and
the answer is dropped. A `git` that stays silent in those runs is left to the window's silence
watchdog, which is the author's reading of the core's documentation and was not run for this row.

**A fix in the screen.** `set_extra_row(None)` while the extra row was selected moved the
selection in the model but did not update the strip, the diff or the event. It does now. When
no commit row is there to move to yet, the pane is cleared (it said the old diff).

**The File side (package 6, when merged).** The owner reads the row's diff on every refresh while
the row is selected, also while the File side is the one shown. This is a small cost, accepted
for now: the owner does not know which side is on screen.

**Tests.** `tests/history_uncommitted.rs` (real repositories, real `git` through the stand-in),
`tests/history_uncommitted_stop.rs` (the stand-in hangs `cat-file`; the process of the row is
found by its beat file), `tests/history_extra_row.rs` (the screen's part, with a hand for Git).
`RealWorkTree::with_program` lets a test put the stand-in in place of `git` for the work tree.

## Iteration 5 (package 8): the right-click menu on a file

What the user sees, the rules and the working choices are in the
[design decisions](../design/decisions.md#the-right-click-menu-on-a-file-as-built-iteration-5-package-8).
The choices below are the package author's working choices unless a decision is named.

**Modules** (`crates/gitmedussa/src/`).

- `overlay/menu.rs`: the state of a pop-up menu as plain data (`MenuItem`, `MenuState`): which items
  can be chosen, which one is highlighted, and the keys' walk over the items (skipping the ones
  that cannot be chosen, wrapping). A separator is a flag of the item below it (`separated`), not an
  item, so it has no index. No GPUI; plain `#[test]`s.
- `overlay/menu_view.rs`: the menu on screen (`ContextMenu`). It tells its owner what happened with
  `MenuEvent::{Chosen(index), Closed}` and binds Up, Down, Enter and Escape in the key context
  `ContextMenu` (`bind_menu_keys`, called by `bind_main_keys`).
- `shell/file_menu.rs`: what a row asks for. `FileMenuTarget` is built from a row's data by value
  (`commit_file`, `work_tree_file`, `stash_file`) and says which of the three items work and where
  each opens (`Place`: the path at the start commit, and the commit). `with_head` puts `HEAD` in
  the places of a work tree file. `FileMenuRequested` is the typed event the three panels emit
  (`position`, `target`, and the `RowMark` of the row). `target_row` draws the target mark.
- `main_window/file_menu_slot.rs`: the window's side: opening, closing, running an item, marking
  the row, and `connect_file_menus`, which subscribes the details, the uncommitted and the stash
  panels. The panels know nothing of the menu but the request and the mark.
- Per panel, a small `menu.rs` (`commit_details`, `uncommitted`, `stash_details`) holds the row's
  right-press handler, the mark and its accessor.

**The menu component.**

- A menu is not an `overlay::Layer`. The layer takes the whole window's mouse and takes only the
  left press; a menu must let a right press through to the row under it, and the wheel through to
  what scrolls. It shares the layer's `Restore` and `keep_focus`.
- It is `deferred(window-sized element that hears the wheel, containing anchored(panel))`, priority
  2. `anchored` with its default fit mode flips the menu at the right and bottom edges. The panel
  occludes the mouse, so nothing behind it is pressed, hovered or scrolled.
- A press outside is heard in the capture phase (`on_mouse_down_out`). The left and middle press
  close the menu and are stopped; a right press closes it and goes on, so the row under it opens
  its own menu, which is how the menu "moves".
- `observe_window_activation` closes it when the window loses the keyboard.
- The keyboard goes to the menu when it opens and back to what had it when it closes (`Restore`);
  `file_menu_layer` calls `keep_focus` every frame while the menu is open. Row handlers call
  `window.prevent_default()` so the window does not take the keyboard from the right press.
- Nothing is built until a menu opens: the slot is an `Option`, and a row costs one listener.

**Ownership and cost.**

- One slot per window, holding the page it belongs to. It is dropped, without a focus restore, in
  `show_page`, `close_tab_then`, `close_all_tabs` and `reload_page`; with a focus restore when the
  finder or About opens.
- A target is captured by value when the menu opens (path bytes, start commit, which items work),
  never an index into a list, so a refresh does not change an open menu.
- The staged and unstaged rows of the work tree keep their row position, not a copy of the path.
  The untracked rows and the children of an opened untracked folder copy their path once per row.
- Known one-frame window: a tracked row's handler finds its entry by row position at the moment of
  the press. A refresh that changes the list between the painted frame and the press can open the
  menu for the entry that is now at that position. The mark follows the entry the menu was opened
  for, so what is marked is what the menu acts on.

**The one rule for working files.** The uncommitted rows take the name to ask under from
`history_path` in `shell/uncommitted/model.rs`, the rule of the History button and the row icon.
The commit `HEAD` names comes from `MainView::head_of_page`, the one helper, in `open_file_menu`.
There is no second rule in the menu.

**How "File blame" opens.** The menu's "File blame" calls `MainView::open_file_blame(path, start, ..)`.
It opens the screen through the same private `open_history` as `open_file_history` (whose signature
did not change), with the File side wanted and `HistoryEnv.blame` set; the screen keeps the wish
as `HistoryView::blame_wanted()`. The File view reads it in `history::file_view::attach`: after it
has synced with the screen, `if history.blame_wanted()` it calls `set_blame(true)`. So the screen
opens on the File side with "Show blame" on; the blame run is asked for after the text is shown,
with "Detect moved lines" and "Detect copied lines" off. Blame on at open is not saved: each screen
has its own File view, so the next screen opened with "File history" has blame off. "File history"
(the menu, the History button and the row icon) opens the Diff side with blame off.

**Tests.** The state and the rules are plain unit tests. The menu on the test platform
(`tests/context_menu.rs`) and each panel's menu (`tests/file_menu_commit.rs`, `file_menu_wip.rs`,
`file_menu_stash.rs`) run in a window; the work tree ones use real repositories, among them a
staged rename, a rename edited afterwards, a file added then edited, two conflicts and an unborn
branch. The target mark's colours are read back from the painted quads. The File view is given a hand in
place of Git, so the tests check that "File blame" opens the File side with blame on and that a
blame run is asked for after the text.

**Limits.**

- Looked at only on the test platform; never on a real screen on either system.
- The menu has no keyboard way in.

## Fix round 0.5.1 (package 3): the shared divider and the saved layout

What the user sees and the rules are in the
[design decisions](../design/decisions.md#fix-round-051-package-3-the-shared-divider-as-built).
The choices below are the package author's working choices unless a decision is named.

**Modules** (`crates/gitmedussa/src/shell/divider/`).

- `model.rs`: the arithmetic of a row of panes, pure numbers in logical pixels. `Limits`
  (default, minimum, maximum) and `Pane` (limits and wanted size); `shown` cuts the wanted sizes
  when the row is too short, in the order the panes are given, never under a minimum and never
  changing the wanted sizes; `flexible`, `room` and `dragged` are the drag. `NaN` is the default,
  infinities are cut to the limit, a row that is not a number or is negative counts as zero.
  Nothing allocates: `shown` takes and gives arrays.
- `sizes.rs`: the entity `Sizes`, one per window: the wanted sizes and the collapsed flags (a
  `LayoutSettings`), the divider being dragged and a flag that something changed. It notifies on
  every change and sends `Settled` when a change is final: a drag ended, a reset, a collapse
  change. Never while a drag moves. It owns no task, no timer and no observer.
- `handle.rs`: the element `Divider` (a `RenderOnce`): the strip, the cursor, `on_drag` and
  `on_drag_move` for the drag (called on every move of that payload type, so the drag goes on
  outside the strip and outside the window), a mouse up listener over the strip and one outside it
  that end the drag, and `on_click` with a click count of two for the reset.
- `mod.rs`: the guide for the authors of the next dividers, with an example, `Side` (which side of
  its divider the pane lies on; the right panel's pane lies on the right) and `Spec` (a key and
  its limits).
- The main window holds the `Entity<Sizes>`, subscribes to `Settled` (it asks for a save) and
  observes it (it redraws).

**The settings key and its compatibility rule** (`crates/gitmedussa-core/src/settings/`).

- `LayoutKey` names the saved sizes: left panel, right panel, history list, blame gutter.
  `LayoutSettings` holds an `Option<f32>` per key (`None` is the
  default; a size that is not a number, not over zero or over 4096 is `None`) and the two collapsed
  flags. It replaces `PanelSettings`. Sizes are in logical pixels. One set for the application.
- File keys: the panels keep the keys of 0.5.0 (`panel.left`, `panel.right`,
  `panel.details_collapsed`, the last one written always), the new ones are `layout.history_list`,
  `layout.blame_gutter`, and `layout.left_collapsed` (written only when it is on). The format
  version stays 1.
- **Storage rule** (the orchestrator's instruction, a working choice, not a decision of the
  maintainer): a saved size has exactly one key. A divider that exists in 0.5.0 keeps its 0.5.0
  key (`panel.left`, `panel.right`, and the graph's `columns.*`); only a new divider gets a
  `layout.*` key. So there are no `layout.graph_*` keys: nothing released writes them, and the
  graph package wires the save of its own columns. The right panel's collapsed flag has one key,
  `panel.details_collapsed`, and one field in the model (`right_collapsed`). Today the right
  panel's collapse follows the selection and the window does not use the stored flag; the
  side-panels package decides its use. (Package 4: unused, see below.)
- A file of 0.5.0 loads with its panel widths and the defaults for the rest. A file of 0.5.1 is
  read by 0.5.0 without trouble: that reader counts a key it does not know as an unknown line,
  and only a damaged line makes a notice; an unknown line gives no notice and no backup. This was
  checked by running the store's test with the lines 0.5.1 writes against the reader of 0.5.0
  before the reader was changed (`keys_this_version_does_not_know_are_skipped_and_never_make_the_file_unreadable`).
  What 0.5.0 skips it drops at its next save: going back to 0.5.0 loses the new sizes and the
  collapsed left panel, and keeps the panel widths.
- A value that is not a number, is negative, is zero or is over 4096 is read as "not set" for that
  one key and counts as a damaged line, as the column widths always did.

**Saving.** A change that is final asks for a save with the window's usual path: one pause, then
the snapshot is taken on the main thread and the write runs on the background executor. Nothing
is written while a drag moves. (Package 4 converted the right panel's edge too: it has no save of
its own any more.)

**Cost when nothing is dragged.** No observer, timer or task runs while idle: `Sizes` has none;
the window's observer of it runs only when it notifies. The element registers its listeners in
paint as every element does, and its drag-move listener returns at once unless a drag of its own
type is active. The arithmetic uses fixed arrays.

**Tests.** `divider/model.rs` (pure, 21 tests), `tests/divider_sizes.rs` (the entity),
`tests/divider_host.rs` (a window that is not the main window, with the pane on either side), and
`tests/left_divider.rs` (the main window: written once at the end of a drag, double-click, a new
window with the saved file, a narrow window, a saved width over the maximum). In the core,
`settings/text.rs` and `settings/store.rs`.

**Limits.** Not seen on a screen: the look of the strip and its tint, the cursor.

## Fix round 0.5.1 (package 4): the side panels

What the user sees is in the
[design decisions](../design/decisions.md#fix-round-051-package-4-the-side-panels-as-built).

**What is saved.**

- Widths: both panels are in `Sizes` now. The window keeps no width of its own (`right_width` and
  the code that wrote it into the snapshot are gone), and the snapshot is the entity's
  `to_settings()`. A saved width is read through `Sizes::wanted`, so it is cut to the limits when
  drawn and kept as it was in the file until the user drags.
- Collapse: `layout.left_collapsed` is the left panel's state, set through
  `Sizes::set_collapsed(Side::Left, ..)`, which notifies and sends `Settled` (one save after the
  pause, never one per frame). `panel.details_collapsed` is carried through unchanged and not
  written from the window's state: the right panel's collapse is `shell::collapse::Collapse`,
  which follows the selection.
- The window's `settings_snapshot` therefore has two sources of truth fewer than before.

**Modules.**

- `shell/panel_strip.rs`: the strip and the header control, shared by the two panels, so that
  both have the same width, the same stacked letters and the same click. The test selectors are
  `left-panel-strip`, `right-panel-strip`, `…-strip-glyph`, `…-strip-letter-<n>`, and
  `left-panel-close`, `right-panel-close`.
- `shell/left_panel/icons.rs`: `Icon::SidebarLeft` and `Icon::SidebarRight`, two op lists that are
  mirror images (tested), drawn by the existing path painter.
- `shell/panels.rs`: `drawn_widths(left, right, left_open, right_open, total)` cuts only open
  panels, the right one first; `left_edge` and `right_edge` give what a drag of the other panel
  leaves room for; `tooltip_with_key`. The old drag code (`clamp_right`, `handle`, `Edge`,
  `PanelHandle`, `drag_panel`) is removed.
- `main_window.rs`: `left_panel_open`, `set_left_panel_open`, the two actions
  `ToggleBranchesPanel` and `ToggleDetailsPanel` (handled on the shell, so they do nothing behind
  the finder), the two key constants and their bindings.
- `shell/divider/handle.rs`: the line (`hover_line`, `held_line`, `LINE_WIDTH`), a child of the
  strip shown with `group_hover` and, while held, from the drag state of `Sizes`. A hidden strip
  costs nothing; the line is one more quad only while shown.

**Cost.** Nothing runs at rest: no timer, no task, no observer was added. A collapsed left panel
builds a strip instead of the panel and its list; its entity stays. The tooltips' strings are
built once (`OnceLock`).

**Tests.** `tests/right_divider.rs`, `tests/left_collapse.rs`, `tests/side_panel_keys.rs` (with
`_diff` and `_history`, which need their own common module), the new cases of
`tests/divider_host.rs`, `tests/left_panel_window.rs` and `tests/finder_sources_tabs.rs`, and
unit tests in `panels.rs`, `icons.rs` and `finder/commands.rs`.

**Added after review.** `PanelView::read_refs_now` takes in refs that were announced while the
panel was collapsed; `MainView::set_left_panel_open(true)` calls it before the change that
redraws, so the first frame after opening shows the current refs. `toggle_details_context(mac)`
gives the right panel key's context (none on macOS, `!TextInput` elsewhere). GPUI evaluates a
negated predicate as false on an empty context stack, so a lookup through the window finds that
binding only with something focused; the finder's key-hint test therefore reads the keymap itself.

The window's shell element has the key context `MainWindow`. Without a context of its own, with
nothing inside the window focused (the welcome screen) the context stack is empty and the
Windows form of the right panel key (`!TextInput`) is false there, so it did nothing; the Windows
CI run found it. A test binds that form on any host and tries it on the welcome screen.

## Decisions of 2026-12-13: the documentation push

Decided by the maintainer on 2026-12-13, for a documentation-only push on version 0.5.1 (no change
to the application's behaviour and no version change). A later package of the push turns these
entries, and the older ones in this file, into numbered decision records.

1. **README.** It is rewritten for a developer who has never heard of the tool: what it is, a
   picture, what you can do with it, why it is fast in plain words, how to get it. Then, with equal
   weight, how the project is built by one maintainer with AI agents. The old README was judged low
   quality: wrong order, assumed knowledge, too technical.
2. **Voice.** Confident and plain. Short concrete sentences, benefits first, a figure only where it
   impresses at a glance, no hype words. The Medusa theme is a light touch (name, logo, one or two
   phrases), not in every heading.
3. **Technical detail is linked, not shown, in the README.** Benchmark gates, measures and methods
   are linked from it. "Lightning fast, low memory" in plain words is enough there.
4. **More pictures.** Stills and two or three short animations of the application on an invented
   demo repository. Mac pictures only; the start of the status-bar path is redacted.
5. **A documentation site.** MkDocs with the Material theme, published on GitHub Pages by a
   workflow. Parts: User guide; Architecture; Performance; Development and method; Security (how
   the application handles your data, a threat model, releases and supply chain; no
   vulnerability-reporting page).
6. **Decision records.** One numbered record per decision (architecture and design): status, date,
   context, options considered, decision, consequences, links.
7. **Diagrams.** Mermaid in the pages, plus a few hand-drawn SVG pictures for the key ones.
8. **Moving documents.** Existing documents may be moved, split and renamed freely. Nothing is
   lost. Old paths referenced from `CLAUDE.md`, code comments, scripts and workflows are updated,
   and a check proves no link is broken.
9. **Detail.** A high level of technical detail in the site's technical parts, including
   architecture decisions and diagrams.

How the site is built, checked and published: [documentation-site.md](../development/documentation-site.md).
