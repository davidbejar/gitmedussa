# How stashes are found

How the history load finds the stashes in the files and the reftable formats, and how the refresh reads the stash record. An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0077](../../decisions/adr/0077-read-stashes-with-a-typed-log-run.md), [ADR-0077](../../decisions/adr/0077-read-stashes-with-a-typed-log-run.md), [ADR-0083](../../decisions/adr/0083-accept-iteration-3s-stash-behaviour.md), [ADR-0092](../../decisions/adr/0092-find-stashes-in-reftable-repositories.md). Moved whole from the "Stashes" part of "PROPOSAL, in use: iteration 3 safe reads of the work tree and the stashes" and "How the fixes package built it" in "Decisions of 2026-12-09 (iteration 3, stash gaps)" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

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
