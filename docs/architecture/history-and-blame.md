# File history and blame

This page describes how the file history screen and its File view work underneath. A file's
history is two `git log` runs stitched together, with extra runs to follow a file that was moved;
blame is a single incremental run that starts only once the user has stopped moving. It is for an
engineer working on these screens or on their Git runs.

## The pieces

The file history screen takes the place of the graph in a tab. It has a list of the commits that
changed one file (the *history list*). On the right it shows either the **Diff view** of the
selected commit's change to the file or the **File view**: the file as it was at that commit, with a
**blame gutter** that says who last changed each line.

The core runs and parses Git's output: `FileLogRun` in
[`file_log/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/file_log)
for the two `git log` runs, and `BlameRun` and `BlameModel` in
[`blame/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/blame).
The application crate holds the screen: its workers (`HistorySource`) in
[`history/source.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/source.rs),
the view and its list as pure state in
[`history/view.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/view.rs)
and [`history/model.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/model.rs),
and the File view with its source (`FileSource`) in [`history/file_view/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/history/file_view).

Each source sends messages over a channel that one foreground task of the view drains. The task
applies every waiting message in one update and notifies once, so a burst of batches is one change
of the list and one draw. Neither source touches GPUI, so tests replace them with a stub that sends
chosen messages.

<!-- picture: history-blame | The file history screen for a file with many commits, a commit selected, the File view shown with the blame gutter filled | alt: The file history screen with the history list on the left and the File view with its blame gutter on the right | caption: A file's history; the File view shows the file at the selected commit, with who last changed each line -->

## The history list: two `git log` runs

**The earlier history** is the commits that changed the file from the starting commit back in time,
following renames:

```text
git --literal-pathspecs -c core.precomposeUnicode=false -c diff.renameLimit=1000 log
    --no-ext-diff --no-textconv --submodule=short --root
    --diff-merges=first-parent -z --date=raw --format=%H%x00%P%x00%ad%x00%an%x00%ae%x00%s
    --name-status --no-relative --ignore-submodules=none --follow -M50% -l1000
    --end-of-options <start> -- <path>
```

**The later commits** are those that changed the file after the starting commit, up to the commit
`HEAD` named when the screen opened. Before that run, one `git merge-base --is-ancestor <start>
<head>` asks whether the start is on the checked-out branch at all. If not, no log is started, since
`<start>..<head>` would list unrelated commits and walk the whole history to do so. The log is the
same command with `--no-renames --no-follow` and the revision `<start>..<head>`. The screen offers
these rows as "Show N later commits" above the list.

The details that matter:

- **The path is treated as hostile.** It comes after `--` and is taken literally
  (`--literal-pathspecs`). It is refused before any process starts if it is not one file name:
  empty, a NUL, an empty part, `.` or `..`, and on Windows a backslash, a colon or not UTF-8.
  `-c core.precomposeUnicode=false` keeps Git on a Mac from rewriting a decomposed name into another
  file's composed one. The revision is always a 40-digit id behind `--end-of-options`.
- **`diff.renameLimit=1000` is set explicitly**, because `--follow` reads that setting and `-l1000`
  does not reach it; a repository that sets it low would otherwise lose renames.
- **Merges** are compared with their first parent (`--diff-merges=first-parent`), like the changed
  files of a commit. So a merge that brought a change to the file is a row beside the branch's own
  commit.
- **No `GIT_FLUSH=0`.** Entries are few and far apart, so Git flushes after each, and each arrives
  as soon as it is found. `git log --follow` walks the whole repository's history. The module
  documentation gives about 0.6 s in all on 100,000 commits, with the first byte after about 20 ms.
  That figure is undated and names no file; the benchmark's figures below are for one file of the
  synthetic repository, so the two do not compare directly.

### A file that moved after the start

Git follows a name back in time, never forward, so the plain later run shows a move as a deletion
of the old name. When the newest entry of a later run is a deletion, the core asks for that
commit's changed files (the same `diff-tree` run as the details panel) and looks for a rename of
this file. If there is one, it reads the later commits of the new name since the move, then lists
the move itself as `Renamed`, then the rest of the first run. So rows stay newest first and each
carries the name the file had at that time:

```mermaid
flowchart TB
    head["HEAD when the screen opened"]
    later2["Later commits of the new name: a second later run, from the move to HEAD"]
    move["The move commit, listed as Renamed (new name, old name)"]
    later1["Later commits of the old name: the first later run, from the start to the move"]
    start["The starting commit"]
    earlier["Earlier commits: the --follow run, following renames back in time"]
    head --> later2 --> move --> later1 --> start --> earlier
```

This repeats for each new name, at most 32 times (`MAX_MOVES`); each move costs one more `git` run.
A move beyond that, or a rename the commit's changed files do not show, stays a deletion.

### Batches and the main thread

A small reader thread (`file-log-reader`) reads Git's output in 64 KiB blocks into a bounded
channel of four blocks. The parser can then wait for output with a time limit, and a slow consumer
holds Git back instead of filling memory. Entries go out in batches of up to 512: the first as soon
as its first entry is parsed, then a batch whenever the parsed output is used up and the last batch
went at least 30 ms ago.

On the main thread, the `Model` keeps the rows. The selection is a commit id, never an index, so
rows can be added above it. The commit the user came from is selected when its row arrives. What
the rows cost in memory is on the [Memory](memory.md#component-sizes-measured-separately) page.

## The selected commit: two sides

When a row is selected on the Diff side, the diff is found in three steps
([`history/diff_pane.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/diff_pane.rs),
[`history/sides.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/sides.rs)):

1. The Diff view shows the file loading under the row's own header.
2. The `file-history-sides` thread walks the trees of the commit and of its first parent, folder by
   folder along the path, to find the blob and mode of each side. These are plain object reads of a
   few tenths of a millisecond each, so **one long-lived `cat-file` reader is kept per screen** and
   moving down the list starts no process per row. The walk needs no rename detection: the row's
   old path says where the file was.
3. A details worker owned by the screen's diff pane, separate from the tab's worker that follows
   the graph's selection, is asked for the diff of those two blobs. From here on it is the same code
   as a diff in the graph view, with the same limits, "Load anyway", "Ignore whitespace" and
   "Compute MD5" (see [Diffs](diff.md)).

The "Uncommitted changes" row at the top, present when the file has changes on disk, is diffed by a
`history-uncommitted-diff` thread.

## The File view and blame

The File view shows the whole file at the selected commit (or on disk) with the blame gutter at its
left. Its source does two kinds of Git work:

- **The text** is read by the `file-view-text` thread through one long-lived `cat-file --batch`,
  only while the File side is shown and let go when it is not. Only the newest request is answered.
  The text follows the Diff view's limits for binary and large files (see [Diffs](diff.md#limits)).
- **The blame** is one `git blame --incremental` on a `file-view-blame` thread, at most one at a
  time:

```text
git -c blame.showRoot=false blame --incremental --no-textconv --diff-algorithm=myers
    --indent-heuristic --no-ignore-revs-file [-M] [-C] <commit> -- <path>
```

The engine fixes the options, so the user's `blame.*` and `diff.*` settings that would change which
commit a line is blamed on do not apply, and no textconv program runs. `-M` ("Detect moved lines")
and `-C` ("Detect copied lines") are off unless the user turns them on. For the file on disk the
`<commit>` is left out, `--literal-pathspecs` is added and every filter driver is switched off;
lines not in any commit are `Attribution::NotCommitted` ("Not committed yet"). Before such a run,
the core checks three things. The path must be a regular file or a link inside the work tree, with
no link to another folder on the way. It must use no converting filter. And it must have no
`working-tree-encoding`.

### When a blame runs

```mermaid
sequenceDiagram
    participant U as User
    participant V as File view (main thread)
    participant T as file-view-text
    participant B as file-view-blame
    participant G as git
    U->>V: select a row
    V->>T: text of path at commit (request k)
    T->>G: cat-file --batch (blob)
    T-->>V: text and line starts (k)
    Note over V: draw the text, frame presented
    Note over V: wait 200 ms (SELECTION_SETTLE)
    V->>B: start blame run r
    B->>G: blame --incremental
    G-->>B: entries, in any order
    B-->>V: BlameBatch (r)
    Note over V: apply to BlameModel, gutter fills
    U->>V: select another row
    V->>B: stop run r
    B->>G: kill
    Note over V: late batches of r are ignored
```

- Blame starts only after the frame that shows the text has been presented, and after a *settle* time, a short wait so that a burst of events starts one run. The settle time is
`SELECTION_SETTLE` (200 ms) when the
  selection caused it, `REFRESH_SETTLE` (1,000 ms) when the automatic refresh did. Moving quickly
  down the list, or a burst of saves, starts one run.
- A run is stopped when the selection moves, when the Diff side is shown, when blame is turned off
  or stopped by the user, and when the screen closes. A stop that arrives before the thread has
  started `git` is remembered, and the kill runs the moment `git` starts.
- Every message carries the number of the request or run it answers, so the view ignores what a
  stopped or replaced run sent before it ended.
- Changing a switch (moved or copied lines) clears the gutter; the new run's results show as they
  arrive. One blame model is held at a time.

### The model

`git blame --incremental` reports groups of lines in whatever order it resolves them, not top to
bottom. The parser ([`blame/parser.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/blame/parser.rs))
caps a line of output, an author and a summary. `BlameModel` accepts batches in any order and
refuses an entry that does not fit the text, since the file may change between reading the text and
the blame. The parser's tables of commits and authors are held only while the run lasts.
`gutter_run` finds the entry for a line by a logarithmic search among the runs of lines.

The gutter shows one entry per run of lines from the same commit. The entry at the top of the view
is pinned, so it stays visible while its run scrolls
([`history/file_view/pin.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/history/file_view/pin.rs)).
The body builds the lines in view only. The gutter's width and the list's width are dividers.

**A difference from the graph.** Git applies the repository's `.mailmap` to blame's names whatever
`log.mailmap` says, and the engine cannot turn that off for blame. So the gutter can show a mapped
name where the graph shows the recorded one.

## Measured

From the official 0.5.1 benchmark on the reference machine (file history and blame, recorded, not
gated; medians of 3 launches; a file of 4,985 lines with 2,040 entries in its history, across a
rename, in the 100,000-commit synthetic repository):

| Figure | Median |
|---|---|
| Open request to the first history entry shown | 52.1 ms |
| Open request to the end of the list shown | 388.2 ms |
| File side request to the text shown | 51.6 ms |
| File side request to the first blame result shown (includes the 200 ms wait) | 322.9 ms |
| File side request to every line blamed and shown | 1,223.4 ms |

The memory of this scenario is on the [Memory](memory.md) page.

## Limits and open questions

- **Long histories.** `--follow` walks the whole history of the repository, and blame walks the
  file's whole history. Neither is bounded in time. Neither has been measured on a real repository
  with a very long history.
- **Moves.** At most 32 later moves are followed; a file moved and then given its old name again is
  not followed; a rename on a side branch the later run does not reach stays a deletion.
- **`.mailmap`.** Blame can show a mapped name where the graph shows the recorded one.
- **Windows.** See the [overview's limits](overview.md#limits-and-open-questions) for what has been tried on Windows. Specific here: names with a backslash or a colon, or not UTF-8, are
  refused there.