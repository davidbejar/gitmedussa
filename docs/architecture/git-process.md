# How Git is run

gitMedussa has no Git library inside: every Git operation is a run of the `git` program installed on the computer. This page explains, for an engineer, how that program is found, how each run is built, which processes live long and which are one-shot, how output is streamed and parsed, how a repository's own configuration is kept from starting programs, and how runs are stopped and cleaned up.

## The rules in one paragraph

All Git work goes through one module, [`crates/gitmedussa-core/src/git/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/git). Only [`git/run/command.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command.rs) calls `Command::new`, and only the typed runs of [`git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs) can build a command. A typed run is a variant of a closed enum (`Run`, and `OutsideRun` for the two runs that happen before a repository is open). A caller passes typed values only: object ids, a checked ref name (`RefName`), paths, numbers and closed enums. There is no public builder, no option string, no format string and no environment variable a caller can add. A test, [`git/run/pinning.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/pinning.rs), fixes the exact command line, environment, starting folder and stdin of every run, so adding a run or changing one option fails until the table is updated and reviewed. In 0.5.1 none of the runs writes to a repository.

<!-- decision: Git engine (Decided table) -->
<!-- decision: Which Git (Decided table) -->
Using the installed Git rather than a library or a bundled copy is a recorded decision; see the [decision records](../decisions/index.md).

```mermaid
flowchart LR
    caller["Caller: loader, worker, panel"]
    typed["Typed run: Run or OutsideRun"]
    build["GitCommand: program, global options, environment"]
    spawn["Process: own group or job object"]
    out["GitStream: stdout read in blocks"]
    err["git-stderr thread: keeps 16 KiB"]
    inp["git-input thread: writes stdin"]
    watch["git-silence: watchdog"]
    caller --> typed --> build --> spawn
    spawn --> out --> caller
    spawn --> err
    inp --> spawn
    watch -. "asks or stops" .-> spawn
```

## Finding Git and checking its version

`find_git` in [`git/locate.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/locate.rs) returns an absolute path. It is found once per `Git` value and reused for every run of that value; each worker that opens the repository makes its own. There is no `PATH` search per run.

1. The first runnable `git` in the **absolute** folders of `PATH`. Relative and empty entries are skipped, so a `git` in the current folder or inside a repository is never picked. "Runnable" means a regular file and, on macOS, an execute bit.
2. On Windows only, if none: `Git\cmd\git.exe` under `%ProgramW6432%`, `%ProgramFiles%`, `%ProgramFiles(x86)%` and `%LOCALAPPDATA%\Programs` (a per-user install).
3. Otherwise `Error::GitNotFound`.

According to a comment in the code, a Mac app started from the Finder gets the short system `PATH` (`/usr/bin:/bin:/usr/sbin:/sbin`), so it runs Apple's `/usr/bin/git`, not a Homebrew one. The function takes an explicit path as a parameter, but 0.5.1 has no setting for it and always passes none.

`Git::start` then runs `git --version` and compares it with `MINIMUM_GIT_VERSION`, 2.31.0 ([`git/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/mod.rs)). The hard floor is `git rev-parse --path-format=absolute`, which the open step needs and which arrived in Git 2.31.0. Apple's stand-in `git` on a Mac without the command line tools is reported as Git not found. An older Git is refused with "Git X is installed, but gitMedussa needs Git 2.31.0 or newer". The crate guide, [`crates/README.md`](https://github.com/davidbejar/gitmedussa/blob/main/crates/README.md), gives this check as about 10 ms on a Mac and 35 to 45 ms on Windows, undated and with no machine named.

<!-- decision: Decided: minimum Git version 2.31.0 -->
The minimum version and its evidence are a recorded decision; see the [decision records](../decisions/index.md).

## Opening a repository, and pinning it

`Git::open` turns a folder into a `Repository` with one run of `git rev-parse`, started in that folder:

```text
git rev-parse --path-format=absolute --git-dir --git-common-dir --is-bare-repository
    --show-object-format --git-path objects/info --show-toplevel
```

The answers are the git dir, the common dir (for linked worktrees), whether the repository is bare, the object format (a SHA-256 repository is refused as unsupported), where the commit-graph file would be, and the top of the work tree (`--show-toplevel` is last because it fails when there is no work tree, after the others are printed). This run uses Git's own discovery with its ownership check active, so a repository owned by another user is refused here (`Error::DubiousOwnership`, with the path to add to `safe.directory`).

Every later run in that repository passes `--git-dir=<git dir>` and, when there is a work tree, `--work-tree=<work tree>`, starting in the work tree (or the git dir when that folder is missing). Without a work tree it sets `GIT_IMPLICIT_WORK_TREE=0`. Git never discovers the repository again, so a repository's own `core.worktree` cannot redirect later runs to another repository's history. With an explicit git dir Git skips `safe.directory`; that is acceptable only because a `Repository` can be built no other way than through the open run, which does check it.

## What every run gets

A `GitCommand` ([`git/run/command.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command.rs)) always has:

- **The absolute program path** found at start-up.
- **Stdin from nothing**, so `git` can never wait for input, except for the runs whose input the engine writes itself (the object readers, `check-attr` with its path list, and a history with stash starts).
- **These global options**, before the run's own arguments. Command-line `-c` settings beat the system, user and repository config, so a repository cannot turn them back on:

| Option | Why |
|---|---|
| `--no-pager` | Never start a pager (`core.pager`, `pager.<cmd>`, `GIT_PAGER`, `PAGER`) |
| `-c core.quotePath=false` | Non-ASCII paths come out as they are |
| `-c color.ui=false` and `color.diff`, `color.branch`, `color.status`, `color.grep`, `color.showBranch` `=false` | No colour codes, even when the config says `always` (`color.ui` is only the default of the families) |
| `-c log.showSignature=false` | `git log` does not verify signatures, which would start `gpg.program` |
| `-c log.mailmap=false` | Names come out as recorded |
| `-c i18n.logOutputEncoding=UTF-8` | Messages always come out as UTF-8 |
| `-c core.fsmonitor=` | No file-system monitor hook or daemon when the index is read (empty, not `false`: before Git 2.36 the value is a hook path) |
| `-c protocol.allow=never` | No transport by default |

- **A cleaned environment.** The process environment is inherited, minus every variable whose name starts with `GIT_` (in any case) and `LANGUAGE`, `PAGER`, `EDITOR`, `VISUAL` and `SSH_ASKPASS`. Then the engine sets:

| Variable | Why |
|---|---|
| `GIT_TERMINAL_PROMPT=0` | Never ask for a user name or password |
| `GIT_OPTIONAL_LOCKS=0` | Read commands do not take locks to refresh the index in passing (which would also run a `post-index-change` hook) |
| `GIT_NO_LAZY_FETCH=1` | A partial clone does not fetch missing objects (Git 2.45 and newer) |
| `GIT_ALLOW_PROTOCOL=none` | No transport is allowed; unlike `protocol.allow`, this overrides a repository's own `protocol.<name>.allow`, so even an older Git cannot fetch lazily |
| `LC_ALL=C` | Git's messages are in English, so errors can be recognised |

- **Per-run variables**, fixed by the run: `GIT_IMPLICIT_WORK_TREE=0` without a work tree, `GIT_FLUSH=0` for the history (Git writes in blocks instead of flushing per commit), and, for runs that read working files, `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_n` and `GIT_CONFIG_VALUE_n` overrides that switch off every filter driver the config names (see below).
- **Its own process group** on macOS (`process_group(0)`), or, on Windows, a new job object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, plus `CREATE_NO_WINDOW` so no console flashes ([`git/tree.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/tree.rs)). Git for Windows' `cmd\git.exe` is a wrapper that starts the real `git.exe`, so killing only the wrapper would leave the real one running.

Inherited on purpose: `HOME`, `XDG_CONFIG_HOME`, `USERPROFILE`, `APPDATA`, `PATH`, the temporary folder, proxy variables. The user's own system and global config still apply, so gitMedussa shows the repository as the user's Git sees it. Because every `GIT_*` variable goes, a user's `GIT_CONFIG_GLOBAL` redirection is ignored.

## Every Git invocation

The table lists each typed run with its arguments after the global options and the repository pinning, the code that starts it, and how long the process lives. "Streamed" means stdout is read while Git still writes; "one-shot" means the whole output is read and the process ends; "long-lived" means the process stays and answers many requests over its stdin.

| Run | Arguments (after the global options) | Started by | Lifetime |
|---|---|---|---|
| `Version` | `--version` | `Git::start`: once per load, and once for each other worker that opens the repository (details worker, left panel, uncommitted-changes port, file history, File view) | one-shot |
| `Open` | `rev-parse --path-format=absolute ...` (above) | `Git::open`: as for `Version` | one-shot |
| `History` | `log --no-ext-diff --no-textconv --submodule=short --date-order --date=raw -z --format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s --branches --remotes --tags [--ignore-missing --stdin] [HEAD] --`, with `GIT_FLUSH=0`; stash ids on stdin | the loader thread, once per load and per history refresh | streamed |
| `Refs` | `for-each-ref --format=%(refname)%00%(objecttype)%00%(objectname)%00%(*objecttype)%00%(*objectname)%00%(HEAD) refs/heads refs/remotes refs/tags` | the refs thread beside each load; refresh catch-ups | one-shot |
| `Head` | `rev-parse --verify --quiet HEAD^{commit}` | only for a detached `HEAD`; blame on disk | one-shot |
| `Stashes` | `log --no-ext-diff --no-textconv --submodule=short -g -z --ignore-missing --format=%H%x00%P%x00%ct%x00%gd%x00%gs refs/stash --` | stash details; the loader in a reftable repository | one-shot |
| `RefFormat` | `rev-parse --show-ref-format` | the loader, only when the common dir holds `reftable` | one-shot |
| `Remotes` | `remote` | the left panel | one-shot |
| `TrackingAll`, `Upstreams`, `TrackingOf`, `TrackingBatch` | `for-each-ref` with fixed formats over `refs/heads` (and `refs/remotes`), one branch, or `--` and up to 64 names (8 KiB) | the ahead and behind counter, at most four at once | one-shot |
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

Runs that read working files (and the file-log and blame runs) also add `--literal-pathspecs`, so a path is never a pattern or pathspec magic. `--` ends the options of `log`, `diff-tree`, `ls-files` and `for-each-ref` in every Git version; only the file-log runs also use `--end-of-options` in front of the revision. Every `--format` contains a `%`, so Git never looks up a `pretty.<name>` alias or reads `format.pretty`. No run asks for a signature (`%G`, `%(signature)`, `--show-signature`), a patch, `--output`, `--remerge-diff`, `--ext-diff` or `--textconv`.

## Long-lived and one-shot processes

Starting `git` cost about 9 ms on macOS and 34 to 46 ms on Windows in the project's early probe, measured on GitHub-hosted machines (not on the benchmark Mac), while an open `git cat-file --batch` answers a request in about 0.01 to 0.07 ms. So object contents (commit objects, blobs, trees) go through long-lived readers, and everything else is a run of its own.

<!-- decision: Git read path (Decided table) -->
<!-- decision: Long-lived `git` process (Decided table) -->
The decision records describe this as "a long-lived `git` process" for reads; see the [decision records](../decisions/index.md). As built in 0.5.1 the picture is more precise:

- **Only `cat-file` is long-lived.** The history is one streamed `git log` per load; changed files, status, refs, ahead and behind counts and blame are separate runs.
- **An object reader is a pair of processes, both lazy.** `ObjectReader` ([`git/object_reader.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/object_reader.rs)) starts `cat-file --batch` for contents and `cat-file --batch-check` for kind and size, each on the first request that needs it, never when the reader is made. (`--batch-command`, which could serve both, exists only from Git 2.36.)
- **Several owners.** Each reader is owned by one thread, which makes all its requests:

| Owner (thread) | Processes | When they exist |
|---|---|---|
| Details worker, `commit-details` | `--batch` (commit objects) | from the first selected commit until the repository closes |
| Details worker, `file-content` | `--batch-check` and `--batch` | while a diff is open; closed by `release_file` when it closes |
| File history screen, `file-history-sides` | a reader for the trees and blobs of the selected row | while the screen is open |
| File view, `file-view-text` | a reader for the file's text at a commit | while the File side is shown |
| File history screen's own details worker | as the two details rows above, for the Diff side | while the screen is open |
| The diff of an uncommitted file (a background executor job) | a reader of its own for the index or `HEAD` side | for that one diff |
| Blame of the file on disk | a short-lived reader to check the path is a file in `HEAD` | for that check |

So the number of `cat-file` processes is not fixed; it follows what is open. Background tabs keep their own workers. The official 0.5.1 benchmark counted the `git` children of the process while it opened and closed diffs: 1 before any diff (a commit had been selected, so the details reader was running), 3 with a diff open, 1 again after closing. These are measured results for that scenario, not a limit the code enforces.

A request blocks its thread until `git` answers. Replies are framed by length (a header line with the size, then exactly that many bytes), so any content is safe. If a reply is abandoned, up to `DRAIN_LIMIT` (1 MiB) is read and thrown away to keep the process in step; above that the process is killed and a fresh one starts on the next request. A reader that is dropped closes stdin and waits up to `SHUTDOWN_WAIT` (200 ms) for both processes to leave, then kills them. On failure (a process dies, is killed, or says something that is not a reply), the request fails with an error naming the command, and the next request starts a new process.

## Streaming and parsing

A streamed run returns a `GitStream` ([`git/stream.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/stream.rs)): an `io::Read` over stdout, read on the caller's own thread. The callers read in large blocks: the history loader in blocks of 256 KiB (`READ_BLOCK`), the file log and blame in blocks of 64 KiB. stderr is drained by a small `git-stderr` thread (64 KiB stack) that keeps the first 16 KiB for the error message and throws the rest away, so a chatty `git` neither blocks nor fills memory. Input for stdin is written by a `git-input` thread, so a full output pipe can never stall the writer.

Every output format is chosen so that its boundaries are certain. The history uses `-z` and six NUL-terminated fields; no field can contain a NUL, so tabs, control bytes and invalid UTF-8 in a commit cannot break the parse. Parsers are bounded: names and emails are cut at 1 KiB and subjects at 2 KiB in the history; blame lines at 64 KiB, authors at 1 KiB and summaries at 2 KiB; file-log paths at 64 KiB. There is no general cap on the size of Git's output. The one-shot runs are read whole into memory with no size limit (`Repository::run` reads to the end): `Refs`, `Head`, `Remotes`, `Attributes`, the two config reads, `IndexSizes`, `RefFormat` and the stash-details list. The loader's own stash reads are capped: the reflog file at `REFLOG_CAP` and the `log -g` list at `LISTING_CAP`, 16 MiB each. The changed-file list of a commit is streamed but has no cap on the number of files it holds. On an ordinary repository these outputs are small; a repository built to make them huge would cost memory.

`GitStream::finish()` reaps the process and reports its exit: a non-zero exit becomes `Error::GitFailed` with an excerpt of stderr. Dropping a stream before its end kills `git` and everything it started, then reaps it. `GitStream::canceller()` gives a `GitCancel` that kills the run from any thread, so a read blocked on another thread returns end of file.

## Keeping a repository's configuration from starting programs

A repository someone else made can name programs in its config. The engine's answer, vector by vector (the full analysis is in the threat model of the [security pages](../security/threat-model.md)):

| A repository could name | What stops it |
|---|---|
| A pager | `--no-pager`; `PAGER` and `GIT_*` removed; stdout is a pipe |
| An external diff (`diff.external`, `diff.<driver>.command`) | `--no-ext-diff` on every `log` and `diff-tree`; no `git diff` run exists |
| A textconv filter | `--no-textconv` on `log`, `diff-tree` and `blame` |
| Clean, smudge or process filters (Git LFS, for example) | For `status`, `ls-files` and blame on disk, every driver named in the config gets `clean`, `smudge` and `process` emptied and `required=false` through `GIT_CONFIG_COUNT`, plus `core.useBuiltinFSMonitor=false` |
| An fsmonitor hook | `-c core.fsmonitor=` |
| Hooks | No run writes; `GIT_OPTIONAL_LOCKS=0` stops index refreshes |
| Signature programs (`gpg.program` and its SSH and X.509 forms) | `log.showSignature=false`; no signature placeholders |
| A merge driver | No `--remerge-diff`, no merge |
| `core.sshCommand`, `remote.<name>.uploadpack`, remote helpers | `protocol.allow=never`, `GIT_ALLOW_PROTOCOL=none`, `GIT_NO_LAZY_FETCH=1`; no fetch command |
| Credential helpers, askpass, editors | No run reaches a transport or an editor; `GIT_TERMINAL_PROMPT=0`; `GIT_ASKPASS`, `SSH_ASKPASS`, `EDITOR`, `VISUAL` removed |
| `pretty.<name>` aliases | Every format contains `%` |
| `blame.ignoreRevsFile`, `diff.algorithm`, `diff.renames`, `diff.renameLimit`, `log.follow` and similar | Overridden on the command line for the runs that read them |

The test [`git/run/hostile.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/hostile.rs) arms a repository with trap programs and hostile names, runs every typed run against it, and asserts that no trap fires and nothing in the folder changes, byte for byte. For some vectors the same test first shows that plain Git does fire the trap (the external diff, textconv, the clean and process filters, fsmonitor and the signature program); for others (the merge driver, SSH and upload-pack commands, the pager, `pretty` aliases) no run could reach the setting, so the test only shows that nothing started. [`tests/work_tree_traps.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/tests/work_tree_traps.rs) does the same for the working-tree reads, with every filter, hook and fsmonitor armed and plain Git shown to fire each of them first. What the engine does not guarantee is written at the end of the `run.rs` module documentation: Git still reads the files a config names (includes, attributes and exclude files, replace refs), alternates make Git read objects from another folder, a folder above the opened one that `core.worktree` names and that holds its own `.git` naming this git dir is read as a work tree, and a filter driver added to the config between the config read and a working-tree run is not switched off.

<!-- decision: PROPOSAL, for the maintainer: threat model for reading a repository -->
The threat model for reading a repository is a proposal the maintainer has not yet confirmed; see the [decision records](../decisions/index.md).

## When Git does not answer

The silence watchdog ([`git/silence.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/silence.rs)) watches every run with one thread for the whole process, `git-silence` (64 KiB stack), started by the first watched run. A run is *silent* while its reader is blocked waiting for output and nothing has come for a whole period; a stream that keeps producing rows never trips it, and a long-lived `cat-file` between two requests is not silent.

| Who started the run (`RunOrigin`) | After | What happens |
|---|---|---|
| The user (opening, a manual refresh, a selection) | `USER_SILENCE`, 30 s | The window asks "Git is not answering. Keep waiting or stop?"; nothing is stopped without a click. One question covers every silent run |
| The automatic refresh | `REFRESH_SILENCE`, 45 s | The run is stopped by itself with `Error::GitStopped`, and a note appears in the status bar. The refresh is retried once after `STOPPED_RETRY_AFTER`, 180 s |

The watchdog costs two atomic stores, two atomic loads and a clock read per blocked read, about 100 bytes per live run, and no wake-ups at all when no run is blocked. Stopping kills the process group (`SIGKILL`) or terminates the job object, neither of which can be ignored. A process stuck in the kernel (an unreachable network share) is waited for with growing pauses, up to four looks a second, and given up after 30 s (`STUCK_LIMIT`); it is then left to the system.

## Errors the user sees

The engine's `Error` ([`error.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/error.rs)) carries what the user must be told, in plain English: Git not found, Git too old, not a repository, a repository owned by another user (with the `safe.directory` path), an unsupported (SHA-256) repository, Git failed (exit code and a stderr excerpt), Git could not be run, unreadable output, and Git stopped for silence. A failure in the middle of a history stream keeps the rows already sent. Cancelling is not an error: a load or run the program stopped itself sends no failure.

## Process cleanup

A run is stopped in every way the program can leave it:

- **Dropping** a stream, a reader, a `LoadHandle`, a `FileLogRun` or a `BlameRun` kills its processes and reaps them.
- **Closing a tab** stops the load, the refresh and its watcher, the details worker, the working-tree port and the left panel's Git work at once, even while a view still holds the page.
- **Killing** reaches the whole group or job, so a helper Git started (the real `git.exe` behind the Windows wrapper, a lazy fetch of an old partial clone) goes too.
- **On Windows, if gitMedussa itself ends**, its job handles close and the system kills what is left in each job (kill-on-close). The release build aborts on a panic, so no destructor runs in that case.

What is left out, as the code documents it: a process that leaves its group on purpose (`setsid`) or, on Windows, is started by the wrapper in the microseconds before the job assignment, escapes the kill. Git does neither.
