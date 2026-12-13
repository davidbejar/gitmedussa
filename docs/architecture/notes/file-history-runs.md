# The file history runs

The `git log` runs behind a file's history and the ancestor check, with every option explained (iteration 5, package 2). An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0047](../../decisions/adr/0047-compare-a-merge-commit-with-its-first-parent.md), [ADR-0089](../../decisions/adr/0089-require-git-2-31-0.md), [ADR-0108](../../decisions/adr/0108-read-a-files-history-with-git-log-follow.md), [ADR-0108](../../decisions/adr/0108-read-a-files-history-with-git-log-follow.md). Moved whole from "Iteration 5 (package 2): the file history runs" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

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
