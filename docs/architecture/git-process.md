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

Using the installed Git rather than a library or a bundled copy is a recorded decision: [ADR-0014](../decisions/adr/0014-let-the-git-program-do-the-git-work.md) (the `git` program does the Git work; its read path was later amended by [ADR-0023](../decisions/adr/0023-read-through-long-lived-git-processes.md)) and [ADR-0015](../decisions/adr/0015-use-the-git-installed-on-the-machine.md) (the installed Git, none bundled).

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

Every run gets the same frame. It runs `git` by its absolute path, with stdin from nothing unless
the engine writes the input itself. Global `-c` options switch off pagers, colours, signatures, the
file-system monitor and every transport. The environment has every `GIT_*` variable removed and a
few safe ones set. The two tables are in the
[reference](reference.md#what-every-run-gets).

## Finding Git and checking its version

`find_git` in [`git/locate.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/git/locate.rs)
returns an absolute path. It is found once per `Git` value and reused for every run of that value;
each worker that opens the repository makes its own. There is no `PATH` search per run.

It takes the first runnable `git` in the absolute folders of `PATH`, never a relative entry, so a
`git` inside a repository is never picked. On Windows it then tries the usual install folders. The
exact search is in the [reference](reference.md#finding-git-and-the-errors-the-user-sees).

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

The minimum version and its evidence are a recorded decision: [ADR-0089](../decisions/adr/0089-require-git-2-31-0.md).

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
- where the commit-graph file would be (an index of the commits that Git can write, so that a
  history need not be walked before it is printed);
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

Starting a process costs far more than asking an open one. The decision records give figures
recorded on 2026-12-03 and measured on GitHub-hosted machines, not on the reference machine:
starting `git` costs about 9 ms on macOS, 34 ms on Windows x64 and 46 ms on Windows ARM64. The project's `spikes/git-cost` probe is cited in a decision of 2026-12-04 and in the
`ObjectReader` documentation. It measured an open `git cat-file --batch` answering in about 0.01 to 0.07 ms a
request, against 15 to 45 ms for a `git` run of its own. So object contents (commit objects, blobs, trees) go through long-lived readers,
and everything else is a run of its own.

The decision records describe reads through "a long-lived `git` process": [ADR-0023](../decisions/adr/0023-read-through-long-lived-git-processes.md), refined by [ADR-0042](../decisions/adr/0042-build-the-long-lived-git-process-in-iteration-2.md) and [ADR-0046](../decisions/adr/0046-serve-file-contents-through-one-cat-file-per-repository.md). What 0.5.1 builds is narrower, and the [loading page](loading-history.md) uses the same wording:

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
their own workers. The official 0.5.1 benchmark counted the `git` children of the process while it opened and closed diffs. It counted 1 before any diff, because a selected commit had
started the details reader; 3 with a diff open; and 1 again after closing. These are measured results for that scenario,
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

A repository someone else made can name programs in its config: a pager, an external diff, a
filter, a hook, a signature program, an SSH command. No run can reach them. Every run carries
command-line `-c` settings and a cleaned environment that switch those programs off, and no run
exists that would need them (no write, no fetch, no `git diff`). A test arms a repository with a
trap program for each of them and checks that nothing fires and nothing in the folder changes. Every
vector, its switch and the tests are listed in the
[reference](reference.md#what-no-run-can-reach); how the switches were chosen is in the
[implementation note on safe reads](notes/git-engine-safety.md).

Why each vector matters, and what an attacker could still do, is the subject of the
[threat model](../security/threat-model.md) in the Security part.

That threat model is recorded as a working choice that the maintainer has not yet confirmed: [ADR-0080](../decisions/adr/0080-threat-model-for-reading-a-repository.md) (status: working choice, not confirmed).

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

The engine's errors carry what the user must be told, in plain English (the list is in the
[reference](reference.md#finding-git-and-the-errors-the-user-sees)). A failure in the middle of a
history stream keeps the rows already sent. Cancelling is not an error: a load or run the program
stopped itself sends no failure.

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

- **Windows.** See the [overview's limits](overview.md#limits-and-open-questions) for what has been tried on Windows. Specific here: the program search, job objects and kill-on-close, and the
  wrapper. The project's records list as untried on Windows since 0.4.1: Stop killing `git.exe`,
  and closing or quitting leaving no process.
- **Start costs.** The only figures for starting `git` come from GitHub-hosted machines, the
  `spikes/git-cost` probe and the undated crate guide. The cost on the reference machine, or in the real
  product on Windows, has not been measured.
- **Unbounded reads.** The short runs listed above read their whole output, and a commit's
  changed-file list has no cap on its number of files. A hostile repository could make them large.
- **The threat model** is a working choice the maintainer has not yet confirmed.
- **The decision records' wording** of the read path ("a long-lived `git` process") is broader than
  what was built. The records are not changed by this page.
