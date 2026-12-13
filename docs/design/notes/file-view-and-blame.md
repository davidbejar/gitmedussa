# The File view and the blame as built (iteration 5, package 6)

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the File view and the blame gutter of iteration 5 (package 6). Records this note serves: [DES-0106: Blame is Git's plain blame, with "Detect moved lines" and "Detect copied lines" switches off at every start](../../decisions/design/0106-blame-switches.md), [DES-0102: The file history has one "Uncommitted changes" row at the top when the file on disk differs from HEAD](../../decisions/design/0102-history-uncommitted-row.md), [DES-0104: The file history has no syntax colours](../../decisions/design/0104-no-syntax-colours.md), [DES-0107: The history screen opens in Diff view; the menu's "File blame" opens File view with blame on](../../decisions/design/0107-history-first-view.md), [DES-0108: The File view uses the diff view's size limit, and blame starts after the text is shown and can be stopped](../../decisions/design/0108-history-large-files.md), [DES-0118: "Show blame" works from the Diff side and switches to the File side with blame on](../../decisions/design/0118-show-blame-from-diff-side.md), [DES-0125: A blame entry stays pinned at the top of the gutter when its first line scrolls off](../../decisions/design/0125-pinned-blame-entry.md), [DES-0113: Open: should the blame switches' strip stay above the lines, or go in the header?](../../decisions/design/0113-open-blame-strip-place.md), [DES-0114: Open: what should the File view show for a deleted file and for a symlink?](../../decisions/design/0114-open-deleted-and-symlink-notices.md), [DES-0115: Open: should blame colours follow the commit id, or the graph lane or the run as in the mockup?](../../decisions/design/0115-open-blame-colours-by-commit.md), [DES-0116: Open: should a change of a blame switch keep the old gutter until the new run is complete?](../../decisions/design/0116-open-keep-old-gutter.md). The numbered decisions (3, 5, 7, 8, 9) are the numbers of the iteration 5 interview of 2026-12-11. The open points at the end each have a record of their own.

What was built against the table "Iteration 5: file history and blame", and how it differs from the
[mockup](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/History.dc.html). The decisions are the maintainer's, from 2026-12-11; everything
under "Working choices" and "Differences from the mockup" is the package author's own choice. None
of it was asked of the maintainer, and each point can be changed. Found by reading the mockup's
markup against the code; no screenshot was taken or compared, because capturing the screen needs
the maintainer's permission each time.

**What it is.** The right side of the history screen has a Diff / File switch. The File side shows
the whole file at the selected commit as lines (monospace, line numbers, no colours, scrolling both
ways), or the file on disk when the "Uncommitted changes" row is selected. "Show blame" in the
header adds a gutter on the left with, at the first line of each run of one commit, the author's
initials, the author, the age, the short id and a colour band at the edge. A click on an entry
selects that commit in the list when it is one of the rows. A strip above the lines, while blame is
on, has the two switches and the progress of the run.

## The decisions, as met.

| Decision | How it is met |
|---|---|
| 3. Uncommitted changes are included | The extra row's File view is the file on disk and is blamed with the work tree as its source; lines that are in no commit say "Not committed yet". It follows the automatic refresh: when the status was read again, the file is read again, and nothing happens if the bytes are the same |
| 5. No syntax colours | The text is one colour |
| 7. Plain blame by default, two switches off at every start and not saved, results as they arrive | Blame is Git's default (the file followed across renames). "Detect moved lines" and "Detect copied lines" are off at every open, and nothing is written to the settings file. A change of a switch clears the gutter and the new run's results show as they arrive (see "Working choices" for the alternative) |
| 8. Nothing is saved, the screen opens in Diff view | The File view saves nothing: not the side, not blame, not the switches. "Show blame" is off when the screen opens (package 8 will turn it on for "File blame") |
| 9. Large files, binary files, blame after the file is shown, stop on close and on another commit | The size limit and the "Load anyway" notice are the diff view's; a binary file is refused as in the diff view. Blame starts only after the frame that shows the text was presented. Closing the screen, selecting another row, showing the Diff side, turning blame off and the Stop button each kill the `git` run (tested with a stand-in `git` that hangs) |

**Working choices of the package's author** (not asked; each can be changed):

- A row that deleted the file says "File deleted" and reads nothing. A symlink shows a notice with
  its target and no lines or blame. An empty file has a notice. A read that failed has a panel with
  the reason. Every other state of the file (binary, too large, absent, a folder, a submodule, not
  in this clone, no work tree, a filter or an encoding Git applies, not on disk, not in HEAD) has its
  own plain panel; the words are in `history/file_view/words.rs`.
- A new blame run waits 200 ms after a selection and 1 s after the automatic refresh, so that moving
  down the list or a burst of saves starts one run. A switch or "Show blame" starts at once once the
  text is shown.
- When the text changes (another row, or a refresh that finds other bytes) the gutter is cleared and
  the run starts again from nothing: old attributions never stand beside a new text.
- A change of a switch clears the gutter and shows the new run's results as they arrive. The text
  does not move and the gutter keeps its width. Only one blame model is held at a time. **The
  alternative, for the maintainer to choose:** keep the old gutter on screen until the new run is
  complete, then swap. It never shows two results mixed and never flashes, but it stays frozen for
  as long as the run takes (13.7 s with "Detect copied lines" on the measured file), and if the new run
  is stopped or fails the old gutter stands beside switches that say otherwise. The first version
  of the package was built that way; the review changed it to the words of decision 7.
- Showing the Diff side stops the run and lets the text and the blame go; showing the File side again
  reads and blames from scratch. A run that the user stopped is not resumed; "Show blame" off and on
  again starts a new one.
- A blame run that ends without covering every line is shown as failed ("The file may have
  changed"); for the file on disk the text is also read again.
- The gutter entry is shown once, at the first line of a run, as in the mockup. A long run whose
  first line is scrolled out of view therefore shows no attribution on screen. The entry is not
  pinned.
- The tooltip and the click belong to every line of a run, not only to its entry. The tooltip is the
  message, the author and the long date, the short id, and "From &lt;name&gt;" when the file had another
  name in that commit. It is built when it is shown. A click on a commit that is not a row of the
  list (the list holds only the commits that changed this file, and the blame can name another)
  does nothing.
- Colour: the band colour and the background of a run (one of two) are chosen by the commit's id,
  not by the run's number or the graph lane. A commit then has the same colours while results arrive
  and in every file. Two neighbouring commits can share a colour, so a 1 px line in the border
  colour marks the first line of every run except line 1.
- The code font is the app's monospace (Menlo, Consolas on Windows) at 12.5 px, the numbers 11.5 px,
  not the mockup's JetBrains Mono.
- Keys: when the File side is shown it takes the keyboard, so up, down, page up, page down, home and
  end scroll the text at once. Escape still closes the screen. A click on a row of the list gives
  the keyboard back to the list, whose keys then move the selection.
- A line of more than 4,096 bytes shows its first 4,096 and "... N more bytes not shown"; the width
  for the horizontal scroll counts the marker.
- Showing the File side of a screen opened in the Diff view reads the text then, not at open.
- "Show blame" is enabled on the Diff side too (changed on the maintainer's report of 2026-12-12: the
  first build followed the mockup and drew it dimmed there, which looked like a dead control). There
  it is drawn unchecked, whatever the state of blame, and a click shows the File side with blame on
  (the text is read, then blame starts as usual; the two switches stay off). On the File side it
  toggles blame as before. The box and the label are one hit area, as in the diff view's options.
  This is a working choice of the package author, not a decision of the maintainer.

## Differences from the mockup.

| Mockup | Built | Why |
|---|---|---|
| Only "Show blame" in the header | "Show blame" in the header; "Detect moved lines", "Detect copied lines", the progress sign and "Stop" in a strip of 34 px above the lines, shown while blame is on | The switches of decision 7 do not fit beside the Diff / File switch in the centre column: in the test window they overlapped it |
| (not drawn) | With "Detect copied lines" on, "Detect moved lines" is shown checked and cannot be changed | Git's copied detection includes moved detection; the two runs are the same |
| Run background alternates by the run's number; band colour by the lane | By the commit's id | The run's number changes while results arrive, which would make colours flicker |
| Runs are separated only by their background | Plus a 1 px border line above the first line of each run (not line 1) | Two neighbouring runs can have the same band and background |
| (not drawn) | Lines that are in no commit: the entry says "Not committed yet" in the muted colour, with a muted band and no avatar | Decision 3 asks for the words; the look is the author's |
| Syntax colours | None | Decision 5 |
| One mock file | A panel for each state that is not text | Not drawn |
| The gutter is a sticky column of a scrolling page | The gutter and the numbers stay in place while the text scrolls sideways; each frame builds only the lines in view | Only the visible lines can be built for a file of tens of thousands of lines |
| The hovered line | The whole run under the pointer gets a lighter background | The author's addition, as the mockup has a hover colour but no rule for it |

**Open points for the maintainer** (not decided):

- The strip's place (above the lines, instead of in the header).
- The notice for a Deleted row, and a symlink shown as a notice.
- Whether the gutter entry should stay pinned at the top of a long run.
- Colours chosen by commit id rather than by lane or run.
- Whether a change of a switch should keep the old gutter until the new run is complete (above).

**Not seen.** No screenshot, no look at the real window, no benchmark on a real repository. The
widths and colours were not looked at by eye.
(Added 2026-12-12: the File side with the blame gutter was first seen in a README screenshot taken
after the iteration; see the open points of the [iteration 5 outcome](../../project/iterations/iteration-5.md#iteration-5-outcome).)
