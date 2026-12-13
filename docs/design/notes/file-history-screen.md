# The file history screen as built (iteration 5, package 5)

This page is an as-built note: how a design decision was built, in the words written at the time. It was moved here whole from the former design decisions file (`docs/design/decisions.md`) on 2026-12-13. The decisions themselves are in the [design decision records](../../decisions/design/index.md). It covers the file history screen of iteration 5 (package 5). Records this note serves: [DES-0099: A file's history is opened from the diff header, a row icon or a three-item right-click menu](../../decisions/design/0099-history-ways-in.md), [DES-0100: A file's history starts at the commit the user came from and goes back in time, following renames](../../decisions/design/0100-history-start-point.md), [DES-0101: A "Show N later commits" line adds the file's later commits on the checked-out branch](../../decisions/design/0101-show-later-commits.md), [DES-0103: "Show in graph" closes the history and selects the commit in the graph](../../decisions/design/0103-show-in-graph.md), [DES-0105: The history screen's Diff view is the product's own diff view, with its saved choices](../../decisions/design/0105-history-diff-view.md), [DES-0127: Focusing the toolbar's search box while a file history is open closes the history](../../decisions/design/0127-search-closes-history.md). Where it says "the table above", it means the decisions of the iteration 5 interview (2026-12-11), now one record each.

What was built against the table above, and how the screen differs from the
[mockup](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/History.dc.html). Only the first list below is decided; the working choices were
made by the package's author while building, none of them was asked of the maintainer, and each can
be changed.

**Built as decided** (each point is in the table above):

- The screen takes the place of the graph, with a header and a close button, a list of commits on
  the left and the diff of the selected commit on the right, as in the mockup. Escape and the X
  close it and the graph is as it was.
- The list starts at the commit the user came from and goes back in time, newest first, following
  renames.
- "Show N later commits" is the first item of the list when the file has later commits between the
  start and the checked-out commit. A click adds them above, newest first, and the start stays
  selected. No line appears when the start is not part of the checked-out branch.
- The right side is the product's diff view with the window's saved diff choices, the size limit
  and "Load anyway", the refusal for binary files and "Ignore whitespace" (and "Compute MD5", which
  the diff view has). A strip above it names the commit and has "Show in graph".
- "Show in graph" closes the history and selects the commit in the graph.

**Working choices of the package's author** (not asked; each can be changed):

- A history is kept per tab and is not saved.
- Following renames goes on through copies too: a copy is followed to its source and its diff is
  against the source.
- The commit the user came from is selected; when it is not one of the rows (a merge that took the
  file unchanged), the first row is selected. A merge is a row when the file differs from its
  first parent, and its diff is against the first parent.
- No "Show N later commits" line appears when `HEAD` is the start, when `HEAD` names no commit
  (an unborn branch), or when the later run fails. `HEAD` is read once, when the screen opens,
  from the graph's refs; when they are not known yet, the later commits are looked for once, when
  they arrive.
- The line is not offered before the earlier run has delivered a row or has ended, so that it
  never stands alone over an empty list. A click on it selects the first row when nothing was
  selected. The list does not move when the line appears.
- The keyboard: up and down move the selection by one commit, page up and page down by a screen,
  home and end to the first and the last. They act only when the list has the keyboard; with the
  File view focused they are left to it. Leaving the toolbar's search box, the left panel's filter
  or the finder gives the keyboard back to the history, so Escape still closes it.
- A diff that the page is asked to show closes the history. "Show in graph" clears the diff that
  was under the history.
- The strip above the diff (short id, subject, author and day) is the author's design; the mockup
  has a similar strip.
- The extra row at the top ("Uncommitted changes" for package 4), the Diff / File switch and the
  header's room for the blame switches (package 6) are seams: nothing is shown until their owners
  register them.
- Every row is kept in memory, about 158 bytes for a realistic row (a path that repeats is kept
  once). That is 15.8 MB for 100,000 rows, counting the rows' chunks only: the model's other
  structures, the text cache and the screen's own memory are not in the figure.

**Differences from the mockup.** Found by reading the mockup's markup against the code; no
screenshot was compared, because capturing the screen needs the maintainer's permission each time.

| Mockup | Built | Why |
|---|---|---|
| A 36 px line "Renamed from src/net/socket.ts" after the last row where the name changes | The second line of the row says "Renamed from" or "Copied from" and the old path; and a banner "This commit renamed A to B" sits under the strip for the selected row | The list is a uniform list of one row height, which cannot hold a line of another height. The banner is the mockup's own for the selected commit |
| The strip shows "+added" and "-removed" counts, and in the File view a line label | The strip has the short id, the subject, the author and the day, and "Show in graph" | The strip is built from the row alone when the selection moves; the counts are known only when the diff has been read. Not built |
| One header over the right side | Two headers stacked: the strip, and the diff view's own file header (path, status, the option bar) | The diff view is the product's and has its own header. The strip carries the commit, the diff header carries the file |
| The close button is a drawn cross | The close button is the text character U+2715 | Not worth an icon of its own yet; the same size and place |
| The footers ("Loading older commits", "End of history") are about 36 px high | Each is one list item of the row height (54 px), with 16 px of room below the text | The list is uniform. They scroll with the list and the End key brings them into view |
| No "Show N later commits" line, no extra row | Both exist | They are decisions of 2026-12-11 that the mockup does not draw |
| The header is a grid of three columns | The header is a row with the title and the actions as two equal halves, the switch between | The same look; the layout is simpler in GPUI |

The clock icon of the header, the rename icon of the banner and the footers inside the scrolled list
were differences too, and were built as drawn.

**Open question for the maintainer** (not decided): typing in the toolbar's search box while the
history is open filters the graph underneath, which is hidden, so nothing shows the result. Should
focusing the search close the history, so that the graph and its matches are seen? Until it is
answered, the search box works as before and Escape in it gives the keyboard back to the history.
