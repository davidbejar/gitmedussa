# How Git is run

gitMedussa has no Git library inside: every Git operation is a run of the `git` program installed
on the computer. The engine can start only a closed list of commands, each with fixed options and
a cleaned environment, so neither a caller nor a repository's configuration can make Git start
another program. Most runs are short or streamed processes; only `cat-file` stays alive, to answer
single-object reads quickly.

This page explains that model for an engineer: how Git is found and a repository pinned, why some
processes live long, what is never run, what the engine does not guarantee, and how runs are
stopped. The full tables (every invocation, every option and variable, every constant) are in the
[reference](reference.md#git-runs).

<!-- decision: Git engine (Decided table) -->
<!-- decision: Which Git (Decided table) -->
Using the installed Git rather than a library or a bundled copy is a recorded decision; see the [decision records](../decisions/index.md).

## Typed runs

All Git work goes through one module,
[`crates/gitmedussa-core/src/git/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/git).
Only [`git/run/command.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/command.rs)
calls `Command::new`.

Callers cannot build a command line. They choose a *typed run*: one entry of a closed list in
[`git/run.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run.rs)
(the `Run` enum, and `OutsideRun` for the two runs made before a repository is open). They pass
typed values only: object ids, a checked ref name (`RefName`), paths, numbers and closed enums.
There is no public builder, no option string, no format string and no environment variable a
caller can add.

A test, [`git/run/pinning.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/run/pinning.rs),
fixes the exact command line, environment, starting folder and stdin of every run. Adding a run or
changing one option fails that test until its table is updated and reviewed. In 0.5.1 no run
writes to a repository.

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

Every run gets the same frame: the absolute path of `git`, stdin from nothing unless the engine
writes the input itself, a set of global `-c` options that switch off pagers, colours, signatures,
the file-system monitor and every transport, and an environment with every `GIT_*` variable
removed and a few safe ones set. The two tables are in the
[reference](reference.md#what-every-run-gets).

## Finding Git and checking its version

`find_git` in [`git/locate.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/locate.rs)
returns an absolute path. It is found once per `Git` value and reused for every run of that value;
each worker that opens the repository makes its own. There is no `PATH` search per run.

1. The first runnable `git` in the **absolute** folders of `PATH`. Relative and empty entries are
   skipped, so a `git` in the current folder or inside a repository is never picked. "Runnable"
   means a regular file and, on macOS, an execute bit.
2. On Windows only, if none: `Git\cmd\git.exe` under `%ProgramW6432%`, `%ProgramFiles%`,
   `%ProgramFiles(x86)%` and `%LOCALAPPDATA%\Programs` (a per-user install).
3. Otherwise `Error::GitNotFound`.

According to a comment in the code, a Mac app started from the Finder gets the short system `PATH`
(`/usr/bin:/bin:/usr/sbin:/sbin`), so it runs Apple's `/usr/bin/git`, not a Homebrew one. The
function takes an explicit path as a parameter, but 0.5.1 has no setting for it and always passes
none.

`Git::start` then runs `git --version` and compares it with `MINIMUM_GIT_VERSION`, 2.31.0
([`git/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/mod.rs)).
The hard floor is `git rev-parse --path-format=absolute`, which the open step needs and which
arrived in Git 2.31.0. Apple's stand-in `git` on a Mac without the command line tools is reported
as Git not found. An older Git is refused with "Git X is installed, but gitMedussa needs Git 2.31.0
or newer". The crate guide, [`crates/README.md`](https://github.com/davidbejar/gitmedussa/blob/main/crates/README.md),
gives this check as about 10 ms on a Mac and 35 to 45 ms on Windows, undated and with no machine
named.

<!-- decision: Decided: minimum Git version 2.31.0 -->
The minimum version and its evidence are a recorded decision; see the [decision records](../decisions/index.md).

## Opening a repository, and pinning it

`Git::open` turns a folder into a `Repository` with one run of `git rev-parse`, started in that
folder:

```text
git rev-parse --path-format=absolute --git-dir --git-common-dir --is-bare-repository
    --show-object-format --git-path objects/info --show-toplevel
```

The answers are:

- the git dir, and the common dir (for linked worktrees);
- whether the repository is bare;
- the object format (a SHA-256 repository is refused as unsupported);
- where the commit-graph file would be;
- the top of the work tree. `--show-toplevel` is last because it fails when there is no work tree,
  after the others are printed.

This run uses Git's own discovery with its ownership check active. A repository owned by another
user is refused here (`Error::DubiousOwnership`, with the path to add to `safe.directory`).

Every later run in that repository passes `--git-dir=<git dir>` and, when there is a work tree,
`--work-tree=<work tree>`. It starts in the work tree, or in the git dir when that folder is
missing. Without a work tree it sets `GIT_IMPLICIT_WORK_TREE=0`. Git never discovers the
repository again, so a repository's own `core.worktree` cannot redirect later runs to another
repository's history. With an explicit git dir Git skips `safe.directory`. That is acceptable only
because a `Repository` can be built no other way than through the open run, which does check it.

## Long-lived and one-shot processes

Starting a process costs far more than asking an open one. The decision records give figures from
the project's early probe, recorded on 2026-12-03 and measured on GitHub-hosted machines, not on
the reference machine: starting `git` costs about 9 ms on macOS, 34 ms on Windows x64 and 46 ms on
Windows ARM64. The same probe (`spikes/git-cost`, cited in the decision of 2026-12-04 and in the
`ObjectReader` documentation) measured an open `git cat-file --batch` answering in about 0.01 to
0.07 ms a request. So object contents (commit objects, blobs, trees) go through long-lived readers,
and everything else is a run of its own.

<!-- decision: Git read path (Decided table) -->
<!-- decision: Long-lived `git` process (Decided table) -->
The decision records describe reads through "a long-lived `git` process"; see the [decision records](../decisions/index.md). What 0.5.1 builds is narrower, and the [loading page](loading-history.md) uses the same wording:

- **Only `cat-file` is long-lived.** The history is one streamed `git log` per load. Changed files,
  status, refs, ahead and behind counts and blame are separate runs.
- **An object reader is a pair of processes, both lazy.** `ObjectReader`
  ([`git/object_reader.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/object_reader.rs))
  starts `cat-file --batch` for contents and `cat-file --batch-check` for kind and size. Each
  starts on the first request that needs it, never when the reader is made. (`--batch-command`,
  which could serve both, exists only from Git 2.36.)
- **Each reader has one owner thread**, which makes all its requests. A reader lives as long as
  the thing it serves:

```mermaid
flowchart LR
    subgraph tab["One tab"]
        cd["commit-details thread"]
        fc["file-content thread"]
        wip["background job: uncommitted diff"]
    end
    subgraph hist["File history screen, while open"]
        sides["file-history-sides thread"]
        hd["its own details worker"]
        fvt["file-view-text thread"]
    end
    r1["reader: batch (commit objects), until the tab closes"]
    r2["reader: batch-check and batch, while a diff is open"]
    r3["reader: index or HEAD side, for one diff"]
    r4["reader: trees and blobs of the selected row"]
    r5["readers: as the tab's details worker"]
    r6["reader: file text, while the File side shows"]
    cd --> r1
    fc --> r2
    wip --> r3
    sides --> r4
    hd --> r5
    fvt --> r6
```

Blame of the file on disk also makes a short-lived reader, to check that the path is a file in
`HEAD`. The owner table is in the [reference](reference.md#owners-of-the-object-readers).

So the number of `cat-file` processes is not fixed; it follows what is open. Background tabs keep
their own workers. The official 0.5.1 benchmark counted the `git` children of the process while it
opened and closed diffs: 1 before any diff (a commit had been selected, so the details reader was
running), 3 with a diff open, 1 again after closing. These are measured results for that scenario,
not a limit the code enforces.

A request blocks its owner thread until `git` answers. Replies are framed by length (a header line
with the size, then exactly that many bytes), so any content is safe. If a reply is abandoned, the
reader reads up to `DRAIN_LIMIT` (1 MiB) and throws it away to keep the process in step. Above
that, it kills the process, and a fresh one starts on the next request. A dropped reader closes
stdin and waits up to `SHUTDOWN_WAIT` (200 ms) for both processes to leave, then kills them. When a
process dies, is killed or says something that is not a reply, the request fails with an error
naming the command, and the next request starts a new process.

## Streaming and parsing

A streamed run returns a `GitStream`
([`git/stream.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/stream.rs)):
an `io::Read` over stdout, read on the caller's own thread in large blocks. A small `git-stderr`
thread drains stderr. It keeps the first 16 KiB for the error message and throws the rest away, so
a chatty `git` neither blocks nor fills memory. A `git-input` thread writes stdin, so a full output
pipe can never stall the writer.

Every output format is chosen so that its boundaries are certain. The history uses `-z` and six
NUL-terminated fields. No field can contain a NUL, so tabs, control bytes and invalid UTF-8 in a
commit cannot break the parse. The history, file log and blame parsers cap the length of each
field.

There is no general cap on the size of Git's output. Short runs (`Refs`, `Head`, `Remotes`,
`Attributes`, the two config reads, `IndexSizes`, `RefFormat` and the stash-details list) have no
size limit: `Repository::run` reads their output to the end. The loader's own stash reads are
capped at 16 MiB each. The changed-file list of a commit is streamed, and each field is capped,
but the number of files it holds is not. On an ordinary repository these outputs are small; a
repository built to make them huge would cost memory.

`GitStream::finish()` reaps the process and reports its exit: a non-zero exit becomes
`Error::GitFailed` with an excerpt of stderr. Dropping a stream before its end kills `git` and
everything it started, then reaps it. `GitStream::canceller()` gives a `GitCancel` that kills the
run from any thread, so a read blocked on another thread returns end of file.

## What is never run

A repository someone else made can name programs in its config. The engine's answer is that no
run can reach them:

- **No pager, editor or prompt.** `--no-pager`, a pipe for stdout, `GIT_TERMINAL_PROMPT=0`, and
  `PAGER`, `EDITOR`, `VISUAL`, `SSH_ASKPASS` and every `GIT_*` variable removed.
- **No external diff and no textconv.** `--no-ext-diff` on every `log` and `diff-tree`, and
  `--no-textconv` on `log`, `diff-tree` and `blame`; no `git diff` run exists.
- **No filter driver.** For `status`, `ls-files` and blame on disk, every driver named in the
  config gets `clean`, `smudge` and `process` emptied and `required=false` through
  `GIT_CONFIG_COUNT`, plus `core.useBuiltinFSMonitor=false`. `-c core.fsmonitor=` stops the
  file-system monitor hook.
- **No hooks.** No run writes, and `GIT_OPTIONAL_LOCKS=0` stops index refreshes in passing.
- **No signature program.** `log.showSignature=false`, and no format asks for a signature.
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

Why each vector matters, and what an attacker could still do, is the subject of the
[threat model](../security/threat-model.md) in the Security part.

<!-- decision: PROPOSAL, for the maintainer: threat model for reading a repository -->
That threat model is recorded as a working choice that the maintainer has not yet confirmed; see the [decision records](../decisions/index.md).

## What the engine does not guarantee

The `run.rs` and `silence.rs` module documentation list what is left:

- Git still reads the files a config names: includes, attributes and exclude files, replace refs.
  Reading is not running, and none of them can start a program in these runs.
- Alternates make Git read objects from another folder the repository names.
- A folder above the opened one that `core.worktree` names, and that holds its own `.git` naming
  this git dir, is read as a work tree, as a linked worktree or a separate git dir is.
- A filter driver added to the config between the config read and a working-tree run is not
  switched off.
- A process that leaves its group on purpose (`setsid`) escapes the kill. On Windows, so does a
  process the wrapper starts in the microseconds before the job assignment. The code's
  documentation states that Git itself does neither.

## When Git does not answer

The silence watchdog ([`git/silence.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/silence.rs))
watches every run with one thread for the whole process, `git-silence` (64 KiB stack), started by
the first watched run. A run is *silent* while its reader is blocked waiting for output and nothing
has come for a whole period. A stream that keeps producing rows never trips it, and a long-lived
`cat-file` between two requests is not silent.

| Who started the run (`RunOrigin`) | After | What happens |
|---|---|---|
| The user (opening, a manual refresh, a selection) | `USER_SILENCE`, 30 s | The window asks "Git is not answering. Keep waiting or stop?"; nothing is stopped without a click. One question covers every silent run |
| The automatic refresh | `REFRESH_SILENCE`, 45 s | The watchdog stops the run with `Error::GitStopped`, and a note appears in the status bar. The refresh is retried once after `STOPPED_RETRY_AFTER`, 180 s |

The watchdog costs two atomic stores, two atomic loads and a clock read per blocked read, about
100 bytes per live run, and no wake-ups at all when no run is blocked. Stopping kills the process
group (`SIGKILL`) or terminates the job object, neither of which can be ignored. A process stuck in
the kernel (an unreachable network share) is waited for with growing pauses, up to four looks a
second, and given up after 30 s (`STUCK_LIMIT`); it is then left to the system.

## Errors and cleanup

The engine's `Error` ([`error.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/error.rs))
carries what the user must be told, in plain English: Git not found, Git too old, not a
repository, a repository owned by another user (with the `safe.directory` path), an unsupported
(SHA-256) repository, Git failed (exit code and a stderr excerpt), Git could not be run, unreadable
output, and Git stopped for silence. A failure in the middle of a history stream keeps the rows
already sent. Cancelling is not an error: a load or run the program stopped itself sends no
failure.

A run is stopped in every way the program can leave it:

- **Dropping** a stream, a reader, a `LoadHandle`, a `FileLogRun` or a `BlameRun` kills its
  processes and reaps them.
- **Closing a tab** stops the load, the refresh and its watcher, the details worker, the
  working-tree port and the left panel's Git work at once, even while a view still holds the page.
- **Killing** reaches the whole group or job, so a helper Git started goes too: the real `git.exe`
  behind the Windows wrapper, or a lazy fetch of an old partial clone. Git for Windows'
  `cmd\git.exe` is a wrapper that starts the real `git.exe`, so killing only the wrapper would
  leave the real one running; that is why every run gets a job object there.
- **On Windows, if gitMedussa itself ends**, its job handles close and the system kills what is
  left in each job (kill-on-close). The release build aborts on a panic, so no destructor runs in
  that case.

## Limits and open questions

- **Windows.** The Windows paths on this page (the program search, job objects and kill-on-close,
  the wrapper) are read from the code and exercised by CI, which builds and tests x64 and ARM64.
  0.5.1 has not been run through them by hand. The project's records list as untried on Windows,
  since 0.4.1: Stop killing `git.exe`, and closing or quitting leaving no process.
- **Start costs.** The only figures for starting `git` come from the early probe on GitHub-hosted
  machines and from the undated crate guide. The cost on the reference machine, or in the real
  product on Windows, has not been measured.
- **Unbounded reads.** The short runs listed above read their whole output, and a commit's
  changed-file list has no cap on its number of files. A hostile repository could make them large.
- **The threat model** is a working choice the maintainer has not yet confirmed.
- **The decision records' wording** of the read path ("a long-lived `git` process") is broader than
  what was built. The records are not changed by this page.
