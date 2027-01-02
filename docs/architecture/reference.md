# Architecture reference

This page holds the tables the other architecture pages point to: every thread, every Git run
and what each run gets, the modules of each crate, and the constants and limits of each part. It
is for looking things up, not for reading from the top. The narrative pages explain why each part
works the way it does. A glossary of the project's terms ends the page.

Everything here describes version 0.5.1. Unless a row says otherwise, a constant is named as it
is in the code, and a link goes to the file on the `main` branch. Code constants use binary units
(1 KiB is 1,024 bytes, 1 MiB is 1,048,576 bytes). Benchmark figures use megabytes of 1,000,000
bytes.

## Threads

Thread names are the ones passed to `std::thread::Builder::name` in the product code. Threads
started only by tests are left out. The crate column says which crate starts the thread; the
threads of the application crate call into the core for their Git work.

| Thread | Crate | How many, how long | What it does | Source |
|---|---|---|---|---|
| main (GPUI) | `gitmedussa` | one, the whole run | Views, layout and painting; draining channels; commit search in slices of about 500 µs; the finder's matching; the settings snapshot | [`crates/gitmedussa/src/lib.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/lib.rs) |
| `gitmedussa-loader` | core | one per history load | Checks Git, opens the repository, reads the stashes, streams and parses `git log`, sends batches | [`load/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/mod.rs) |
| `gitmedussa-refs` | core | one per load, a scoped thread of the loader | `for-each-ref` (and `rev-parse HEAD` for a detached head) in parallel with the log | `load/mod.rs` |
| `commit-details` | core | one per details worker, started by its first request. A tab has one details worker; each open file history screen has another for its Diff side | Commit object, changed files, line counts, the answer cache; owns the worker's first object reader | [`details/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/details/mod.rs) |
| `file-content` | core | one per details worker, started by its first diff | File contents for diffs and MD5 streams; owns the worker's second object reader | [`details/file.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/details/file.rs) |
| `file-diff-compute` | core | one per details worker, started by its first diff to compute | Runs the line diff; one compute at a time | `details/file.rs` |
| `gitmedussa-tracking` | core | one per ahead and behind step | Lists upstreams and counts ahead and behind | [`panel/tracking.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/tracking.rs) |
| `gitmedussa-tracking-batch` | core | up to `BATCH_PROCESSES` (4) scoped threads | One counting run each, `BATCH_BRANCHES` (25) branches a batch, inside a 3 s budget | [`panel/tracking/batch.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/tracking/batch.rs) |
| (unnamed) | core | one scoped thread per batched count | The 3 s budget timer: halts the batch threads when it runs out | `panel/tracking/batch.rs` |
| `file-history-log` | `gitmedussa` | one per open file history screen | The earlier history of the file | [`history/source.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/source.rs) |
| `file-history-later` | `gitmedussa` | one per screen | The ancestor check and the later commits | `history/source.rs` |
| `file-history-sides` | `gitmedussa` | one per screen | The trees and blobs of the selected row, through its own object reader | `history/source.rs` |
| `file-log-reader` | core | one per file-log run, 64 KiB stack | Reads `git log` output into a bounded channel so the parser can wait with a time limit | [`file_log/pump.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/file_log/pump.rs) |
| `file-view-text` | `gitmedussa` | one per File view | The text of the file at a commit, through its own object reader; only the newest request is answered | [`history/file_view/source.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/file_view/source.rs) |
| `file-view-blame` | `gitmedussa` | one per blame run, at most one at a time | Reads `git blame --incremental` and sends batches | `history/file_view/source.rs` |
| `history-uncommitted-diff` | `gitmedussa` | one per request | The diff of the file history's "Uncommitted changes" row | [`main_window/history_uncommitted.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window/history_uncommitted.rs) |
| `git-stderr` | core | one per streamed run, 64 KiB stack | Drains stderr and keeps 16 KiB for the error message | [`git/stream.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/stream.rs) |
| `git-input` | core | one per run whose stdin the engine writes | Writes the input, so a full output pipe never stalls the writer | [`git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs) |
| `git-silence` | core | one for the whole process, 64 KiB stack, started by the first watched run | The silence watchdog; sleeps without a timeout when no read is blocked | [`git/silence.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/silence.rs) |
| `gitmedussa-watch` | core | Windows only: one per watched repository, 256 KiB stack | `ReadDirectoryChangesW` and the coalescing timer | [`watch/windows.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/windows.rs) |
| FSEvents queue | core | macOS only: no thread of gitMedussa's own | libdispatch runs the FSEvents callback and the timer on a serial queue it owns | [`watch/macos.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/watch/macos.rs) |

### Jobs on GPUI's background executor

GPUI's background executor is a pool of threads GPUI owns. The product gives it short, blocking
jobs through `cx.background_spawn` or `cx.background_executor().spawn`:

- the working-tree status read, the diff of an uncommitted file and the files of a stash, all
  through a repository's `WorkTreePort`;
- the refresh's refs, stash and ignored-folder reads;
- the left panel's remotes and open reads;
- the settings write;
- building the split and inline layouts of a large diff;
- freeing a large diff text off the main thread.

Its timers (`background_executor().timer`) pace the settings pause, the blame settle delay, the
"Copied" feedback and the refresh retry.

## Git runs

The concept is on [How Git is run](git-process.md). The code is in
[`crates/gitmedussa-core/src/git/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/git).

### What every run gets

A `GitCommand` ([`git/run/command.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command.rs)) always has:

- **The absolute program path** found at start-up.
- **Stdin from nothing**, so `git` can never wait for input, except for the runs whose input the
  engine writes itself: the object readers, `check-attr` with its path list, and a history with
  stash starts.
- **The global options below**, before the run's own arguments. Command-line `-c` settings beat
  the system, user and repository config, so a repository cannot turn them back on.
- **A cleaned environment**: the process environment minus every variable whose name starts with
  `GIT_` (in any case) and `LANGUAGE`, `PAGER`, `EDITOR`, `VISUAL` and `SSH_ASKPASS`, then the
  variables below.
- **Its own process group** on macOS (`process_group(0)`), or, on Windows, a new job object with
  `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, plus `CREATE_NO_WINDOW` so no console flashes
  ([`git/tree.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/tree.rs)).

| Global option | Why |
|---|---|
| `--no-pager` | Never start a pager (`core.pager`, `pager.<cmd>`, `GIT_PAGER`, `PAGER`) |
| `-c core.quotePath=false` | Non-ASCII paths come out as they are |
| `-c color.ui=false` and `color.diff`, `color.branch`, `color.status`, `color.grep`, `color.showBranch` `=false` | No colour codes, even when the config says `always` (`color.ui` is only the default of the families) |
| `-c log.showSignature=false` | `git log` does not verify signatures, which would start `gpg.program` |
| `-c log.mailmap=false` | Names come out as recorded |
| `-c i18n.logOutputEncoding=UTF-8` | Messages always come out as UTF-8 |
| `-c core.fsmonitor=` | No file-system monitor hook or daemon when the index is read (empty, not `false`: before Git 2.36 the value is a hook path) |
| `-c protocol.allow=never` | No transport by default |

| Variable set | Why |
|---|---|
| `GIT_TERMINAL_PROMPT=0` | Never ask for a user name or password |
| `GIT_OPTIONAL_LOCKS=0` | Read commands do not take locks to refresh the index in passing (which would also run a `post-index-change` hook) |
| `GIT_NO_LAZY_FETCH=1` | A partial clone does not fetch missing objects (Git 2.45 and newer) |
| `GIT_ALLOW_PROTOCOL=none` | No transport is allowed; unlike `protocol.allow`, this overrides a repository's own `protocol.<name>.allow`, so even an older Git cannot fetch lazily |
| `LC_ALL=C` | Git's messages are in English, so errors can be recognised |

**Per-run variables**, fixed by the run: `GIT_IMPLICIT_WORK_TREE=0` without a work tree,
`GIT_FLUSH=0` for the history (Git writes in blocks instead of flushing per commit), and, for runs
that read working files, `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_n` and `GIT_CONFIG_VALUE_n`
overrides that switch off every filter driver the config names.

**Inherited on purpose**: `HOME`, `XDG_CONFIG_HOME`, `USERPROFILE`, `APPDATA`, `PATH`, the
temporary folder, proxy variables. The user's own system and global config still apply, so
gitMedussa shows the repository as the user's Git sees it. Because every `GIT_*` variable goes, a
user's `GIT_CONFIG_GLOBAL` redirection is ignored.

### Finding Git and the errors the user sees

`find_git` in [`git/locate.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/locate.rs) looks in this order:

1. The first runnable `git` in the **absolute** folders of `PATH`. Relative and empty entries are
   skipped, so a `git` in the current folder or inside a repository is never picked. "Runnable"
   means a regular file and, on macOS, an execute bit.
2. On Windows only, if none: `Git\cmd\git.exe` under `%ProgramW6432%`, `%ProgramFiles%`,
   `%ProgramFiles(x86)%` and `%LOCALAPPDATA%\Programs` (a per-user install).
3. Otherwise `Error::GitNotFound`.

The engine's `Error` ([`error.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/error.rs))
carries what the user must be told, in plain English: Git not found, Git too old, not a
repository, a repository owned by another user (with the `safe.directory` path), an unsupported
(SHA-256) repository, Git failed (exit code and a stderr excerpt), Git could not be run, unreadable
output, and Git stopped for silence.

### What no run can reach

How each program a repository could name is kept out of reach:

- **No pager, editor or prompt.** `--no-pager`, a pipe for stdout, `GIT_TERMINAL_PROMPT=0`, and
  `PAGER`, `EDITOR`, `VISUAL`, `SSH_ASKPASS` and every `GIT_*` variable removed.
- **No external diff and no textconv.** For `diff.external` and `diff.<driver>.command`, `--no-ext-diff` on every `log` and `diff-tree`, and
  `--no-textconv` on `log`, `diff-tree` and `blame`; no `git diff` run exists.
- **No filter driver.** For `status`, `ls-files` and blame on disk, every driver named in the
  config gets `clean`, `smudge` and `process` emptied and `required=false` through
  `GIT_CONFIG_COUNT`, plus `core.useBuiltinFSMonitor=false`. `-c core.fsmonitor=` stops the
  file-system monitor hook.
- **No hooks.** No run writes, and `GIT_OPTIONAL_LOCKS=0` stops index refreshes in passing.
- **No signature program.** `log.showSignature=false`, and no format asks for a signature, so
  `gpg.program` and its SSH and X.509 forms (`gpg.ssh.program`, `gpg.x509.program`) are never
  reached.
- **No merge driver.** No `--remerge-diff`, no merge.
- **No transport.** `protocol.allow=never`, `GIT_ALLOW_PROTOCOL=none` and `GIT_NO_LAZY_FETCH=1`;
  no fetch command exists. So `core.sshCommand`, `remote.<name>.uploadpack`, remote helpers,
  credential helpers and askpass are never reached. `GIT_ASKPASS` goes with the other `GIT_*`
  variables.
- **No aliases or changed defaults.** Every `--format` contains `%`, so no `pretty.<name>` alias
  is read. `blame.ignoreRevsFile`, `diff.algorithm`, `diff.renames`, `diff.renameLimit`,
  `log.follow` and similar settings are overridden on the command line for the runs that read
  them.

The test [`git/run/hostile.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/hostile.rs)
arms a repository with trap programs and hostile names. It runs the typed runs against it and
asserts that no trap fires and nothing in the folder changes, byte for byte. For the external diff,
textconv, the clean and process filters, fsmonitor and the signature program, the test first shows
that plain Git does fire the trap. For the merge driver, the SSH and upload-pack commands, the pager
and `pretty` aliases, no run can reach the setting, so the test only shows that nothing started.
[`tests/work_tree_traps.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/work_tree_traps.rs)
does the same for the working-tree reads, with every filter, hook and fsmonitor armed and plain Git
shown to fire each of them first.

### Every Git invocation

The table lists each typed run with its arguments after the global options and the repository
pinning, the code that starts it, and how long the process lives. "Streamed" means stdout is read
while Git still writes. "One-shot" means the whole output is read and the process ends.
"Long-lived" means the process stays and answers many requests over its stdin.

| Run | Arguments (after the global options) | Started by | Lifetime |
|---|---|---|---|
| `Version` | `--version` | `Git::start`: once per load, and once for each other worker that opens the repository (details worker, left panel, uncommitted-changes port, file history, File view) | one-shot |
| `Open` | `rev-parse --path-format=absolute --git-dir --git-common-dir --is-bare-repository --show-object-format --git-path objects/info --show-toplevel` | `Git::open`: as for `Version` | one-shot |
| `History` | `log --no-ext-diff --no-textconv --submodule=short --date-order --date=raw -z --format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s --branches --remotes --tags [--ignore-missing --stdin] [HEAD] --`, with `GIT_FLUSH=0`; stash ids on stdin | the loader thread, once per load and per history refresh | streamed |
| `Refs` | `for-each-ref --format=%(refname)%00%(objecttype)%00%(objectname)%00%(*objecttype)%00%(*objectname)%00%(HEAD) refs/heads refs/remotes refs/tags` | the refs thread beside each load; refresh catch-ups | one-shot |
| `Head` | `rev-parse --verify --quiet HEAD^{commit}` | only for a detached `HEAD`; blame on disk | one-shot |
| `Stashes` | `log --no-ext-diff --no-textconv --submodule=short -g -z --ignore-missing --format=%H%x00%P%x00%ct%x00%gd%x00%gs refs/stash --` | stash details; the loader in a reftable repository | one-shot |
| `RefFormat` | `rev-parse --show-ref-format` | the loader, only when the common dir holds `reftable` | one-shot |
| `Remotes` | `remote` | the left panel | one-shot |
| `TrackingAll`, `Upstreams`, `TrackingOf`, `TrackingBatch` | `for-each-ref` with fixed formats over `refs/heads` (and `refs/remotes`), one branch, or `--` and a list of names. A `TrackingBatch` takes at most `BATCH_REFS` (64) names and `BATCH_BYTES` (8 KiB); the counter fills it with `BATCH_BRANCHES` (25) branches | the ahead and behind counter, at most four at once | one-shot |
| `Objects` | `cat-file --batch` or `cat-file --batch-check`; ids on stdin | object readers (below) | long-lived |
| `Attributes` | `check-attr -z --stdin filter working-tree-encoding text crlf eol ident` (the names asked for); paths on stdin | working-tree diffs; the status read, for files whose filter matters | one-shot |
| `ConversionConfig` | `config -z --includes --get-regexp` with one fixed pattern: every `filter.*` key, `core.autocrlf` and `core.ignorecase` | working-tree reads | one-shot |
| `IgnoreCase` | `config --includes --type=bool --get core.ignorecase` | only when the conversion read leaves it to Git | one-shot |
| `ChangedFiles` | `diff-tree --no-ext-diff --no-textconv --submodule=short --no-relative --ignore-submodules=none -z -r --raw` or `--numstat`, `-M50% -l1000`, then the parent (or `--root --no-commit-id`), the commit, `--` | the details worker: two concurrent runs per selected commit | streamed |
| `Status` | `status --ignore-submodules=dirty --porcelain=v2 -z --branch --no-ahead-behind --untracked-files=normal --ignored=no --find-renames`, filters off | uncommitted changes, refresh | one-shot |
| `IgnoredFolders` | `status --ignore-submodules=dirty --porcelain=v2 -z --untracked-files=normal --ignored=matching --no-renames`, filters off | the watcher's list of ignored folders | one-shot |
| `IndexSizes` | `ls-files --debug -z --` and paths, filters off | the status read: the sizes the index recorded for files that use a filter | one-shot |
| `Untracked` | `ls-files --others --exclude-standard -z -- <folder>/`, filters off | opening an untracked folder in the uncommitted list | one-shot |
| `FileLog` | `-c core.precomposeUnicode=false -c diff.renameLimit=1000 log` with the diff-safe options, `--root --diff-merges=first-parent -z --date=raw --format=... --name-status --no-relative --ignore-submodules=none --follow -M50% -l1000 --end-of-options <id> -- <path>` | file history, earlier commits | streamed |
| `LaterCommits` | the same `log` with `--no-renames --no-follow` and `<start>..<head>` | file history, later commits (one more run per later move, at most 32) | streamed |
| `IsAncestor` | `merge-base --is-ancestor <id> <id>` | file history, before the later commits | one-shot |
| `Blame` | `-c blame.showRoot=false blame --incremental --no-textconv --diff-algorithm=myers --indent-heuristic --no-ignore-revs-file [-M] [-C] [<id>] -- <path>` | the File view; without `<id>` it blames the file on disk with filters off | streamed |

Runs that read working files (and the file-log and blame runs) also add `--literal-pathspecs`, so
a path is never a pattern or pathspec magic. `--` ends the options of `log`, `diff-tree`,
`ls-files` and `for-each-ref` in every Git version; only the file-log runs also use
`--end-of-options` in front of the revision. Every `--format` contains a `%`, so Git never looks
up a `pretty.<name>` alias or reads `format.pretty`. No run asks for a signature (`%G`,
`%(signature)`, `--show-signature`), a patch, `--output`, `--remerge-diff`, `--ext-diff` or
`--textconv`.

### Owners of the object readers

Each `ObjectReader` ([`git/object_reader.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/object_reader.rs))
is owned by one thread, which makes all its requests. The diagram on
[How Git is run](git-process.md#long-lived-and-one-shot-processes) shows the same.

| Owner (thread) | Processes | When they exist |
|---|---|---|
| Details worker, `commit-details` | `--batch` (commit objects) | from the first selected commit until the repository closes |
| Details worker, `file-content` | `--batch-check` and `--batch` | while a diff is open; closed by `release_file` when it closes |
| File history screen, `file-history-sides` | a reader for the trees and blobs of the selected row | while the screen is open |
| File view, `file-view-text` | a reader for the file's text at a commit | while the File side is shown |
| File history screen's own details worker | as the two details rows above, for the Diff side | while the screen is open |
| The diff of an uncommitted file (a background executor job) | a reader of its own for the index or `HEAD` side | for that one diff |
| Blame of the file on disk | a short-lived reader to check the path is a file in `HEAD` | for that check |

### Read sizes, parser caps and process constants

| Constant | Value | Where |
|---|---|---|
| `MINIMUM_GIT_VERSION` | 2.31.0 | [`git/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/mod.rs) |
| `READ_BLOCK` (history) | 256 KiB | `load/` |
| File log and blame read blocks | 64 KiB | `file_log/`, `blame/` |
| `STDERR_KEEP_BYTES` | 16 KiB of stderr kept for the message | `git/stream.rs` |
| `NAME_CAP`, `EMAIL_CAP`, `SUBJECT_CAP` (history) | 1,024, 1,024 and 2,048 bytes | [`load/record.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/record.rs) |
| Blame parser | a line of output 64 KiB, an author 1 KiB, a summary 2 KiB | [`blame/parser.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/blame/parser.rs) |
| File log parser | a path 64 KiB | `file_log/` |
| Changed files (`changes.rs`) | `MAX_FIELD` 1 MiB a field; no cap on the number of files | [`changes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/changes.rs) |
| `REFLOG_CAP`, `LISTING_CAP` (the loader's stash reads) | 16 MiB each | [`load/stashes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/load/stashes.rs) |
| Read whole, no size limit | `Refs`, `Head`, `Remotes`, `Attributes`, the two config reads, `IndexSizes`, `RefFormat`, the stash-details list | `Repository::run` |
| `DRAIN_LIMIT` | 1 MiB read and thrown away from an abandoned reply; above it the reader's process is killed | `git/object_reader.rs` |
| `SHUTDOWN_WAIT` | 200 ms for a dropped reader's processes to leave before they are killed | `git/object_reader.rs` |
| `USER_SILENCE` | 30 s, then the window asks | [`git/silence.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/silence.rs) |
| `REFRESH_SILENCE` | 45 s, then an automatic refresh's run is stopped | `git/silence.rs` |
| `STOPPED_RETRY_AFTER` | 180 s before one retry of a stopped refresh | application crate |
| `STUCK_LIMIT` | 30 s of waiting for a process stuck in the kernel | `git/` |

## Modules

### The core crate: `gitmedussa-core`

The modules below are under [`crates/gitmedussa-core/src/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src).
Each has module documentation at the top of its file, which is the most detailed description of
it.

| Module | What it does | Read more |
|---|---|---|
| `lib.rs`, `version.rs` | Product identity (`PRODUCT_NAME`), the version, re-exports | |
| `oid.rs`, `commit.rs`, `refs.rs`, `graph.rs`, `event.rs`, `error.rs` | Shared types: 20-byte `ObjectId`, borrowed `CommitView`, `GitRef`, `GraphRow` and `Edge`, `LoadEvent`, user-facing `Error` | [Loading the history](loading-history.md) |
| `git/` | The Git engine: finding `git`, the version check, opening a repository, the typed runs, streams, the long-lived object readers, process groups and job objects, the silence watchdog | [How Git is run](git-process.md) |
| `load/` | The history loader: the loader and refs threads, the `git log` record parser, the stash reading | [Loading the history](loading-history.md) |
| `store/` | `CommitTable`, the compact commit store; `CommitBatch`; labels per row; commit search | [Loading the history](loading-history.md) |
| `layout/` | `LaneLayout`, the incremental lane layout, and a checker for its contract | [Graph layout](graph-layout.md) |
| `commit_object.rs`, `changes.rs`, `file_list.rs` | Parsing a commit object; the changed-files run (`diff-tree`); the path and tree listing | [Diffs](diff.md) |
| `details/` | The details worker: commit details, changed files, file contents for diffs, the compute thread, the cache | [Diffs](diff.md) |
| `diff/` | The diff engine: bytes in, diff out (line diff, word marks, the three layouts, limits, binary detection, MD5) | [Diffs](diff.md) |
| `work_tree/` | Working-tree status, safe reads of files on disk, line-ending conversion, attributes, ignored folders, the in-progress operation markers | [Diffs](diff.md), [Watcher](watcher.md) |
| `stash.rs` | The stashes: entries of the `refs/stash` reflog, their helper commits and files | [Loading the history](loading-history.md) |
| `panel/` | The left panel's model: rows, folds, filter, remotes, ahead and behind counts | [Threads and tasks](threads-and-tasks.md) |
| `watch/` | The file watcher: FSEvents on macOS, `ReadDirectoryChangesW` on Windows, path classification, coalescing | [Watcher](watcher.md) |
| `refresh/` | Pure refresh planning: which reads a refresh makes, when one starts, the platform's window rule | [Watcher](watcher.md) |
| `file_log/` | A file's history: two `git log` runs, the parser, a reader thread with a bounded channel | [File history and blame](history-and-blame.md) |
| `blame/` | `git blame --incremental`: the run, the parser, `BlameModel`, file text for the File view | [File history and blame](history-and-blame.md) |
| `fuzzy.rs` | Fuzzy scoring and ranking for the finder, over `nucleo-matcher` | [Interface layer](ui-gpui.md) |
| `settings/` | The settings file: data model, text format, escaping, atomic writes, backups | [Settings and state](settings-and-state.md) |

### The application crate: `gitmedussa`

The modules below are under [`crates/gitmedussa/src/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src).
`main.rs` only calls `gitmedussa::run`; `lib.rs` holds `run` and `launch`, the program's start-up.

| Module | What it does |
|---|---|
| `main_window.rs`, `main_window/` | `MainView`, the root view of the window: tabs, actions and key bindings, the menus, session saving, the slots for the finder, the About card, the file history screen and the right-click menu |
| `page.rs` | `RepositoryPage`: everything of one open repository (one per tab), with its `PageId` |
| `shell/` | The window's frame: tab bar, toolbar, search box, left panel, right panel (commit details, uncommitted changes, stash details), the shared divider, text input, status bar, welcome screen, messages |
| `graph/` | The commit graph view: the loader session, the drain task, row text, geometry and painting, the snake head and stash head, columns, scrollbar, the one-column graph, the automatic refresh wiring |
| `diff/` | The diff view: the document model, rows of the three layouts, the painted body, scrolling, the panels for binary and too-large files |
| `history/` | The file history screen and its File view with the blame gutter |
| `finder/`, `overlay/` | The fuzzy finder and command palette, and the overlay layer that also carries the About card and the right-click menu |
| `session/` | Pure rules for restoring and saving tabs, recents and view choices |
| `refresh/` | The window side of the watcher: the handoff that starts a watcher when a load opens the repository |
| `about.rs`, `logo.rs`, `version.rs` | The About card, the logo painted as paths, the version text |
| `third_party.rs` | Where the installation's third-party notices file is, and opening that one file |
| `title_bar.rs` | Windows only: forces the native title bar dark |
| `window_frame.rs` | Asks the system what its window frame adds, so that the window opens with its content at the size asked for |
| `theme.rs` | Colours |
| `cli.rs`, `bench/` | Command-line parsing and the benchmark modes, which are compiled into the shipped binary and run only with `--bench` |

### The release profile

The release profile in the root `Cargo.toml` trades build time for speed and size:

| Setting | Value | Effect |
|---|---|---|
| `opt-level` | 3 | Full optimisation; speed outranks size in this project |
| `lto` | `"fat"` | Whole-program optimisation across GPUI and the product's crates |
| `codegen-units` | 1 | Lets the optimiser inline across a whole crate |
| `panic` | `"abort"` | No unwinding tables; a panic anywhere, including a background thread, ends the process |
| `strip` | `"symbols"` | Smaller binary |
| `debug` | `false` | No debug information |

The Windows C runtime is linked statically (`.cargo/config.toml`), and CI checks that the
executable imports no Visual C++ runtime.

## Constants and limits

### Loading the history

| Constant | Value | Meaning |
|---|---|---|
| `LoadOptions::first_batch` | 64 rows | sent as soon as it is parsed, so the first screen fills early |
| `LoadOptions::batch` | 4,096 rows | later batches, to keep per-batch overhead low |
| `LoadOptions::stash_wait` | 250 ms | how long, in all, rows after a stash may wait for the refs |
| `PARTIAL_BATCH_AFTER` | 30 ms | a later batch that is not full is sent anyway after this long, so a slow Git still shows progress |
| `COMPARE_BATCH` | 512 rows | the batch of a refresh's comparison load |
| `HOLD_LIMIT` | 1,024 records | the most records held back after a stash while its helpers are awaited |
| Commit-graph hint | 10,000 commits | the hint shows for a repository at least this large without a commit-graph file |

The fields of a `CommitBatch` ([`store/batch.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/batch.rs)):

| Field | Holds |
|---|---|
| `ids: Vec<ObjectId>` | one 20-byte id per commit |
| `rows: Vec<Row>` | one 24-byte record per commit: `time: i64`, `subject_start: u32`, `parent_start: u32`, `author: u32`, `utc_offset_minutes: i16` |
| `parents: Vec<ObjectId>` | every parent id of the batch, one shared array (a commit with one parent costs 20 bytes here) |
| `subjects: String` | every subject of the batch, one text buffer |
| `author_base`, `author_text`, `author_starts` | the author name and email pairs new since the batch before; authors are numbered once per load |

Commit search ([`store/search.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/store/search.rs)):
each step looks at up to `STEP_ROWS` (512) rows and about `SLICE_BYTES` (32 KiB) of text, and the
view spends one slice of about `SLICE` (500 µs) per frame while the search is behind.

### Commit details and diffs

| Constant | Value | Meaning |
|---|---|---|
| `CACHE_MAX_ENTRIES` | 8 | answers (commit object and changed-file list) kept by a details worker |
| `CACHE_MAX_BYTES` | 2 MiB | for all cached answers together; an answer over half of it (1 MiB) is not kept |
| `STALLED_READ_AFTER` | 100 ms | a commit read in flight is cancelled only after `cat-file` has been answering it this long |
| Rename detection | `-M50% -l1000` | 50 % similarity, a rename limit of 1,000 |
| `DEFAULT_MAX_LINES` | 20,000 lines, both sides together | the "too large" panel, with "Load anyway" |
| `DEFAULT_MAX_BYTES` | 5 MiB, both sides together | the "too large" panel, with "Load anyway" |
| `MAX_FORCED_LINES` | 500,000 lines, both sides together | refused even when forced |
| `HISTOGRAM_MAX_LINES` | 100,000 lines, both sides together | Myers above it, histogram below |
| `MAX_SIDE_BYTES` | 1 GiB, one side | refused even when forced (line starts are stored as `u32`) |
| `BINARY_SNIFF_LEN` | 8,000 bytes | a NUL byte in these makes a file binary |
| `DEFAULT_CONTEXT_LINES` | 3 | lines of context around a change |
| `MAX_PAIRING_BLOCK_LINES` | 64 lines a side | the largest change block whose lines are paired for word marks |
| `PAIRING_WINDOW` | 16 lines | how far apart two paired lines may be |
| `MIN_PAIR_SIMILARITY_PERMILLE` | 400 | a pair must be at least 40 % similar |
| `MAX_WORD_LINE_BYTES` | 4,096 bytes | longer lines get no word marks |
| `MAX_WORD_TOKENS` | 1,024 tokens | lines with more get no word marks |
| MD5 chunk | 64 KiB | `md5_of_reader` streams a binary file in chunks |

The Diff view ([`crates/gitmedussa/src/diff/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/diff)):

| Constant | Value | Meaning |
|---|---|---|
| `LINE_H` | 20 pixels | height of a line |
| `HEADER_H` | 34 pixels | height of a hunk header |
| `HUNK_GAP` | 14 pixels | space above every header after the first |
| `MAX_LINE_BYTES` | 4,096 bytes | a displayed line is cut here, with a marker |
| `TAB_WIDTH` | 4 | columns a tab expands to |
| `CACHE_SLACK` | 64 | each of the four caches keeps at most twice the entries the last frame used, plus this |
| `FOREGROUND_BUILD_LINES` | 40,000 lines | split and inline layouts above this are built on the background executor |
| `FOREGROUND_BUILD_HUNKS` | 2,000 hunks | as above, counted in hunks |
| `DROP_OFF_THREAD_BYTES` | 1 MiB | a replaced diff text this large or larger is freed on the background executor |

### Ahead and behind counts

| Constant | Value | Where |
|---|---|---|
| `BATCH_BRANCHES` | 25 branches a counting run | [`panel/tracking.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/panel/tracking.rs) |
| `BATCH_PROCESSES` | 4 counting runs at once | `panel/tracking.rs` |
| `BATCH_REFS`, `BATCH_BYTES` | at most 64 names and 8 KiB on one run's command line | [`git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs) |
| Budget | 3 s for a batched count | `panel/tracking/batch.rs` |
| Cache | 4,096 pairs | `panel/tracking/cache.rs` |

### File history and blame

| Constant | Value | Meaning |
|---|---|---|
| `IN_FLIGHT` | 4 blocks of 64 KiB | the bounded channel of the `file-log-reader` thread |
| `FILE_LOG_BATCH` | 512 entries | the largest `FileLogBatch` |
| `BATCH_PAUSE` | 30 ms | the least time between two batches after the first |
| `MAX_MOVES` | 32 | later moves of a file that are followed |
| `SELECTION_SETTLE` | 200 ms | wait before a blame started by a selection |
| `REFRESH_SETTLE` | 1,000 ms | wait before a blame started by the automatic refresh |
| Blame gutter width | 248 pixels by default | a divider |
| History list width | 304 pixels by default | a divider |

### The graph

| Constant | Value | Meaning |
|---|---|---|
| `ROW_H` | 34 logical pixels | row height |
| `LANE_W` | 30 | lane width |
| `PAD` | 6 | padding before the first lane |
| `LINE_W` | 2 | line thickness |
| `NODE` | 26 | the commit's initials disc |
| `DOT`, `DOT_RING` | 10, 2.5 | the merge dot and its ring |
| `ELBOW` | 8 | radius of a line's bend |
| `GRAPH_MIN`, `GRAPH_AUTO_MAX`, `GRAPH_MAX` | 72, 360, 720 | the graph column: least width, widest automatic width, widest dragged width (more, for a history whose lanes need it, see `graph_max`) |
| `DEFAULT_CHECKPOINT_INTERVAL` | 256 rows | a layout checkpoint every this many rows |
| `LANE_COLORS` | 8 | colour indices of the rotation |
| `MAX_LANE` | `u16::MAX - 1` | the highest lane; extra lines fold into it |
| `CACHE_ROWS` | 512 rows | row texts the graph keeps ([`graph/rowtext.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/rowtext.rs)) |

The layout's own benchmark (`tests/layout_bench.rs`, release build, Apple M1 Pro, 2026-12-04; a seeded 100,000-commit history with about 400 branches alive; component figures, not the official benchmark; the source's KB are binary kilobytes):

| Measure | Value |
|---|---|
| `push_commit`, all 100,000 commits | 4.8 ms (48 ns each) |
| `fill_window`, 60 rows anywhere, mean (worst of 3,000) | 24 µs (43 to 92 µs) |
| `fill_window`, next page while scrolling | 21 µs |
| Encoded rows | 288 KiB (2.95 bytes a row) |
| Persistent memory, rows plus checkpoints | 701 KiB |
| Widest row against most lines open | 418 against 417 lanes |
| A naive layout that never reuses a lane | 7,770 lanes wide |

The same module documentation gives, on the project's benchmark repository, 85 lanes at the widest
row, 2.2 bytes a row, 310 KiB of layout and 6.5 µs for a 60-row window; and on one real repository
of 41,000 commits, a widest row of 15 lanes for 14 lines open, at 1.35 bytes a row.

### Watcher and refresh

| Constant | Value | Meaning |
|---|---|---|
| `QUIET` | 200 ms | a signal goes once nothing has changed for this long |
| `MAX_WAIT` | 5 s | the longest a burst that never pauses is held |
| `FSEVENTS_LATENCY` | 50 ms | the latency given to FSEvents |
| `STREAM_BUDGET` | 256 streams | the most FSEvents streams per process, half the measured limit of 512 |
| `MAX_DIRS` | 3 | the most folders one Windows watcher watches |
| `BUFFER_BYTES` | 64 KiB | the change buffer of each Windows directory handle |
| `STOPPED_RETRY_AFTER` | 180 s | the retry after an automatic refresh stopped for silence |

The watcher on each system ([`watch/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/watch)):

| System | Mechanism | Threads | Notes |
|---|---|---|---|
| macOS | One FSEvents stream for all the folders, with file-level events (`kFSEventStreamCreateFlagFileEvents`), a latency of `FSEVENTS_LATENCY` (50 ms) | none of gitMedussa's own: the callback and the timer run on a serial dispatch queue | No `WatchRoot` flag (it would hold a file descriptor for every ancestor folder) and no `NoDefer`. At most 256 streams per process (`STREAM_BUDGET`, half the measured limit of 512); a start beyond it fails clearly with `TooManyWatches`. A folder on a network volume is refused (`NotLocal`) |
| Windows | `ReadDirectoryChangesW` with overlapped I/O, one directory handle per watched folder (one for an ordinary repository), a 64 KiB buffer each (`BUFFER_BYTES`), at most `MAX_DIRS` (3) | one thread, `gitmedussa-watch`, 256 KiB stack | A buffer overflow becomes a rescan. A UNC path or a mapped network drive is refused (`NotLocal`). Folders are read in turn (`turns.rs`), because `WaitForMultipleObjects` reports only the lowest signalled handle and a busy folder would starve the others |
| Other systems | none | | `CannotWatch::Unsupported` |

### Settings

| Constant | Value | Meaning |
|---|---|---|
| `MAX_FILE_BYTES` | 1 MiB | a larger settings file is moved aside |
| `MAX_SAVED_TABS` | 100 | tabs kept |
| `MAX_RECENTS` | 10 | recent repositories kept |
| `MAX_FOLDS_PER_REPO` | 200 | fold choices kept per repository |
| `MAX_WIDTH` | 4,096 | the largest saved size |
| `MAX_BACKUPS` | 5 | `settings.txt.unreadable-<UTC time>` backups kept |
| `HELD_OPEN_RETRIES` | 3, 20 ms apart | retries of a read or rename that another program blocks for a moment |
| `SAVE_PAUSE` | 400 ms | the pause that gathers a burst of save requests into one write |

What asks for a settings save ([`main_window/session.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/main_window/session.rs)):

| Event | Source |
|---|---|
| A tab opened, closed, moved or shown | `tab_event` in `main_window/session.rs`, `main_window/tabs.rs` |
| The window activated or deactivated | `observe_window_activation` |
| A divider's size or a panel's collapsed state became final | `Sizes` emits `Settled` on the end of a drag, a reset (double-click) or a collapse change, never while a drag moves |
| A graph column width became final | the graph emits `ColumnsSettled` at the end of a drag or a reset |
| A diff choice (layout, word diff, ignore whitespace, whole file) | `DiffEvent` in `main_window.rs` |
| A file history choice | `HistoryEvent::ChoicesChanged` |

### The window

| Item | Value |
|---|---|
| Window | 1280 by 800 points when opened, at least 1000 by 600 |
| Default side panel widths | left 210, right 330 |
| Wide graph layout | when the centre with both side panels open would be at least 734 pixels |
| Icon cache | two generations of 128 shapes (`GENERATION` 128, `BOUND` 256), about 600 KB at worst ([`shell/left_panel/icons.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/shell/left_panel/icons.rs)) |

The seven `uniform_list`s: the graph, the one-column graph, the file history list, the commit
details' file list, the left panel, the stash details' file list and the uncommitted changes list.

The fourteen files that use `canvas`: the graph's edges and its lanes, the snake head, its tail
and the stash head, the graph and diff scrollbars, the diff body and the Diff view, the File
view's body, the logo, the history icon, the commit-details glyph and the text input.

| Key context | Where | Examples of its keys |
|---|---|---|
| `MainWindow` | the root | open, close tab, next and previous tab, tabs 1 to 9, the two panels, search, refresh, finder, quit (macOS) |
| `GraphView` | the graph | Up, Down, Escape |
| `DiffView` | the Diff view | Escape, Up, Down, Page Up and Down, Home, End |
| `FileHistory`, `FileView` | the file history screen | moving in the list and the file |
| `Finder` | the finder | Page Up and Down |
| `Overlay`, `ContextMenu` | overlays and the right-click menu | Escape, moving and choosing |
| `TextInput` | every text box | editing, selection, clipboard |

## Limits and open questions

- The tables were read from the code on main at 0.5.1 and are not generated from it, so a change in
  the code can leave them behind.
- A figure in these tables is a constant chosen in the code unless its row names a measurement.
  Measured figures come from one machine and synthetic repositories; Windows behaviour is read from
  the code and exercised by CI only.

## Glossary

The terms are the ones these pages use. Each is also explained where it first appears.

| Term | Meaning |
|---|---|
| benchmark, official run | The project's speed and memory measurement, run on the reference machine at the end of each iteration and fix round. Three of its figures are gates. See [Performance](../performance/overview.md) |
| checkpoint | A small copy of the lane layout's state (one colour byte per lane and two counters) kept every 256 rows, so any window of rows can be laid out by replaying at most 255 rows |
| drawable | One of the GPU surfaces a macOS window draws into and shows. A GPUI window holds two or three; each is about 16.6 MB at the benchmark's window size |
| entity | A piece of GPUI state owned by the application and reached through a handle; a view is an entity that draws |
| footprint | The memory that counts against a process on macOS, as `/usr/bin/footprint` reports it, including the window's GPU surfaces |
| gate | A pass-or-fail limit every iteration must meet: first rows under 350 ms, idle memory under 120 MB, memory growth under 10 % over five minutes of scrolling. See [Gates](../performance/gates.md) |
| generation | A number a worker or view bumps on every new request. A reply carries the number of its request, and a reply with an older number is dropped |
| GPUI | The GPU-drawn interface library of the Zed editor, on which gitMedussa's interface is built. See [Interface layer (GPUI)](ui-gpui.md) |
| hub | The watcher's shared state: the pending change classes and at most one timer, between the system's callback and the main thread |
| IOSurface | The macOS kind of memory that holds a window's drawables |
| iteration, fix round | A planned stretch of work that ends in a version (iteration 5 is 0.5.0); a fix round is a shorter one after it (0.5.1). See the [roadmap](../project/roadmap.md) |
| lane | A vertical track of the commit graph in which a line runs |
| maintainer | The project's owner and lead, who makes its decisions |
| quad | A filled rectangle, optionally with rounded corners and a border, that GPUI paints as one primitive |
| reference machine | The MacBook Pro with an Apple M1 Pro (16 GB, macOS 27.2.1) on which every official benchmark runs |
| reftable | Git's newer storage format for refs, which keeps them in binary tables and has no reflog file per ref |
| settle | A short wait after the last of a burst of events before work starts, so a burst starts one run, not many |
| sink | The closure a core worker calls with each result; the application's sinks send it on a channel |
| snake head | The mark of the uncommitted-changes row in the graph: the head of the logo's snake, in the lane's colour |
| stash head | The mark of a stash row: the snake head's outline only |
| tail | The banded line from the snake head down to the `HEAD` commit |
| typed run | One entry of the closed list of Git commands the engine can start (the `Run` and `OutsideRun` enums). A caller picks a run and passes typed values; it cannot build a command line |
| warm start | A launch where the program and the repository are already in the system's file cache, because a launch just before was thrown away. The gates measure warm starts only |
