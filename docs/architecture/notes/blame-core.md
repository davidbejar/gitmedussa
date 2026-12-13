# Blame in the core

How the core runs `git blame`, which options it pins and why, and how the blame model and parser are built (iteration 5, package 3). An implementation note: it records how the code was built and the working choices of the package's author. It is not a decision record.

Decision records that rely on it: [ADR-0026](../../decisions/adr/0026-review-every-piece-of-work-independently.md), [ADR-0054](../../decisions/adr/0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md), [ADR-0089](../../decisions/adr/0089-require-git-2-31-0.md), [ADR-0109](../../decisions/adr/0109-stream-blame-with-git-blame-incremental.md). Moved whole from "Blame in the core (iteration 5, package 3)" in the old decisions file ([source map](../../decisions/adr/source-map.md)); where it says "below" or "above", it means that file.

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
