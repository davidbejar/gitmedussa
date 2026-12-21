# Crates

gitMedussa is a Cargo workspace. The member crates live in this folder. The `spikes/` folder is
frozen reference code outside the workspace.

## What each crate is for

- `gitmedussa-core` is the library with no UI dependency. It holds the product identity (the
  display name `gitMedussa` and the version), the small shared types the iteration 1 packages
  pass between each other (see "Shared types" below), the Git engine (see "Git engine" below)
  the commit loader with its compact commit store (see "Commit loader and store" below) and the
  graph lane layout (see "Graph layout" below). It also holds the file watcher (`watch`) and the
  refresh planning (`refresh`), the finder's fuzzy matching (see "Fuzzy matching" below) and blame (see "Blame" below); see
  the [decision records](../docs/decisions/index.md).
  Its `settings` module is what the program remembers between launches (open tabs, recent
  repositories, view choices, panel folds): plain data, a text file in the per-user application
  folder and an atomic, change-only store. The format is in
  [settings-file.md](../docs/development/settings-file.md).
- `gitmedussa` is the application. It builds the `gitmedussa` program with GPUI and depends on the
  core crate. It opens one window, with the native title bar, that draws the Main mockup: tab bar,
  toolbar, a left and a right panel you can drag wider or narrower, a centre that holds the welcome
  screen or the commit graph (see "Graph view and loader wiring" below), and a status
  bar. A part that does not work yet is drawn dimmed. With no repository the centre shows the
  welcome screen (product name and an "Open repository" button that opens the system folder
  picker); errors and the commit-graph hint are shown in the centre too. The window shell lives
  in `crates/gitmedussa/src/shell/`; the view other packages plug into is `MainView` (see its
  rustdoc). Closing the last window quits the application on both systems.
- `gitmedussa-testrepo` is not shipped. It writes a real Git repository with a deterministic
  synthetic history through `git fast-import`: the `synthetic-100k` dataset of the speed benchmark
  (100,000 commits, about 400 branches, remote-tracking branches, tags, merges, octopus merges,
  unmerged branches, non-ASCII authors, clock skew), and small repositories for tests. Other
  crates use the library as a dev-dependency
  (`gitmedussa-testrepo = { path = "../gitmedussa-testrepo" }`) and call
  `gitmedussa_testrepo::make_small_repo(&dir, commits, seed)`, which returns a `Summary` (counts,
  HEAD id) to assert on; `generate(&dir, &Options { .. })` gives full control, including
  `commit_graph: false` for the slow-path tests. The folder must be missing or empty; nothing is
  ever deleted. The same options and seed give the same commit ids on every system. It runs the
  `git` found on `PATH`, with the user's and the system's Git configuration switched off.

## Shared types

The packages of iteration 1 pass these types between each other; they live in `gitmedussa-core`
(no UI dependency, no third-party crate) and each has rustdoc saying who produces and who reads
it. Names are re-exported at the crate root.

**Ownership and threads.** The loader thread only runs `git` and parses its output into owned,
compact batches (the loader's own batch type), which it sends to the main thread as
`LoadEvent::Commits(batch)`. The main thread owns everything painting reads: the graph view's model
holds the commit store (the loader's type, implementing `CommitStore` and `CommitRows`) and the
layout (a `GraphLayout`). A foreground task drains the channel; for each batch the model calls
`store.append(batch)` (by move) and `push_commit` once per row it returns, and passes `RefsKnown`
to `store.set_refs`, then notifies. Painting reads the store and calls `fill_window` on the same
thread: no lock and no waiting for the loader. Core reads allocate nothing; the graph view copies
the text it shows into its own small cache of the visible rows (GPUI text is a `SharedString`). The
first batch is small and sent at once so the first rows appear before the load ends; later batches
hold thousands of commits. Ref labels are resolved to rows by the store as batches arrive; there is
no map from every commit id to its row.

Rules that hold for every piece: events come in order, `Opened` first; row indices are stable
(row `n` is the `n`th commit of the load and never changes; only its labels can, when refs are set
again); after the model has handled the queued events the store and the layout have the same row
count; an empty batch is allowed and adds nothing; `Finished` or `Failed` is the last event of a
load (refs never come after `Finished`), a sender dropped without either means failed, and a load
that is stopped (the sink returned `false`, or the loader's handle was cancelled or dropped) ends
with no final event at all; one load has one sender, one receiver, one store and one layout, and a
reload starts all four afresh. The channel is created by the model's owner, and its type is not
fixed in core; the app uses an unbounded `futures` channel (see "Graph view and loader wiring").

| Type | What it is | Size |
|---|---|---|
| `ObjectId` | 20-byte SHA-1 object id, `Copy`. `from_hex` / `from_hex_bytes` (any case), `to_hex()` and `short_hex(len)` into a stack `Hex` (no allocation; short length clamped to 7..=40). A 64-digit SHA-256 id fails with `ParseObjectIdError::Sha256Unsupported`: SHA-256 repositories are a documented limit. | 20 bytes |
| `CommitView<'a>` | One commit, **borrowed**: id, `parents: &[ObjectId]`, author name and email, author time (seconds) and UTC offset (minutes), subject. The loader builds it from its parse buffer; the store hands it out per row. Never stored. | 96 bytes, on the stack only |
| `CommitRows` | The store's read side, for the graph view: `row_count()`, `commit(row) -> Option<CommitView>`, `labels(row) -> &[GitRef]` (the checked-out branch first, then by kind, then name). Reads allocate nothing. Implemented by the loader's store. | none |
| `CommitStore` | The store's write side, for the graph view's model: `type Batch`, `append(batch) -> Range<RowIndex>` (rows added, by move), `set_refs(refs)`. Implemented by the loader's store. | none |
| `GitRef`, `RefKind` | A label: kind (`Head` for a detached HEAD, `LocalBranch`, `RemoteBranch`, `Tag`, `Stash`), short name, target commit (a tag's peeled commit), `is_checked_out` for the branch HEAD is on. `RefKind` sorts in display order. | owned, a few hundred per repository |
| `Edge`, `EdgeKind`, `GraphRow<'a>`, `RowWindow` | The row geometry the layout emits and the view paints: node lane, colour index, merge flag and edges `Through` / `ToNode` / `FromNode`, each with explicit from and to lanes (`u16`, at most `MAX_LANE`) and a colour index the view reduces modulo its palette. Rows join up: the lanes leaving the bottom of a row are the lanes entering the top of the next, so each row paints in isolation. `RowWindow` is the reusable buffer for the visible rows. | `Edge` 6 bytes; `RowWindow` 8 bytes per row plus 6 per edge |
| `GraphLayout` | The incremental layout trait, on the main thread: `push_commit(id, parents)` in display order (children before parents, while commits still stream in), `fill_window(range, &mut RowWindow)` (both `&mut self`). Rows never change once emitted. Keeps a few bytes per row (no parent ids) plus checkpoints, and replays a window from the nearest checkpoint. | about 4 to 10 bytes per row |
| `LoadEvent<B>` | Loader to main thread, `Send` when the batch type `B` is: `Opened(RepositoryInfo)` (once, first), `Commits(B)`, `RefsKnown(Vec<GitRef>)` (any time after `Opened`; a later one replaces an earlier one), `StashesKnown(Vec<Stash>)`, `Finished { total, stashes_unresolved }` (see the note below the table), `Failed(Error)`. | small, plus the batch |
| `RepositoryInfo` | What the window wants before the first row, sent in `Opened`: work tree (none for a bare repository), git dir, `is_bare`, and `commit_graph: CommitGraph` (`Missing` means the first rows come late; the window shows its hint only for a history of 10,000 commits or more). | small |
| `Error`, `UnsupportedReason` | What the user must be told: Git not found, Git too old, not a repository, a repository Git refuses because another user owns it (`DubiousOwnership`, with the path for `safe.directory`), Git failed (exit code and stderr excerpt), Git could not be run (`git_io`), unreadable output (`malformed_output`), unsupported repository. `Error::object_id` maps a SHA-256 id to the unsupported repository and any other bad id to unreadable output. `Display` is plain English. | |
| `GitVersion` | Parsed `git --version` (Apple and Windows suffixes dropped), ordered by major, minor, patch. | 12 bytes |

`Finished::stashes_unresolved` is true when the load could not decide which commits are the
helpers of a stash: the refs were late or unresolvable, or the log was run again without the
stashes. Nothing is hidden or rewritten then, so the rows are the plain history. It is false in
every ordinary load, a repository without stashes included.

## Git engine

`gitmedussa_core::git` is the only code that starts `git`. Every Git operation is a run of the
`git` installed on the machine; there is no Git library inside. Iteration 1 reads the history
with one streamed run per load; the long-lived process for single-object reads comes in
iteration 2.

| Item | What it does |
|---|---|
| `find_git(explicit)` | The absolute path of `git`: the explicit path if given, else the first in the absolute `PATH` folders (relative and empty entries skipped), else, on Windows, `Git\cmd\git.exe` under `%ProgramW6432%`, `%ProgramFiles%`, `%ProgramFiles(x86)%` or `%LOCALAPPDATA%\Programs`. `Error::GitNotFound` otherwise. |
| `Git::start(explicit)`, `Git::at(path)` | The start-up check: `git --version` against `MINIMUM_GIT_VERSION` (2.31.0, decided 2026-12-08, see the [decision record ADR-0089](../docs/decisions/adr/0089-require-git-2-31-0.md)). `GitNotFound` (also for Apple's `/usr/bin/git` stand-in without the command line tools), `GitTooOld`, `GitFailed`, `MalformedOutput`. One run, about 10 ms on a Mac and 35 to 45 ms on Windows. |
| `Git::open(folder) -> Repository` | One `git rev-parse` run: work tree (none for a bare repository or the `.git` folder), git dir, common dir, and `CommitGraph::{Missing, Single, Chain}`. `NotARepository`, `DubiousOwnership` (Git's `safe.directory` refusal, with the path to add), `UnsupportedRepository(Sha256)`. Never writes. |
| The typed runs (`git/run.rs`, crate-private) | Every `git` run the product makes, as a closed enum: the history, the refs, `HEAD`, the remotes, the three tracking listings, the object readers, `check-attr`, the conversion config read, the `core.ignoreCase` read, the changed files, the file history (earlier and later commits, and the ancestor check), the stashes, `status`, the ignored folders, the index sizes, the untracked folder, the blame of a file (`blame --incremental`, at a commit or on disk), `--version` and the open. A caller passes typed values only (object ids, a checked `RefName`, paths, numbers, closed enums) and gets the whole stdout (`run`; a non-zero exit is `GitFailed` with a stderr excerpt) or a `GitStream`. There is no public builder: no code outside the engine can add an option, a format or an environment variable. A pinning table test fixes the exact command line and environment of every run; the module documentation lists them with how each keeps data from being read as an option. |
| `GitStream` | `Read` over stdout, read on the caller's thread in large blocks; stderr drained on a small thread (16 KiB kept). `finish()` reaps `git` and reports its exit. Dropping it early kills `git` and everything it started and reaps it. |
| `GitCancel` | From `GitStream::canceller()`: `cancel()` from any thread kills the run, so a read blocked on another thread returns end of file. |

**What every run gets.** The absolute program path (no `PATH` search per run); stdin from
nothing (the object readers and `check-attr` get a pipe the engine writes to); every inherited
`GIT_*` variable removed (so `GIT_DIR`, `GIT_WORK_TREE`, `GIT_CONFIG_PARAMETERS` and the like
cannot redirect it), `LANGUAGE`, `PAGER`, `EDITOR`, `VISUAL` and `SSH_ASKPASS` removed, and
`GIT_TERMINAL_PROMPT=0`, `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_LAZY_FETCH=1`, `GIT_ALLOW_PROTOCOL=none`
(no transport, overriding a repository's own `protocol.<name>.allow`), `LC_ALL=C` set; the global
options `--no-pager -c core.quotePath=false -c color.ui=false` (and `=false` for `color.diff`,
`color.branch`, `color.status`, `color.grep`, `color.showBranch`, since `color.ui` is only their
default) `-c log.showSignature=false -c log.mailmap=false -c i18n.logOutputEncoding=UTF-8
-c core.fsmonitor= -c protocol.allow=never` before the run's own arguments (command-line settings beat every config file, so a repository
cannot turn them back on); on Windows no console window (`CREATE_NO_WINDOW`); its own process
group (macOS) or kill-on-close job object (Windows, where `cmd\git.exe` is a wrapper around the
real `git.exe`), so stopping it stops everything it started. The user's own system and global
config still apply, and the rest of the process environment (`HOME`, `XDG_CONFIG_HOME`, `PATH`,
the Windows profile and temporary folders) is inherited. A run adds only fixed variables of its
own: `GIT_IMPLICIT_WORK_TREE=0` without a work tree, `GIT_FLUSH=0` for the history, and the
`GIT_CONFIG_COUNT` overrides that switch every filter driver off for `status` and `ls-files`.

**Which repository a run acts on.** A typed run on a `Repository` never lets Git discover the
repository again: it passes `--git-dir=<git dir>` (the one `open` found) and, when there is a work
tree, `--work-tree=<work tree>` (the absolute folder Git reported), starting in the work tree when
that folder exists and in the git dir otherwise. Without a work tree (bare, or the `.git` folder
opened) it sets `GIT_IMPLICIT_WORK_TREE=0`, as Git does itself there, so the working directory is
not taken as a work tree. The reason: a repository's own `core.worktree` steers discovery. Pointed
inside another repository, it made later runs read **that** repository's history; pointed at a
plain folder, `git log` failed with "not a git repository"; pointed at a missing folder, the run
could not start. Git's own `open` answer is not steered by it: the git dir and common dir come from
discovery (a `.git` file or a worktree's `commondir` can point elsewhere, but that is the
repository's layout, which is how linked worktrees work, not config); `work_tree()` reports what
Git says, `core.worktree` included, and nothing later depends on it to find the repository. A
relative `core.worktree` naming a missing folder makes Git's discovery itself fail, so `open`
returns `GitFailed`, as plain `git` would.

**The work tree is chosen by the repository's config.** `work_tree()` and `--work-tree=` are
whatever `core.worktree` says, so an untrusted repository can name any folder it likes, such as the
user's home. For `log`, `for-each-ref` and `rev-parse` the folder is never read. A command that
reads the work tree (`status`, `diff` against files, `blame` of the work-tree version, `add`) reads
and lists that folder's files as if they were the repository's, and applies that folder's
`.gitattributes` and `.gitignore`; a command that writes to it (`checkout`, `reset --hard`,
`clean`, `stash`) changes or deletes files there. Before iteration 2 adds such a command, compare
`work_tree()` with the folder the user opened: in every normal layout (plain, linked worktree,
submodule, separate git dir) the work tree is that folder or one of its ancestors. When it is not,
show the path and ask, or refuse, and never run a write command on it without that check.

**The `safe.directory` caveat.** With an explicit git dir, Git skips its ownership check
(`safe.directory`) and `safe.bareRepository`. That is acceptable only because `open` still runs
Git's discovery with both checks active, and reports `DubiousOwnership` before any `Repository`
exists. A `Repository` must never be built any other way; ownership that changes after `open` is
not checked again.

**Untrusted repositories.** A repository's config can name programs. For the commands iteration 1
runs (`--version`, `rev-parse`, `log`, `for-each-ref`) the ones that could start are a pager,
`gpg.program` through `log.showSignature`, the fsmonitor hook, and a transport (lazy fetch in a
partial clone, `core.sshCommand`); all are switched off above, and the tests show that plain `git`
starts `gpg.program` and the fsmonitor hook and lazily fetches in a partial clone, where the
engine's runs do not. Not neutralised, because
those commands do not reach them: `diff.external`, `diff.<driver>.textconv` and `.command` (diffs,
iteration 2: pass `--no-ext-diff --no-textconv`), `filter.<driver>.*` (work-tree conversions,
status and diff), hooks (write commands), `core.editor`, `sequence.editor`, credential helpers.
Each new command must be checked against this list.

**For the loader.** The loader streams the history's typed run on its thread, wraps the stream
in a large `BufReader`, keeps a `GitCancel` where the window can reach it, and calls `finish()`
after the last byte. The run's `GIT_FLUSH=0` makes Git write in blocks instead of flushing after
every commit; the `git-cost` spike measured with it.
`log.mailmap` is off, so `%an`/`%ae` are the recorded names and `%aN`/`%aE` the mailmapped ones.

- **Cancelling.** After `cancel()` a read returns end of file, which looks like the end of the
  output, and `finish()` returns `GitFailed` (no exit code on macOS, code 1 on Windows). The loader
  records that it cancelled, ignores a half-read last record, and sends no `Failed` for its own
  cancel. Drop the `GitCancel` with the load: a kept one keeps the finished process's handle and
  job open.
- **Names from the repository.** A ref name or path that came from the repository or the user
  never reaches Git as an option: object ids are hex, the one ref name (a branch for its
  tracking counts) is a `RefName` that starts with `refs/heads/`, paths come after `--` with
  literal pathspecs or through stdin. A new run that takes other data says how in the table of
  `git/run.rs`.
- **No signature formats.** `%G?`, `%GS` and the other `%G` placeholders, `--show-signature` and
  `for-each-ref`'s `%(signature)` start `gpg.program` whatever `log.showSignature` says; no
  typed run uses them, and every format holds a `%`, so it is never looked up as a
  `pretty.<name>` alias.

**Tests.** The engine's unit tests (`git/run/pinning.rs`, the table of every run;
`git/run/hostile.rs`, every run against a repository armed with trap programs and hostile names;
`git/run/open_tests.rs`; `git/run/command/tests.rs`) can reach the runs themselves and include
the integration tests' helpers. Integration tests in `gitmedussa-core/tests/` use the public
functions with the real `git` in temporary repositories and a fake `git` (`tests/support/fake_git.rs`, built as the example `fake-git`, standard
library only so it also runs on Windows) for the cases real Git cannot produce on demand.
`cargo test --test <file>` alone does not rebuild that example; run `cargo test -p gitmedussa-core`
after changing it.

## Commit loader and store

`gitmedussa_core::load` runs the history load; `gitmedussa_core::store` holds what it loads. The
graph view's model owns the channel and the store; the loader knows neither.

| Item | What it does |
|---|---|
| `start_load(folder, LoadOptions, sink) -> io::Result<LoadHandle>` | Starts the load on a new thread (`gitmedussa-loader`) and returns at once. Callable before any window or GPUI application exists. `sink` is `FnMut(LoadEvent<CommitBatch>) -> bool + Send + 'static`: it runs on the loader's threads and should only hand the event over (send it on a channel, wake the view); returning `false` stops the load. The error is only for a thread that could not be started. |
| `LoadOptions { git, first_batch, batch, stash_wait }` | `git`: explicit path, else `PATH`. `first_batch` (default 64): rows in the first batch. `batch` (default 4096): rows in later batches. `stash_wait` (default 250 ms): with stashes, how long in all the log reader waits for the refs; past it nothing is hidden or rewritten and no entry is a stash, for the rest of the load. |
| `LoadHandle` | `cancel()` (kills `git`, the thread ends promptly, no further event), `is_finished()`, `join()` (waits for the thread). Dropping it cancels. |
| `CommitBatch` | The owned, `Send`, compact chunk in `LoadEvent::Commits`: `len()`, `id(i)`, `heap_bytes()`. Not `Clone`; it moves into the store. |
| `CommitBatchBuilder` | Builds batches: `push(CommitView)`, `len()`, `take_batch()`. It interns authors across the batches it makes, so one builder serves one load. The loader uses it; tests and the view's own tests can too. |
| `CommitTable` | The store: implements `CommitRows` and `CommitStore<Batch = CommitBatch>`. Also `new()`, `id()` (unique per table), `author_count()`, `heap_bytes()`. |

**Events, in order.** `Opened(RepositoryInfo)`; then commit batches and one `RefsKnown` (either
may come first, and `RefsKnown` goes out the moment it is ready after `Opened`); then one
`Finished { total, stashes_unresolved }` or one `Failed(error)`. Every failure is a `Failed`: Git missing or too old,
not a repository, dubious ownership, SHA-256, Git dying mid-stream (the rows sent before stay
valid), unreadable output. A load that is stopped sends no final event.

**Commands.** All three are typed runs (see "Git engine" and "Which repository a run acts
on"): the engine's safe options and environment, and the git dir and work tree that `Git::open`
found, pinned.

```text
git log --no-ext-diff --no-textconv --submodule=short --date-order --date=raw -z --format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s --branches --remotes --tags HEAD --     (GIT_FLUSH=0)
git for-each-ref --format=%(refname)%00%(objecttype)%00%(objectname)%00%(*objecttype)%00%(*objectname)%00%(HEAD) refs/heads refs/remotes refs/tags
git rev-parse --verify --quiet HEAD      (only when HEAD is on no branch: a detached head)
```

- **Log record.** Six NUL-terminated fields: id, parent ids (space separated), author date as
  `<seconds> <+hhmm>`, author name, author email, subject. No field can hold a NUL, so the record
  boundaries hold whatever a commit contains. Names and subject are converted lossily from invalid
  UTF-8; longer than 1 KiB (names, emails) or 2 KiB (subjects) they are cut; an absurd UTC offset is
  clamped to under a day. `--date-order` puts parents below children. `--all` is not used (it would
  add `refs/stash` and `refs/notes`; stashes are out of iteration 1). `HEAD` is in the list so a
  detached head shows; the closing `--` keeps a file called `HEAD` in the folder from being
  taken for the revision. When `HEAD` is unborn (an empty repository, `checkout --orphan`) Git
  refuses it with an error that names `HEAD`, and the run is repeated once without it; any other
  failure is reported at once.
- **Refs.** Names lose `refs/heads/` and the like. An annotated tag is peeled one level to its
  commit (current Git peels a tag of a tag all the way, 2.54 does; an older Git that does not
  leaves it out, as it does a tag of a tree or a blob, which has no commit to label).
  `refs/remotes/<remote>/HEAD` is left out (it repeats another branch). A detached head is a
  `RefKind::Head` ref named `HEAD`; otherwise the branch HEAD is on has `is_checked_out`.
- **Order of runs.** The version check and the open (`Git::at` and `Git::open`, about 25 ms
  together on a Mac) come first, and nothing else runs on the folder until both have passed: a
  `git` older than the minimum never runs there, and a folder Git refuses (dubious ownership,
  not a repository, SHA-256) is never read. Then `Opened`; then `git log` is started, and
  `for-each-ref` on a second thread in parallel with it (the two were measured: see below).
  `Finished` waits for the refs. The package first started the log and the refs before the
  checks, in the folder given, to overlap their start-up (first rows about 17 ms earlier on a
  Mac, measured in the review; on Windows the two checks are two process starts, unmeasured); the
  review went back to this order, because those runs were neither checked nor pinned
  and the loader is not the critical path at start-up (the window takes about 190 ms).
  Without a commit-graph file Git prints nothing until it has walked the whole history (about
  500 ms at 100,000 commits), so the refs always arrive first then.
- **Batches.** The first is sent when it has `first_batch` rows, or as soon as everything Git has
  written so far has been parsed, whichever is first. Later ones at `batch` rows, or when Git's
  output so far has been parsed and 30 ms have passed since the last batch. A batch that is
  neither full nor followed by more output waits for the next read (Git does not pause in the
  middle of a history walk in practice).
- **Stopping.** `cancel()`, dropping the handle, or a sink that returns `false` kills every
  `git` run (a read blocked on a slow repository ends) and ends the thread. Cancelling is
  checked between records and at each end of stream, so a cancel is never reported as a failure.

**The store.** A `CommitBatch` holds, for its commits: the 20-byte ids; one 24-byte record each
(author time `i64`, UTC offset `i16`, subject start, parent start, author number); one shared
array of parent ids (a commit with one parent costs its 20 bytes there, a root none); one text
buffer for the subjects. Authors are interned by the loader: each distinct name and email pair is
numbered once for the whole load, a batch carries only the pairs new since the batch before, and
the store copies those few into its own author table. Batches of one load must be appended in
the order they were made (a batch that does not follow is refused: empty range). `append` moves
the batch in and copies nothing else (a few authors, a hash lookup per row when refs are set);
a row is found by a binary search over the batches; reading a row allocates nothing. The buffers
of a batch are trimmed to size on the loader thread. Labels: the refs are kept sorted by target
(and, for one target, checked-out branch first, then kind, then name), only the ref targets
(hundreds) are hashed, each loaded row is looked up once as it arrives, or once for every loaded
row when `set_refs` is called, and a row's labels are one slice. A ref whose commit has not
arrived is simply still waiting in the table. There is no map from every commit to its row.

**Measured** (Apple M1 Pro, release build, `synthetic-100k`: 100,000 commits, 440 refs; the
machine was running other builds, load average about 10, so read these as rough). Medians of 15
runs, milliseconds from the call to `start_load`:

| Dataset | `Opened` | `RefsKnown` | First batch (64 rows) | `Finished` |
|---|---|---|---|---|
| With a commit-graph file | 26 to 31 | 26 to 31 | 62 to 67 | 650 to 660 |
| Without | 27 | 27 | 529 to 531 | 665 to 669 |

Git's own time to the 64th record of the same log was 70 to 88 ms with the file and 576 to 636 ms
without, in the same session. Placing the refs run (medians of 9, first batch, two rounds, with the
file): in parallel with the log, as built, 83 and 59 ms; no refs at all, 78 and 67 ms (so the
parallel run costs nothing measurable); the log started only after the version check and the open,
91 and 95 ms; refs listed before the log, 104 and 119 ms. Starting the log before the checks was
worth about 25 ms (not kept, see "Order of runs"); listing the refs first costs about 40 ms. The
table above was measured with the log started before the checks. Rerun in the review, load
average about 3.5, medians of 15, with the file: in the order kept, `Opened` 20 to 22 ms,
`RefsKnown` 37 to 40, first batch 68 to 72, `Finished` 597 to 601; the log started before the
checks, in the same session, first batch 52.5 and `Finished` 584.

Memory, 100,000 commits: the store holds 10.99 MB allocated, 110 bytes a commit, in 26 batches:
subjects 4.2 MB (42 bytes a commit on average), ids 2.0 MB, the 24-byte records 2.4 MB, parent ids
2.3 MB (112,846 of them), authors and labels a few KB (34 authors, 440 refs).

**Timing a repository.** `cargo run --release -p gitmedussa-core --example load-timing --
<repository folder> [runs]` starts the loader the way the window will, and prints, per run, the
milliseconds to `Opened`, the first batch (and its row count), `RefsKnown` and `Finished`, then the
commit count, batch count, the store's allocated bytes and bytes a commit; with several runs it
ends with the median. For the with and without comparison make two datasets
(`cargo run --release -p gitmedussa-testrepo -- <folder>` and the same with `--no-commit-graph`).

**Tests.** `tests/load_real.rs` loads real repositories (the generator's and ones made by plain
Git commands) and compares every row with `git log` itself; `tests/load_fake.rs` uses a scripted
`git` (`tests/support/fake_log_git.rs`, the example `fake-log-git`: real Git for everything except
what a test scripts) for a log that is cut short, dies, hangs or garbles, a failing ref listing,
dubious ownership, the retry without `HEAD`, and every way to stop. Unit tests cover the field
reader, the record parser (hostile bytes included), the ref parser, the batch and the store.

## Commit search

`gitmedussa_core::CommitSearch` (in `store`) searches a `CommitTable` for the box "Search commits".
It runs on the thread that owns the table, in slices, so drawing never waits; the view highlights
the matches and dims the other rows, the graph stays whole.

| Item | What it does |
|---|---|
| `CommitSearch::new()`, `set_query(&str) -> bool` | The query. True when it changed (the results start again). The query is trimmed and cut at 256 characters; an empty one is no search and frees what it held. The same query again changes nothing. |
| `advance(&table, max_rows) -> Advance` | Looks at up to `max_rows` more rows and the authors they need (one row of budget each). Also stops at about 32 KB of subject text. `Advance { rows, authors, new_matches }`. |
| `advance_within(&table, Duration) -> Advance` | Calls `advance` in steps of 512 rows until the time has passed or the search has caught up; always does one step. |
| `is_caught_up(&table)` | True when every loaded row has been looked at, or there is no query. Rows appended later make it false: the search goes on from where it was. |
| `is_match(row)`, `ordinal(row)`, `match_count()` | O(1) test (for painting), the place of a match from 1 ("12 of 340"), the matches so far. |
| `next_match(row)`, `prev_match(row)`, `nth_match(k)` | From a row, the next or previous match, wrapping; no row is scanned (counts and a few popcounts). |
| `restart()`, `scanned_rows()`, `heap_bytes()`, `query()`, `is_active()` | A new table is noticed by itself (`CommitTable::id()` is unique per table); `restart` forces it. |

Per frame: `if !search.is_caught_up(&table) { search.advance_within(&table, 500 us); }`, then
request another frame while it is not caught up. Matches keep their numbers while more are found.

**What matches** (working choices, easy to change in `store/needle.rs`): the query occurs as a
substring, ignoring case, in the subject (first message line), the author name or the author
email; or, when it is 4 to 40 hex digits, the commit id starts with it (compared by nibbles). The
body is not searched. Case is folded one character at a time: ASCII letters, and any other
character whose lower case is one non-ASCII character. Limits: no normalisation (`é` and `e` plus
a combining accent differ), no full case folding (`ß` and `SS`, final `ς` and `σ` differ), no
locale rules (Turkish I), and a non-ASCII letter never matches an ASCII one (the Kelvin sign is
not `k`). An ASCII query is searched byte by byte, which gives the same result.

**How it is built.** The subject text of a slice is searched as one stretch and each hit is mapped
back to its row (a hit that runs over the end of a subject is dropped); no `commit(row)` per row.
Each author is tested once (a bit per author), then rows are tested by author number. The result
is a bit per row plus one count for every 512 rows: 13 KB at 100,000 rows, 130 KB at 1,000,000,
whatever the query matches. A search allocates a constant number of times, not per commit
(`tests/search_alloc.rs`).

**Measured** (Apple M1 Pro, release build; the machine was busy, load average 12 to 25 with about ten
compiler processes, so read these as rough and a little pessimistic). `cargo run --release -p
gitmedussa-core --example search-timing -- [rows | repository folder] [runs]` builds a synthetic
table (100,000 rows by default) or loads a repository such as `synthetic-100k`, and prints, for
eight queries, the best and median time of a whole search and the time of one slice. On 100,000
synthetic commits (medians of 7): a rare word 0.47 ms, a common letter 1.9 ms, a word in 16% of
the subjects 3.1 ms, an author 2.0 ms, no match 0.4 ms, a 7-digit hash prefix 0.7 ms; a non-ASCII
query 3.5 ms (it goes row by row, with no byte scan). At 1,000,000 rows about ten times that.
One 512-row step takes 2 to 20 microseconds on average (worst seen 70), one call is capped at 32 KB
of subject text (about 1,000 rows here). The ignored test `contiguous_scan_against_a_commit_per_row`
in `store/search.rs` runs the same matcher over `commit(row)`: the contiguous scan was 5 to 11
times faster on ASCII queries and 2.7 times on a non-ASCII one. The result set holds 13.4 KB at
100,000 rows and 133 KB at 1,000,000, even when every row matches; `is_match` over every row takes
0.06 ms at 100,000 and 10,000 `next_match` steps 0.6 ms. Narrowing the previous result when a query
is extended was not built: the full search of a new query costs under 4 ms at 100,000 rows.

**Bounded work.** Matching is linear in the text and does not depend on the query's length: an
ASCII query looks for its rarest byte and compares around it, and when those comparisons cost more
than about twice the distance travelled (a long query of the text's own repeated byte) the rest of
the subject is searched by the linear search (Knuth, Morris, Pratt); a non-ASCII query always
uses that. A call of `advance` is kept to 512 rows (authors count as rows) and about 32 KB of
subject and author text together; author text is charged against the same 32 KB. The tests count
comparisons (`needle.rs`, test only) and require one step to make at most 8 for each byte it may
look at, for queries of 16, 64 and 255 characters on 1,024-character subjects, 2,048-character
subjects of U+FFFD, 2,000-byte subjects of one repeated byte, and 2,000 authors of 500 characters.
A step is not cut inside one subject (a few KB at most) or one author (about 2 KB).

### Commit search in the window

The toolbar's "Search commits" box is a `TextInput` (placeholder, `Icon::Search`, `submit_keys`,
`select_all_on_focus`) owned by the window (`shell/search_box.rs`, `MainView::search_input()`). The
search itself belongs to the page: each `GraphView` holds a `GraphSearch` (`graph/search.rs`) around
a `CommitSearch`, so each tab keeps its own query and results, and nothing is allocated until a
query is set. Without a repository the box is the old dimmed label and takes nothing.

- **One slice per frame.** `MainView::render` calls `SearchBox::frame`, which calls
  `GraphView::drive_search()` (one `advance_within` of 500 microseconds, only while the search is
  behind) and asks for another frame with `window.request_animation_frame()` only while it still
  is. No timer and no thread; with no query, or caught up, a frame does nothing here. Rows that
  arrive and a replaced table make the search "behind" again by themselves (the engine sees the new
  table's id). The search runs before the toolbar reads the count and before the rows are planned,
  so the count and the rows of one frame agree. While the view is frozen behind a refresh nothing
  is advanced and no row is marked; the search goes on on the new table when the freeze ends.
- **Marks.** For each visible commit row the view asks `GraphSearch::mark` once when it plans the
  rows: `RowMark::Match` (a faint accent wash, 10 % alpha, under the 17 % of the selected row),
  `RowMark::Dim` (the row at 0.32 opacity, the mockup's `op`), or `Plain` (no query, a row not
  looked at yet, or the selected row, which is never dimmed or washed). Stash rows are rows of the
  table and are searched like any commit; the work-tree row is never marked (the mockup's `isWip`).
  The strip beside an open diff is marked the same way. `GraphView::search_marks()` reads back the
  planned rows (tests).
- **The count** (left of the box, 11.5 px muted): "12 of 340" with a match selected, "340 matches",
  "1 match", "No matches" (only when caught up and the load has ended), nothing while no match has
  been found and rows may still come. It is rebuilt only when what it says changes.
- **Stepping.** Enter and Shift+Enter call `GraphView::step_search(back, cx)`: the next match after
  the selected commit (the first with none selected), the previous one, or the last with none
  selected, wrapping. It selects as a click does (details panel, scroll: nearest when on screen,
  else centred) but does not move the keyboard (`select_commit_row_keeping_focus`). Typing never
  jumps. Escape clears the box, a second Escape gives the keyboard to the graph.
- **Keys.** `FocusSearch` (action), Cmd+F on macOS and Ctrl+F elsewhere (`FOCUS_SEARCH_KEY`, bound by
  `bind_main_keys`; View > Search Commits on macOS). Handled only while a graph is shown.
- **For a bench mode or the command palette:** `MainView::graph()` then `set_search_query(text,
  cx)`, `clear_search(cx)`, `step_search(back, cx)`, `search_caught_up()`, `search_match_count()`,
  `search_count_text()`, `search_advances()` (slices run, a seam), `search_heap_bytes()`, and
  `MainView::search_input()` plus the `FocusSearch` action to put the caret in the box.
  `set_search_slice_rows(Some(n))` replaces the time budget by a row budget (tests).

Selectors: `toolbar-search` (the box), `toolbar-search-count`.

## File history

`gitmedussa_core::file_log` is the data side of a file's history, with no user interface. A
request names a repository, a starting commit (an `ObjectId`) and a path (bytes); the answer is a
stream of `FileLogBatch`es, newest first. Each `FileLogEntry` has the commit id, parents, author
name and email, author time and offset, subject, a `FileLogStatus` (added, modified, deleted,
renamed, copied, type-changed), the path the file has at that commit, and, for a rename or a copy,
the old path or the source.

| Item | What it does |
|---|---|
| `FileLogRun::start(repo, &FileLogRequest)` | Starts the earlier history: `git log --follow` from the start commit back in time. Returns at once. |
| `FileLogRun::start_later(repo, &LaterCommitsRequest)` | Starts the later commits between the start (left out) and a head id, newest first. Asks Git first (`merge-base --is-ancestor`) and returns `None` when the start is not part of the head. Waits for that one short run: call it on a worker thread. A start that is the head gives a finished empty run. A file moved after the start is followed to its new name (one more run per move, at most 32): see the module documentation. |
| `FileLogRun::collect_with(sink)` | Reads the run to its end on the calling thread; the sink gets each batch (at most `FILE_LOG_BATCH`, never empty) and returns `false` to stop. Returns the number of entries, or `Cancelled`, `GitFailed`, `MalformedOutput`. |
| `FileLogRun::canceller()` | A `FileLogCancel`, `Send` and `Sync`, that kills the `git` processes of the run. Dropping the run does too. |

The path is hostile data: it follows `--`, is read literally, and one that is not the name of one
file (the blame runs' rule: empty, a NUL, an empty part, `.` or `..`, and on Windows a backslash or
a colon, or not UTF-8) is refused before a process starts. Merges are
compared with their first parent. The tests use real Git on repositories written by the scripted
builder of `gitmedussa-testrepo` (`Script`, `ScriptCommit`: commits, renames, deletions, merges
and any path bytes through `git fast-import`, no work tree). The benchmark
(`tests/file_log_bench.rs`, ignored) prints the time to the first batch and to the end. The runs'
options and the figures are in the
[implementation note on the file history runs](../docs/architecture/notes/file-history-runs.md).

## Graph layout

`gitmedussa-core::layout` holds `LaneLayout`, the `GraphLayout` the graph view uses, and
`check_window` / `check_layout`, which check any layout's rows against the contract (rows join
up, edges touch their node, nothing enters row 0, no lane above `MAX_LANE`). The module
documentation has the rules with pictures; in plain words:

- A commit's node sits where the lines waiting for it are, preferring the lane of its own branch
  (a line from a child's first parent); the other waiting lines bend into it.
- A new branch tip takes the leftmost free lane, so lanes freed by ended branches are reused.
- The first parent's line goes straight down in the node's lane: a branch keeps its lane, and its
  colour, while it lives.
- A merge line leaves the node sideways in one elbow. It joins a line that already waits for the
  same parent, or else opens the free lane it reaches by crossing the fewest lines (the left one
  on a tie). A lane freed at a node is not reused in that same row.
- Lines never shift sideways between their ends. Measured, the widest row is one lane wider than
  the most lines open in any row, and rows are 7 to 13 % wider than their open lines on average;
  where the history narrows going down, gaps can be large in some rows. Compaction would fill
  them at the price of wandering lines and diagonal rows; it is left out, an open question.
- New lines take the next of 8 colour indices (`LANE_COLORS`) that differs from both neighbours,
  from the lane's previous line and, for a merge line, from its node.
- Bad input (missing parents, a parent before its child, repeated parents or commits) is drawn,
  never refused; lines beyond the highest lane fold into it.

Measured in release on this Mac (`cargo test -p gitmedussa-core --release --test layout_bench --
--ignored --nocapture`), on a generated 100,000-commit history with about 400 branches alive at
once: all pushes 4.8 ms; a 60-row window anywhere 24 µs on average (the worst of 3,000 between 43
and 92 µs over runs), the next page when scrolling 21 µs (a one-row scroll costs the same as a
jump); 2.95 bytes per row plus a checkpoint every 256 rows, 0.7 MB persistent in all; widest row 418
lanes for 417 lines open, against 7,770 for a layout that never reuses a lane. No allocation per
commit in the steady state and none per window once warm (`tests/layout_alloc.rs`).

## Blame

`gitmedussa-core::blame` is the data side of blame, with no UI. `blame_file_at` and
`blame_file_on_disk` give the text of the file, with the diff view's size and binary rules.
`BlameRun::start` runs `git blame --incremental` (a typed run, see "Git engine") for a file at a
commit or on disk, and `BlameRun::read` hands over `BlameBatch`es as the output arrives, on the
calling thread. A `BlameModel` takes the batches in any order: runs of consecutive lines, a
table of commits, and indices instead of strings. `BlameCancel::cancel` kills `git`; dropping
the run does too. Lines that are in no commit yet are `Attribution::NotCommitted`. The full
account is in the module documentation (`blame/mod.rs`) and in the
[implementation note on blame in the core](../docs/architecture/notes/blame-core.md).

## Fuzzy matching (the finder)

`gitmedussa-core::fuzzy` scores and ranks what a person types against a list: the finder's
branches, tags, stashes, files, repositories and commands. The scoring is done by the
`nucleo-matcher` crate (the scoring part of the Helix editor's matcher; MPL-2.0, compatible with
the project's GPL-3.0). Decided by the maintainer on 2026-12-10: that crate alone, not the
high-level `nucleo`, and no rayon thread pool. Nothing outside the module names the crate: the
rest of the product uses `FuzzyMatcher`, `Candidate`, `MatchKind` and `Hit`, so it can be replaced.

```rust
let mut matcher = FuzzyMatcher::new();           // keep it: it holds ~135 KB of buffers
matcher.set_query("mw crates");                  // once per keystroke
let candidates: Vec<Candidate> = files.iter().enumerate()
    .map(|(i, f)| Candidate::new(f, MatchKind::Path).with_order(i as u32).with_group(2))
    .collect();                                  // borrows the texts; tier 1 = greyed out
let hits = matcher.top(&candidates, 50);         // Vec<Hit { index, score, positions }>
let groups = matcher.top_by_group(&candidates, 50); // Vec<GroupHits { group, total, hits }>
let ranges = fuzzy::byte_ranges(text, &hit.positions); // byte ranges to highlight
```

- **Case and accents.** Smart case: a query word in lower case matches any case; one with a
  capital must match it. Normalisation is on, one way: `e` finds `é`, `é` does not find `e`.
- **Words.** A query is split on white space; every word must match; scores add up.
- **Kinds.** `Name` (refs) and `Path` (files) reward a match at the start of a segment after `/`,
  `-`, `_` or `.`; for a path the file name counts twice (when every word matches inside it, that
  match is added and is the one highlighted). `Words` (repositories, commands) rewards word starts.
- **Order.** `tier` (lower first; greyed-out commands are tier 1), then score, then the caller's
  `order` (for example recency), then the shorter text, then the list position. An empty query
  matches everything in `tier`, `order`, list order, with no positions.
- **Cost.** Scoring a candidate allocates nothing once warm (`tests/fuzzy_alloc.rs`). `top` finds
  the best N with a partial selection and works the positions out only for those N.
  `tests/fuzzy_bench.rs` (ignored; release) measures 5,000 candidates.
- **Groups.** The mockup shows results by kind, each with a title and a count, and the groups in
  a fixed order. `Candidate::group` carries the kind; `top_by_group` returns the groups that have
  a match in ascending group number, each with `total` (the count to show) and its best hits. A
  group's hits are the same as the overall ranking restricted to that group.
- **Positions** are character indices (the `unicode-segmentation` feature of the crate is off on
  purpose, since it would count graphemes); `byte_ranges` turns them into byte ranges.

## Graph view and loader wiring

The graph view is `gitmedussa::graph` (public names re-exported at the crate root). Its code is
in `crates/gitmedussa/src/graph/`; tests are `tests/graph_*.rs`.

**Threads.** `git` runs on the loader's own threads (`gitmedussa-loader`). Its sink does one
thing: `unbounded_send` the event on a `futures` channel, and return `false` when the send fails
(the view dropped the receiver, so the load stops). Everything else happens on the main thread.
There is no lock, and the main thread never `join`s the loader.

**One struct per load.** `Session` holds the `LoadHandle`, the receiver, the `CommitTable` (store),
the `LaneLayout`, the repository info and the `LoadStatus` (`Loading`, `Finished`, `Failed`,
`Stopped`). `GraphView` owns `Option<Session>` and replaces it as a whole when a refresh reloads
the history: the old handle is dropped (which stops its load), the old receiver is dropped, and the
old drain task is cancelled in the same step. A new load starts a fresh channel. Each repository
the window opens gets a graph view of its own (see "Repository pages" below); closing it stops
the view's load before the view is dropped. `Session::start`
needs no window or GPUI app, so `launch` starts the load for a folder on the command line before
`application().run`, and the first frame shows the rows that had arrived.

**Draining.** A foreground task (`poll_fn`, holding only a weak entity) takes everything queued,
applies it and notifies once. For each batch it calls `store.append(batch)` and then `push_commit`
for the rows that returned (so the store and layout always have the same row count). `Opened` with
`commit_graph == Missing` shows the hint once the history reaches `COMMIT_GRAPH_HINT_MIN_COMMITS` (10,000, the maintainer's decision of 2026-12-05) commits, never before; `RefsKnown` calls `set_refs` and drops
the cached label text; `Finished` marks the load finished; `Failed` shows the error. The checked-out branch (or "HEAD
detached at" and the short id) is taken from the refs and shown in the toolbar and the status bar. A channel that
closes with no final event is a failure, unless the view stopped the load itself. After each drain
`GraphView` emits `GraphEvent`; `wiring.rs` listens and updates the repository's page (status
count, hint, error). The row count shown in the status bar changes once per drain, not once per
batch.

**Painting.** `uniform_list` asks for the visible rows only. `rows()` fills a single reused
`RowWindow` with `fill_window` for the visible commit range, then builds the row elements, taking
text from `TextCache` (at most 512 rows, cleared when full, rebuilt when refs change or the minute
changes). Straight lane segments, the straight runs of elbows and nodes are painted as quads, merge dots as
two round quads, and only the arcs of elbows as paths (one path per colour per row). The edges of a row are painted in the order the layout gives them (Through and
FromNode edges are cut to whole device pixels; later edges paint over earlier ones). The lane
column is clipped to its width, since a history can be 85 lanes wide. Nothing per frame is
proportional to the number of commits.

**Layouts.** The centre's width (measured by a canvas in the view, with the window less the default
panels as the guess for the first frame) is shared out by `columns::budget`, a pure function. The
message column always keeps at least 160 px; `labels + graph + message + meta + 14` is the centre's
width. With at least 734 px (184 branch/tag, 72 graph, 160 message, 132 + 104 + 68 author, date and
SHA, 14 for the scrollbar) the layout is *wide*: a header row and six columns. Below that it is
*compact*, the mockup's default: no header, and one 108 px column on the right with the relative
date (author and SHA are not drawn). In compact the label column shrinks first,
from 184 down to 40 px, then the graph column, from its automatic width down to 36 px (one lane);
the graph column's automatic width is capped by the room. The automatic width
(`columns::auto_graph_width`) is 12 px plus 30 px a lane, for the history's widest row or the
uncommitted row's snake lane, whichever is further right, between 72 and 360 px
(`GRAPH_AUTO_MAX`: eleven lanes fully visible); a lane further right is drawn in its real place and
clipped until the column is dragged wider. The default 1280 px window with the default panels of
210 and 330 px (centre 740) is wide; at the 1000 px minimum with those panels (centre 460) it is
compact and the message still has 160 px; a dragged graph column is cut to the room in the same
way.

**Column dividers.** Every divider between two columns can be dragged: in wide, branch/tag|graph,
graph|message, message|author, author|date and date|SHA; in compact, the first two and
message|date. Each divider is one absolute strip, 6 px wide and as high as the view, so it is the
same line over the header and over every row (rows get no element for it). The strip takes the
mouse from the rows under it, so a press on the line starts a drag and selects nothing, but not the
wheel; a click 3 px or more from the line selects the row as before. Dragging trades width between
the two columns next to the divider (`columns::drag`, a pure function) and moves no other divider:
the graph, author, date, SHA and compact date columns trade with their neighbour, the message
column takes or gives what is left and keeps its 160 px. Limits: branch/tag 40 to 420, graph 72
to 720 or the width that shows every lane when that is more (`columns::graph_max`), author 72 to
400, date 56 to 240, SHA 58 to 160, compact date 56 to 240. The chosen
widths (`columns::Chosen`) live in the window, shared by the graph views of all
its repositories (`SharedColumns`, read once per frame), and are saved with the other view
choices (the settings file, iteration 4); a column that was
not dragged keeps its own width (the graph its automatic one). The strips and the drag code are in
`graph/view/edges.rs`: at rest an edge shows a 1 px line in the border colour on the pixel left of
the edge, in both layouts; under the pointer a 2 px accent line (60 %; full while it is dragged;
one canvas for all strips paints them, `tests/graph_alloc.rs` bounds the allocations of a redraw),
a double-click puts back only the column on the left of the divider (`columns::reset`; the message
divider puts back nothing, and the SHA and compact date columns, with no divider on their right,
cannot be put back from an edge), and a release
or a reset sends one `ColumnsSettled`, which the window saves on (a width equal to its default is
saved as nothing). Which layout is used depends on
the centre's width alone, never on the chosen widths; if the window shrinks, too much chosen is
given back graph first, then branch/tag, then author, date and SHA.

**List index to row.** With a work tree, list index 0 is the WIP row (drawn only, no Git command);
a bare repository has none. `ListMap` maps list indices to commit rows and back.

**Selectors** (`debug_selector`, debug builds): `graph-view`, `graph-header`,
`graph-header-{branch-tag,graph,message,author,date,sha}`, `graph-column-resize`, `graph-list`,
`graph-scrollbar`, `wip-row`, `graph-row-N`, `graph-row-N-{graph,message,avatar,labels,more}` (wide: `-author`, `-author-avatar`, `-date`, `-sha`; compact: `-meta`),
`graph-row-N-label-I`.

**Interaction.** A click selects a single row (accent wash at 17 % alpha); a Cmd-click (Ctrl on
Windows) adds or removes a commit row and a Shift-click selects the commit rows from the anchor
(`graph/view/picked.rs`), and two or more are a `Selection::Several` of their lowest and highest
rows, which the window turns into one comparison request. `up` and `down` move the
selection (key context `GraphView`, bound by `bind_graph_keys`), with the first press selecting the
first list row, and keep it in view. The graph column is dragged by its edge between 72 px and
`columns::graph_max` (and so that the message column keeps its minimum). The scrollbar is the view's own: a thumb
(at least 28 px) drawn 4 px inside the right edge, holding the rows still (no hover) while it is dragged, dragged with the mouse; a click on the track centres
the thumb there. A new load takes the keyboard.

**Hooks for the benchmark.** `GraphView::on_first_rows_presented(cx, callback)` runs `callback`
once, after the first frame with at least one commit row has been presented (it defers to after the
draw, as `on_first_frame_presented` does; arm it once the window has drawn its first frame, as the
application does from the wiring it passes to the open, never inside the open's build). `scroll_to_row`,
`scroll_by(pixels)` and `scroll_top()` drive and read the scroll position; `row_count()` and
`load_finished()` read the load. The window handle reaches the view with `MainView::graph()`.
GPUI's test platform draws but never presents, so tests prove the order, not the presentation.

## Repository pages

Everything of one open repository is gathered in a `RepositoryPage` (`src/page.rs`), so that the
window can hold one per tab. The window (`MainView`) holds a list of pages in tab order and the id
of the page shown (see "Tabs" below). Tests are `tests/repository_page.rs`, `tests/tabs.rs`,
`tests/tabs_ui.rs` and the page tests in `tests/refresh_window.rs`.

**What a page holds.** The folder opened and the top of its work tree; its status (tab title,
label, branch, commits loaded, load finished, error and the partial graph, hint, refresh note,
unplaced stash); its graph view (history, scroll, selection); the diff it shows; its panels (left
panel, commit details, uncommitted changes, stash details: `PagePanels`); the subscriptions that
connect them; and its `RepositoryScope` (details worker, work tree's port, refresh schedule and
watcher).

**What the window keeps.** What is one per window or an app-wide view choice: the panel widths,
whether the right panel is open, the folder picker, the focus, the diff view choices, the graph's
column widths (`SharedColumns`), Path or Tree in the right panel (`PanelChoices`, read back from a
page that goes away and given to each new page), what was folded in the left panel per repository
folder (`SharedFolds`), a stand-in for the left panel's Git work (tests), how to start a page
(`Starters`), and Git's silence prompt (the watchdog speaks for the whole process).

**Page ids.** The page is a plain struct, not an entity. Every subscription and task of a page
carries its `PageId` and finds the page through the window; work for a page that is gone finds
nothing and stops. A page's subscriptions are stored in the page, so they end with it.

**Life of a page.**

- `MainView::add_page(path)` makes a page and starts nothing: no load, no watcher, no worker,
  no Git run (the left panel opens its repository only once the graph has refs).
- `MainView::start_page(id)` makes its graph view, connects it, and starts the load, the
  details worker, the work tree's port and, once the load has opened the repository, the watcher.
  A page starts once. `open_repository` is `add_page` and then `OpenRequested(path, id)`, on
  which the loader wiring starts page `id` (that page and no other).
- `MainView::deactivate_page(id)` / `activate_page(id)`: in the background the watcher goes on and
  the refreshes are held (`RefreshSchedule::set_shown`); shown again, the page refreshes once if
  something was heard meanwhile. `MainView` calls them when it changes the page shown.
- Closing (`RepositoryPage::close`): the load, the refresh and its watcher, the details worker,
  the work tree's port and the left panel's Git work stop at once, even while someone still holds
  the page's views; then the page is dropped.
- `MainView::repository_identity()` is the top of the work tree once the load found it, else the
  folder opened. `MainView::page_for_folder(folder)` finds the page whose identity or opened
  folder is the folder or holds it (Git names the top with links resolved), by path components
  (`projects/one-two` is not in `projects/one`), with no Git run
  and nothing read from the disk.

## Tabs

The window keeps `pages: Vec<RepositoryPage>` (the tab order) and `active: Option<PageId>`; the
tab bar draws one tab for each page, and the welcome screen, with one tab that cannot be closed,
when the list is empty. Code is in `src/main_window/tabs.rs`, the bar in `src/shell/tab_bar.rs`.

**What a tab in the background costs.** Nothing on the screen: its graph, panels and diff are not
drawn, and a change of the page reaches the window only through `MainView::notify_page(id)`,
which redraws only when the page is shown (the page's own setters use `RepositoryPage::changed`
the same way; the tab bar reads only the page's texts, so a title change still redraws). What
runs for it goes on: the load, the watcher and the details worker. Its refreshes are held and run
once when the tab is shown (`RefreshSchedule::set_shown`); a repository that has no working
watcher is compared once when its tab is shown, as a window return does (`catch_up_now`, after
the quiet period). The window's activation is passed to every page's schedule, but only the page
shown checks its folder; a page in the background checks it when shown. Git's silence prompt is
the window's (the events name no repository), so it stays window-level; the note is cleared when
the tab changes.

**The tab list, for the saving of tabs, the finder and the commands.**

- `tabs() -> Vec<TabInfo>`: `id`, `path` (the folder opened), `identity` (the top of the work
  tree once the load found it), `title`, `active`, `started`, in order. `page_at(index)`,
  `tab_index(id)`, `active_page()`.
- `add_page(path, cx) -> PageId`: a tab at the end, nothing started; shown only when there is no
  tab shown. Use it to restore saved tabs; `select_page(id, window, cx)` shows a tab and starts
  it when it was never started (`select_tab_at`, `select_next_tab`, `select_previous_tab` are
  the same for the keys).
- `open_repository(path, cx)`: switches to the tab of that repository when one is open
  (the folder or a folder inside its work tree, with no `.git` entry between them: a submodule
  or a worktree gets its own tab), else adds a tab, shows it and starts it. Nothing is loaded
  twice. Two tabs that turn out to be one repository (their identities are equal once loaded)
  become one: the newer closes and the older is shown.
  A folder with a `..` in it is never taken for a folder of an open repository (nothing is read
  to find out where it leads), unless it is the very folder a tab opened: it opens a tab, and the
  duplicate rule merges it once loaded.
- `close_tab(id, cx) -> Option<ClosedTab>` (`path` and `identity`, for the recents),
  `close_active_tab`, `show_welcome` (closes every tab), `move_tab(id, to)`. The tab shown that
  closes gives way to its right neighbour, else its left (a neighbour that was never started
  loads at the next frame); the last shows the welcome screen. Closing stops the load, the
  watcher, the worker and the left panel's Git work at once.
- Events (`TabEvent`, on the window's entity): `Opened { id, index }`, `Selected { id, index }`,
  `Closed { tab, index }`, `Moved { id, from, to }`, `Reloaded { old, new, index }` (the page of
  a tab was made again in place: Retry, or a repository that moved on disk; the tab keeps its
  place and gets a new id). The sequences, each pinned by a test in `tests/tabs.rs` or
  `tests/tabs_ui.rs`: opening a new folder is `Opened` then `Selected`; opening a folder that is
  open is `Selected` (none when it is the tab shown); closing the tab shown is `Closed` then
  `Selected` of the neighbour (only `Closed` for the last tab or a background tab); a duplicate
  found while shown is `Closed` (the newer) then `Selected` (the older); Retry on the tab shown
  is one `Reloaded` and no `Selected`; a repository that moved while its tab was in the
  background is `Reloaded` then `Selected` (the new id) when the tab is selected; the welcome
  screen is one `Closed` per tab, from the last to the first. A store that applies the events in
  order never holds an id that is gone.
- `panel_choices(cx)` and `set_panel_choices` are the window's Path or Tree choices: a change in
  the tab shown goes to the other tabs when they are shown. `remembered_folds(cx)` is what was
  folded in the left panel of every repository this run, open tabs and closed ones.

**Keys and actions.** `SelectTab(n)` (Cmd/Ctrl+1..9, a data action), `NextTab` (Ctrl+Tab),
`PreviousTab` (Ctrl+Shift+Tab), `CloseTab` (Cmd/Ctrl+W), and `OpenRepository` (Cmd/Ctrl+O, the
"+"), which adds a tab. The Mac File menu has Open Repository and Close Tab; the View menu has
Refresh, Next Tab and Previous Tab.

**Tab bar.** Tabs are as wide as their title, at most 240 px and at least 100 px; when the
minimum widths do not fit, the strip scrolls sideways (wheel or trackpad) and the window scrolls
the tab it shows into view. The tooltip is the whole path. A middle click closes a tab.

## Saving and restoring

What the window remembers between launches, in the settings file (format:
[settings-file.md](../docs/development/settings-file.md)): the open tabs and the active one, the
recent repositories, the view choices and the left panel's folds. Pure rules and data are in
`src/session/` (tested with no window); the window's side is `src/main_window/session.rs`.

- **Start.** `launch` reads the file once, before GPUI starts (one small file read), unless it is
  a `--bench` run, which reads and writes no settings (`store_for_run`). The result is
  `StartState::Restored(Box<Remembered>)`: `Remembered::new(&settings, command_line)` holds the
  `TabSet`, the `ViewSettings` and the folds, and the folder given on the command line is opened
  in addition to the saved tabs (the tab that has it when there is one) and shown. The window
  makes its pages in `MainView::new`: view choices and folds first (pages copy them), then the
  tabs with `add_page`, none started, then the active one shown. `launch` starts the history load
  of the active tab before the window opens, as it does for a folder on the command line; the
  others load the first time they are selected. A tab whose folder is gone, or is not a
  repository, is kept and shows the message page when it is started (`tests/session_missing.rs`).
  `StartState::first_path()` is the folder to load first.
- **Recents.** `MainView::recent_repositories() -> &[PathBuf]`, most recent first, at most ten, kept
  with or without a store. A repository enters when it is opened or shown and moves to the front
  when it is opened or shown again; closing its tab keeps it; the open tabs are in the list. It
  is listed by its repository (the top of the work tree once loaded). The file keeps the ones that
  are not open tabs (`Recents::tab_set`), so a start changes nothing on disk.
- **Saving.** `MainView::attach_settings(store, window, cx)` (the program does it in `wire`, once
  the window has drawn; tests use `attach_settings_with(store, writer, window, cx)` with a
  `SaveWriter` that counts). A tab event, a change of window focus, a drag of a panel
  divider, the end of a drag or a reset of a graph column edge (`ColumnsSettled`), a change of Path or Tree (`set_panel_choices`) or a choice in the diff view
  (mode, word diff, ignore whitespace, whole file) asks for a save; a pause of `SAVE_PAUSE` (0.4 s) follows; then the snapshot is taken
  on the main thread (`settings_snapshot(cx)`, the tabs, view choices and folds of the live window
  over the store's settings) and `begin_save` / `PendingSave::write` / `finish_save` run, the write on
  the background executor. `Saver` makes it one write for a burst and at most one more after a
  write in flight; a failed write is not repeated until something changes. `save_settings_now(cx)`
  is the synchronous write the quit action and the window's close call. A `MainView` with no
  store touches no file.
- **Never written.** A file of a newer format version (`SettingsStore::newer_version`) is kept as
  it is for the whole run. A file that was read but is not ours (no header, not text, over
  1 MiB) is moved aside as `settings.txt.unreadable-<UTC time>` at start, the defaults are used and
  the next save makes a new file. A file that could not be opened or read, or could not be moved
  aside, or was moved by another copy at the same moment, is left as it is and nothing is written
  in that run (`SettingsStore::is_left_alone`). Each of these gives a dismissible notice above the
  centre (`MainView::settings_notice`). A file with a header and some damaged lines is read as far
  as understood and is not moved; its damaged lines go at the next save.
- **Not seen as events.** The column widths and the folds are shared cells with no event; they
  are sampled when a write starts.

## Overlay layer and the finder

`src/overlay/` is the layer over the window; `src/finder/` is the fuzzy finder of
`docs/design/mockup/Finder.dc.html`, built on it; `src/main_window/finder_slot.rs` is the window's
side. The pattern of the layer is rule M11 of the `gpui-rules` skill.

**The layer** (`overlay::Layer`). `Layer::new(content).dim().top(px(64.)).on_dismiss(|window, cx|
..)` (`.centred()` puts the content in the middle of the window instead of at the top) draws
`deferred`, over the whole window, with an `occlude`d element: nothing behind can be clicked,
hovered or scrolled. `dim()` is the mockup's scrim (`theme::scrim()`); a press outside the content,
and Escape when no more specific Escape binding applies (`Dismiss`, key context `Overlay`), call
`on_dismiss`. `Restore::capture(window, cx, &fallback)` remembers who had the keyboard,
`restore.give_back(window, cx)` returns it (to the fallback if that holder is gone), and
`keep_focus(&handle, window, cx)` takes it back into the content when something behind took it (call
it every frame the layer is drawn). It returns what had the keyboard; give that to
`restore.hand_over(&holder)`, so the keyboard goes back there and not to a view that is gone. The
window draws the layer as a **sibling** of its shell, so the shell's own actions (Open, Close,
Refresh) are not above the layer's text box.

**Keys.** Cmd+P (Ctrl+P on Windows) is `OpenFinder`: everything in one box. Cmd+Shift+P
(Ctrl+Shift+P) is `OpenFinderCommands`: commands only. Both are bound with no key context, in
`bind_main_keys` (through `bind_finder_keys`), and handled on the window's root: the key again
closes the finder, the other key switches the mode. Inside the finder: Up and Down move the
selection and wrap at the ends (as the mockup's script does); Page Up and Page Down move a page and
stop at the ends; Enter runs the selected entry; a click on a row runs it; Escape closes at once
(the input's own Escape, which would first empty the box, is caught on the panel); a press on the
dimmed window closes. Cmd+Q still quits (it is a global action). Home and End move the caret.
Hovering tints a row and does not move the selection. Typing puts the selection on the first row
that is usable and not `current`, and scrolls to the top.

**What the finder shows.** The panel is 640 wide (the window less 32 in a narrower one), 64 from the
top. The results are at most 470 high (the window less 250 when smaller, never under two rows). Each
group has a title and a count of all its matches; at most 100 rows of a group are listed. Only the
lines in view are built, between two spacers (rule M12), so 5,000 entries cost a screenful. The
footer has the key legend and, on the right, `N results, Enter to run` (`current` and `not available
yet` say so for such a row). With nothing matching it says `Nothing matches "query"` and the hint of
the mockup. The matched characters are in the accent colour and bold. Fonts follow the system, as
everywhere in the product.

**The window's own source** (`finder::RealSource`, in `src/finder/real.rs`; every window starts with
it). The pure parts are `src/finder/sources.rs` (entries for repositories, refs and files, and the
id parser) and `src/finder/commands.rs` (the `Command` enum, which of them can run, key hints).
`entries` is asked once per open and builds from memory only: the tabs, the refs and stashes the
graph loaded, the files the right panel lists. No Git run, no file system read. Everything mode
lists the groups; Commands mode lists commands only. Ids are `repo:<page id>`, `recent:<path>`,
`ref:HEAD`, `ref:refs/heads/<name>`, `ref:refs/remotes/<name>`, `ref:refs/tags/<name>`,
`ref:refs/stash/<commit hex>`, `file:<list>:<index>:<path>` (list is `commit`, `stash`, `staged`,
`unstaged` or `untracked`) and `cmd:<name>`. `run` gets only the id, after the finder closed, so it
parses it and looks the thing up again in the state of that moment; anything gone does nothing (the
file id carries its path, so a refresh in between cannot open another file). A ref jumps through
`left_panel::jump_to_commit`, the function the left panel's click uses; a file through
`select_file_at`, `select_entry` or `choose_file`, the calls a click in the right panel makes.
Commands dispatch the real actions (Open, Refresh, FocusSearch, CloseTab, NextTab, PreviousTab,
About, Quit) or set the choice (details panel, diff layout, word diff, whitespace, Path/Tree), and
the write commands are listed greyed out and never run. A command's key hint comes from the same
constant the binding uses (`main_window::OPEN_KEY`, `NEXT_TAB_KEY`, ...);
`tests/finder_sources_tabs.rs` checks each hint against `window.bindings_for_action`. Recent
repositories come through one seam, `recent_repositories` in `real.rs`, which returns
`MainView::recent_repositories()` (the saved recents and the open tabs, at most ten; tested in
`tests/session_finder.rs`); `RealSource::with_recents` feeds another list in tests. Tests:
`tests/finder_sources_tabs.rs`, `tests/finder_sources_files.rs` and the unit tests of the two
modules; the cost of building 5,700 entries is a unit test in `sources.rs` (release only).

**The source interface** (`finder::FinderSource`, for the window's owner).

```rust
struct Real;
impl FinderSource for Real {
    // Asked once, when the finder opens; the list is kept while it is open. `main` is the window.
    fn entries(&self, mode: FinderMode, main: &MainView, cx: &App) -> Vec<Entry> {
        vec![
            Entry::new("cmd:refresh", "Refresh", Group::COMMANDS)   // id, label (matched), group
                .description("Read the repository again")
                .icon(EntryIcon::plain(Icon::Fetch))        // or EntryIcon::new(icon, colour)
                .keys(platform_keys(&["\u{2318}", "R"], &["Ctrl", "R"]))
                .kind(MatchKind::Words)                     // Name (refs), Path (files), Words
                .order(1),                                  // recency: lower first
            Entry::new("cmd:push", "Push", Group::COMMANDS).disabled(), // greyed out
        ]
    }
    // The finder has closed and the keyboard is back where it was.
    fn run(&self, id: &EntryId, main: &mut MainView, window: &mut Window,
           cx: &mut Context<MainView>) {
        match id.as_str() {
            "cmd:refresh" => window.dispatch_action(Box::new(Refresh), cx),
            _ => {}
        }
    }
}
// main.set_finder_source(Rc::new(Real));   // takes effect at the next open
```

`FinderMode::Everything` or `Commands` tells the source what to list (the source decides; the finder
only changes its placeholder and the key hint). Groups are `Group::new(number, "TITLE")`; the
finder's five are `Group::BRANCHES`, `STASHES`, `COMMANDS`, `FILES`, `REPOSITORIES` (0 to 4; the mockup had no `STASHES`, 0.6.1 added it), and a lower
number is listed first. An entry's `current` flag (`.current()`) means "this is the checked-out
branch or the open tab": the finder does not select it first. A disabled entry shows dimmed, cannot
be run by Enter or a click, and ranks below the usable ones of its group (`Candidate::tier`). The
finder itself emits `FinderEvent::Run(EntryId)` or `FinderEvent::Closed`; the window turns `Run`
into `source.run(..)` after closing the finder. Icons are `shell::left_panel::icons::Icon` (the
finder added `Search`, `Undo`, `Redo`, `StageAll`, `UnstageAll`, `Discard`, `StashPut`, `StashPop`,
`NewBranch`, `Fetch`, `Diff`, `History`, `Repo`; `Branch`, `Cloud`, `Stash`, `Tag`, `Folder` already
existed), drawn in the 30 px box of the row. Key hints are the text of each chip, one string per
key: use `platform_keys(mac, other)` to pick by platform. `MainView::use_built_in_finder_source()`
puts back the two-command source ("Open repository..." and "Refresh") that tests use.

**Cost.** Closed, the finder is a `None` in the window and a source: no entity, no matcher, no
candidate list, no drawing. Opened, it makes one entity, the query box (an entity) and one
`FuzzyMatcher` (about 135 KB), all dropped on close. The candidates borrow the labels, so a
keystroke builds one `Vec<Candidate>` again (about 40 bytes each) before the matcher runs. Tests:
`tests/finder_view.rs` (the panel), `tests/overlay_layer.rs` (the layer), `tests/finder_window.rs`
(inside the window), and the model's unit tests in `src/finder/model.rs`; `tests/finder_timing.rs`
prints the open and keystroke times with 5,000 entries (run it with `--release`).

## The About dialog

`src/about.rs` is the card (an element function) and `src/main_window/about_slot.rs` is the window's
side, on the overlay layer the finder uses (`Layer::new(card).dim().centred()`). It is reached by
the `About` action: the Mac's application menu item "About gitMedussa" (above a separator and Quit)
and the finder command "About gitMedussa" (`cmd:about`, on both systems, no key) both dispatch it,
and the root of the window handles it. Opening it closes the finder first; a second request while it
is open does nothing; `toggle_finder` does nothing while it is open. The card shows the logo, the
name, `version::version_text()` and the link text `github.com/davidbejar/gitmedussa`; a click on the
link calls `cx.open_url` with `about::REPOSITORY_URL` in `open_repository_page`, the one place that
opens it (the test platform records the address and opens nothing).

The logo is `docs/design/logo/gitmedussa-mark.svg`, painted as paths by `src/logo.rs`: a constant
table of the SVG's 35 elements on its 120 by 120 grid (fills and round-capped strokes, in the file's
order), built with the same `Op` steps as the icons (`icons::trace`) and painted by `paint_path` in
the frame. No image is decoded and no SVG renderer is linked: an `Image` of format SVG drawn with
`img` was tried first and added 1.8 MB to the release binary (GPUI's image decoders and resvg become
reachable); the paths add 16.7 KB. The mark's eyes, crossing gaps and node centres are the ground's
colour (`Ink::Knockout`), given as the card's own colour. While the dialog is closed the window
holds nothing of it: the slot is empty. Tests: `tests/about.rs` (the ways in, the content, closing,
the keyboard, the link, nothing held when closed) and the unit tests of `src/logo.rs` (a parser in
the tests reads each element of the SVG file and compares its steps, coordinates, radius, colours
and stroke width with the table exactly, in order; it fails on any command or attribute it does not
know). How the painted paths look is checked by eye only.

## Build, test and run

Run these from the repository root. You need the Rust toolchain pinned in
`.github/workflows/ci.yml` (the `RUST_TOOLCHAIN` variable).

```sh
cargo build --release     # the program lands in target/release/gitmedussa
cargo test --workspace    # headless: no window and no GPU are needed
cargo run --release -p gitmedussa
```

Set `GITMEDUSSA_DEBUG=1` to make the application print `gitmedussa: first frame presented` to the
error output when the platform has presented its first frame. GPUI only draws while the screen is
unlocked.

## Command line

The program takes these arguments; anything else is an error on stderr with exit code 2 and no
window. The bench modes are what `tools/bench/bench-mac.sh` runs; the definitions of the figures
are in [docs/benchmarks/README.md](../docs/benchmarks/README.md).

- `gitmedussa <folder>` opens the window already showing that folder (a relative folder is made
  absolute first; it is not checked here: whether it is a Git repository is for the loader to
  say). With no argument the window opens with the tabs of the last run (see "Saving and
  restoring"), or at the welcome screen when there were none. A folder is shown in addition to the
  saved tabs. The folder cannot be combined with other arguments. `GITMEDUSSA_SETTINGS_DIR`, when
  set, names the folder of the settings file instead of the user's own.
- `--version` prints `gitMedussa <version>` and exits 0 without a window.
- Every `--bench` run reads and writes no settings, whatever `GITMEDUSSA_SETTINGS_DIR` says, and
  starts at the welcome screen (or on its `--repo` folder).
- `--bench startup --out <file> [--launch-epoch-ms <n>]` opens the main window and, when the first
  frame has been presented, writes a JSON result to `<file>` and exits 0.
- `--bench idle --seconds <n> --out <file> [--launch-epoch-ms <n>]` does the same, then stays idle
  for `n` seconds before writing the result and exiting.
- `--repo <folder> --dataset <name>` may be added to a bench run (they come together, or not at all):
  the repository the scenario runs on, and the name written to the result as `dataset`, which the
  benchmark compares by (the folder is never written to a result). The dataset name is letters,
  digits, `.`, `_` and `-`. `startup` takes neither; `idle` takes them optionally; the scenarios
  `first-rows --out <file> --repo <folder> --dataset <name>` and `scroll --seconds <n> --out <file>
  --repo <folder> --dataset <name>` need them. The welcome-frame runs without a folder keep their
  names and behaviour, so iteration 0 figures stay comparable.

**Repository runs.** With `--repo` the window opens that folder exactly like a folder on the
command line: `run` turns the arguments into a start state (`BenchArgs::start_state`) and `launch`
starts the commit loader before GPUI does, so the first frame already holds the first rows. All
three repository scenarios (`bench/repo.rs`) go through one gateway. It checks that the window shows
the repository of the run, and arms three things: the first presented frame, the first presented
frame with a commit row (`GraphView::on_first_rows_presented`) and the end of the load (an
observation of the graph view, dropped when the load ends). The scenario starts when all three are in.
A scenario ends in one place, `finish_ok`, which checks the window and the load again (repository
shown, no error in its place, load `Finished`, rows equal to the total, at least one commit) before
it writes an `ok` result with `commits`, the window size, the scale factor and whether the window was
active. So a result with a dataset name is never `ok` for a welcome screen, another folder, a failed,
stopped or unfinished load: those end with status `load-failed` or `repository-not-open` and exit
code 6, or `timeout` and exit code 3 (no first rows in 45 s, no end of the load in 45 s, no end of
the scroll in `--seconds` plus 30 s). The messages of those results are fixed text; a Git error is
never copied, because it can name the folder.

- `first-rows` writes its result when the load has finished. `first_rows_since_launch_ms` is the
  launcher's clock at the end of the first frame with commit rows (the gate's figure),
  `first_rows_ms` the same moment on the process clock, `first_frame_ms` the first frame (which
  already shows rows when the first batch of the load arrived before the window opened), and
  `load_finished_ms` the moment the load was seen finished.
- `idle` with `--repo` counts its `--seconds` from the moment the rows have been presented and the
  load has finished; the script's footprint sample is taken from outside, at 25 s after launch.
- `scroll --seconds n` starts when the load has finished and drives the list for `n` seconds with
  a fixed pattern (`bench/pattern.rs`, a function of the time and the row count, so it does not depend
  on the display's frame rate): a cycle of 58 s with steady scrolling down (900 to 2,400 px/s) and up
  (2,400 px/s), three flings of 36,000 to 48,000 px/s that slow down
  with a time constant of 0.2 s, two jumps (`scroll_to_row`) to other places in the history (the
  middle, near the end, the top, ... in turn) and a pause. One step is made per frame, by re-arming
  `Window::on_next_frame` (GPUI boxes one closure per request: the only allocation of the run). The
  interval between two frame callbacks is stored in a frame log made and written to before the first
  frame (`bench/frames.rs`, 240 frames per second of room, `frames_dropped` counts what did not fit),
  and written as `frame_ms`. The run ends on the first frame at or after `n` seconds. The memory
  samples of the growth gate are the script's, from outside; the product does not read its own
  footprint.

A bench run opens the window through `open_main_window_with_options`, like a normal run. Its
`adjust` closure changes the window options before the window opens (`open_main_window_with_loader`
is the same with no change, and a normal run passes nothing). GPUI opens the window in a task of
its own, so every `open_main_window*` returns that task; its `opened` closure gets the window handle
inside that task, right after the window's first draw and before any task the open started, and
that is where the application starts the bench (`bench::start`), the Git silence watch, the
first-frame line and the diff demo (GPUI rules S9). `bench::pin_window` sets the size to exactly 1,280 by
800 logical points at a whole-point position, makes the window not resizable and lifts the 30 frames
per second cap of an inactive window (GPUI rules A9). The result records `window_width`,
`window_height`, `scale_factor`, `window_active` and `window_problem` (null, or a text when the size
differs from the pin or a `scroll` run ended with an inactive window).

If no frame is presented within 30 s (screen locked), the result has status `timeout` and the exit
code is 3; exit code 4 means the result file could not be written; exit code 6 means the repository
of a run could not be loaded or the window did not show it. A release build on Windows has
no console, so these messages are not visible there. A new scenario is a module in
`gitmedussa/src/bench/` plus one line in its `SCENARIOS` table.

The result file is a flat JSON object written by hand (`bench/report.rs`): text, whole numbers,
numbers with three decimals, `null`, and lists of numbers (`frame_ms`, one line per list, a value that
is not finite is `null`). Its fields are in
[docs/benchmarks/README.md](../docs/benchmarks/README.md).

CI also runs `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings`
on macOS (Apple Silicon), Windows x64 and Windows ARM64. The tip of every branch must pass them.

### The benchmark dataset

`tools/bench/bench-mac.sh` makes this dataset (or reuses the cached one) with
`tools/bench/prepare-dataset.sh`, in a cache folder outside the repository, and checks its head and
its commit-graph file; see [docs/benchmarks/README.md](../docs/benchmarks/README.md). By hand:

```sh
cargo run --release -p gitmedussa-testrepo -- /path/to/new-empty-folder   # synthetic-100k, about 40 s (with the long file, below)
cargo run --release -p gitmedussa-testrepo -- /path/to/folder --commits 5000 --branches 60 --tags 8 --seed 3 --no-commit-graph
cargo test --release -p gitmedussa-testrepo -- --ignored --nocapture full_synthetic_100k
```

With no option the binary builds `synthetic-100k` (100000 commits, 400 branches, 40 tags, seed 1,
commit-graph written) and prints the summary as `key: value` lines, ending with `head` and
`disk_bytes`. Exit code 2 is a usage error, 1 is a failure (for example a folder that is not empty).

The binary also adds **the long file** of the blame benchmark (library: `Options::long_file`, off in
`Options::default()` and `Options::small()`; `--no-long-file` leaves it out of the binary's output): one text
file, `src/graph/layout.rs`, of about 5,000 lines of invented code. It is created in the root commit and changed
by about one trunk commit in five (about 2,040 of the 100,000 commits, spread over the whole history, by
all 34 authors): each change replaces, inserts or deletes lines in one to three places, so the file stays
near its size. At the first change at or after three tenths of the history it is moved from
`src/core/graph_layout.rs` to `src/graph/layout.rs` with a small edit in the same commit (`git log --follow`
finds it as a rename). It rides on commits the history already makes and has a random stream of its own, so the
commit count, the graph, the refs and every author, date and message are the same with it and without it; only the
trees, and so the commit ids, differ. Only trunk commits carry it, because a merge keeps the tree of its first
parent and a change on a topic branch would never reach `main`. With it the head of `synthetic-100k` is
`55829ba2fe8ab1660d5a83b4fd5bb29541ba82ba`; without it, `8542cb6c07617ff2992d57d6dcbdb2ea58f98612` (the library's
default, pinned by a test).

`--diff-fixtures` (library: `Options::diff_fixtures`) adds two commits on top of `main` for the diff
benchmark: the first adds `bench-diff/typical.rs` (300 lines), `near-limit.rs` (10,000 lines) and
`forced.rs` (200,000 lines), the second changes about one line in fifty of each. They are written by a
second `git fast-import` after the whole history and dated far in the future (first rows), so with the
option off the repository and every commit id are exactly what they were (a test pins the head of a
small repository). With it, `synthetic-100k` becomes the 100,002-commit `synthetic-100k-diff`
(head `3d20570baf984c2e7767fbf71ed72fad22734273`; `prepare-dataset.sh --diff-fixtures`).

**The `diff` scenario** (`bench/diff.rs`): `--bench diff --out <file> --repo <folder of the diff dataset>
--dataset synthetic-100k-diff`. It goes through the same gateway as the repository scenarios, then
drives the product's own window and worker (commit selected with `GraphView::select_commit_row`, file with
`CommitDetailsPanel::select_file_at`, "Load anyway" by `DiffEvent::LoadAnyway`, close by
`MainView::clear_diff`), reads the process with `footprint` and `ps` itself, and writes the arrays of
times, the memory per cycle and the `git` child counts. It is recorded, never gated; the definitions are
in [docs/benchmarks/README.md](../docs/benchmarks/README.md). `bench/report.rs` gained a list of whole
numbers (`null` for a reading that failed).

**The `ahead-behind` and `change-to-view` scenarios** (`bench/ahead.rs`, `bench/change.rs`): both need
`--repo <folder> --dataset <name>` and no `--seconds`, go through the same gateway, and are recorded,
never gated. `ahead-behind` observes the left panel (`PanelView::tracking_outcome`, `TrackingOutcome`:
waiting, counted, failed) from the start, takes the moment the first step ends, and writes it with the step's
own time, the number of local branches that have an upstream and the step's mode. `change-to-view` never
writes to the repository: after the load it makes marks in a folder next to its result file
(`bench::change::sync_dir`), and the benchmark script's helper (`tools/bench/bench_helpers.py`) makes a new
file in a throwaway copy of the data set and publishes its clock reading; the product times the state and the
next presented frame against it. The idle processor use needs no scenario of its own: the script reads `ps`
twice during the product's `idle` scenario. See
[docs/benchmarks/README.md](../docs/benchmarks/README.md).

**The `search` and `idle-tabs` scenarios** (`bench/search.rs`, `bench/tabs.rs`, iteration 4): recorded, never
gated. Both go through the same gateway. `search` sets each of two queries on the graph view
(`set_search_query`) and polls every millisecond for `search_caught_up()`, one discarded and five timed
repetitions, clearing the query between; the queries are single-line and short (the search box alters others and
the window would redraw for ever). `idle-tabs` takes `--tab <folder>` once for each other repository
(`RepoUse::Tabs`; `BenchArgs::tabs`, `Run::tabs`; any other scenario refuses `--tab`): it opens each as
`MainView::open_repository` does, waits for its load, shows the first tab again, and is idle for `--seconds`; the
script reads the memory from outside. Neither opens a settings store. `first-rows-restored` (`bench/restored.rs`) takes `--tab` too and starts from
`StartState::Restored` built in memory (`bench::restored_state`, returned by `BenchArgs::start_state`): `--repo` is
tab 0 and the active one, each `--tab` follows; it is `first-rows` plus `tabs_open` and `tabs_started`.

Tests are written first: a commit that adds a failing test comes before the commit that makes it
pass.
