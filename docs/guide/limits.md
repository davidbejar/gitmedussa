# What is not there yet

This page lists what gitMedussa 0.6.2 does not do, the limits it has, and its known issues, grouped
the way you would look for them. Read it before you decide whether gitMedussa fits your work.

gitMedussa 0.6.2 is a read-only viewer of Git history. It reads repositories and never changes
them. The project builds it in four **milestones**: milestone 1 is this read-only viewer and will
be version 1.0.0; milestones 2 to 4 add the actions that write. The
[roadmap](../project/roadmap.md) sets no delivery dates for them.

## Changing a repository

None of these exists yet. The toolbar's greyed-out buttons and the greyed-out commands of the
command palette show where they will be. The command palette is gitMedussa's finder (the box over
the window that jumps to a branch, a file, a repository or a command; not the macOS Finder) showing
commands only.

| Not there yet | Planned for |
|---|---|
| Staging and commit | Milestone 2 |
| Create and switch branches | Milestone 2 |
| Fetch, pull and push | Milestone 2 |
| Right-click menus and drag-and-drop for merge, rebase, cherry-pick, reset, stash and tags | Milestone 3 |
| A merge conflict tool | Milestone 4 |
| Interactive rebase | Milestone 4 |
| Undo and redo | Not yet placed in a milestone |
| Opening a file in an external diff tool | After milestone 1; no milestone chosen yet |

The design keeps **Edit commit message** in the right-click menus of commits and branches. Remotes
will be reached through your existing Git credentials and SSH keys, with no accounts or sign-in.

## Reading and finding

- Branches can be hidden or soloed ([Hide and solo branches](hide-and-solo.md)), but tags and
  stashes cannot, and the commits a tag or the checked-out commit reaches always stay. Which
  branches are hidden is not remembered when gitMedussa starts again.
- **Search commits** highlights matches but does not hide the other rows.
- The search does not look in the body of commit messages.
- Lanes are not packed tightly, so the graph can be wider than it needs to be, and messages can be
  cut short while there is empty space beside the graph. Both are open points for after
  milestone 1. The graph column grows by itself to eleven lanes; lanes further right are cut off
  until you drag the column wider.
- There is no right-click menu on tabs, and nothing can be dragged. The only right-click menus are
  on branches and commit rows (**Hide**, **Solo**, **Show all**) and on changed files.
- Co-authors are the names of the `Co-authored-by:` lines in the final block of trailers of a
  commit message, each name once, and only that block counts. A message over 256 KB names none.
  They show in the tooltip of the commit's circle (at most eight names) and in the details panel
  (at most 30); a merge commit and a stash have no such tooltip.
- A comparison of several commits is always from the oldest to the newest end; the
  **Uncommitted changes** row cannot be one of them.
- Two tabs with the same folder name look the same on the tab bar (hover over a tab for its
  path).
- You cannot drag a folder onto the window to open it.

## Diffs, history and blame

- A diff shows one file at a time. There is no view of all the changes of a commit in one scroll.
- History and blame open only from a list of changed files. To blame a file that the selected
  commit did not change, first select a commit that changed it.
- No syntax colouring. It is planned for a later milestone, once its memory cost is measured.
- No image preview: a binary file shows its sizes and hashes.
- Files over 20,000 lines or 5 MiB (old and new together) wait for **Load anyway**; files over
  500,000 lines together or 1 GiB on one side are not compared at all.
- A file that needs a filter program (Git LFS, for example) or a custom text encoding has no diff.
- The file history and blame were tried with Git 2.54 only, not with Git 2.31.0.
- More limits of the file history are listed in [File history and blame](file-history-and-blame.md#limits).

Size limits are written in MiB and GiB, binary units (1 MiB is 1,048,576 bytes). Measured memory is
written in MB, as the project's measurements record it.

## Look and comfort

- Dark theme only. A light theme is not planned.
- No settings screen, no choice of font or font size, and no zoom.
- Avatars are initials; no pictures are downloaded.
- English only. Screen readers are not supported, and supporting them is not a goal of the project.

## Repositories it will not open or watch

- Repositories that use SHA-256 object names are refused.
- A repository folder owned by another user account is refused by Git until you mark it as safe
  (gitMedussa shows the command).
- Folders on network drives are not watched for changes: use **Refresh**.

## Systems and installers

- **macOS**: Apple Silicon Macs with macOS 27 or later only. Intel Macs are not supported.
- **Windows**: x64 and ARM64 PCs.
- **Linux**: not supported.
- **Unsigned installers.** The installers are not signed by a registered publisher, so macOS and
  Windows warn on first use. Windows' Smart App Control, when it is on, blocks them and offers no
  way to run them anyway. See [Install](install.md).
- **Windows has been tried less.** Version 0.6.2 was built and tested automatically on Windows,
  but nothing added in 0.5.0, 0.5.1, 0.6.0, 0.6.1 or 0.6.2 has been tried there by hand, apart from the dark
  title bar. That includes the file history and blame, the resizable panels and their shortcuts,
  and comparing commits, hiding and soloing branches and the new graph keys. Earlier
  versions were tried by hand on Windows: on 2026-12-04 an early build installed and started on
  Windows ARM64, and its welcome screen, its folder picker and its "Git was not found" message
  worked; on 2026-12-10 gitMedussa opened a repository of 1,334 commits; on 2026-12-11 the search
  and the tab names of 0.4.1 worked; on 2026-12-12 the dark title bar of 0.5.0 was seen.
- **The 0.6.2 window on Windows has not been seen on a screen.** Not looked at: the window's border at 125, 150 and 175 % display
  scaling, Windows 10, a taskbar at the top or left of the screen (the window can start in another place than in 0.6.1), and small
  displays.
- **The Windows title bar.** On Windows 10 before build 18985 the title bar may stay light.
- **Measurements.** The speed and memory figures were measured on a Mac only.
- **Git is not included.** You need Git 2.31.0 or newer installed.

## Later, or not planned

- Integration with hosting services (pull requests and the like) is a later roadmap item.
- Git Flow, submodule management, Git LFS support, Git hooks and profiles are not part of the plan today.

## Known issues

Known issues in 0.6.2, the ones you are most likely to meet first:

- When the list of branches takes more than 250 ms to read as a repository opens, stashes are not
  shown until the next refresh.
- A branch or tag that points at a stash's own commit makes that stash show as an ordinary commit,
  with Git's internal stash commits visible.
- On Windows, a repository folder cannot be deleted while gitMedussa has it open.
- On macOS, a Git process that cannot be stopped is given up after 30 seconds and stays until
  gitMedussa quits.
- An unusual stash record (a link, a special file, an oversize or malformed record) shows no stash
  rows.
- A hand-edited stash record can show a commit that no branch reaches.
- A repository written to about 100 ms before it is opened is scanned once more than needed.
- In a repository that uses Git's newer "reftable" format, a cherry-pick or revert of a single
  commit that stopped shows no "in progress" notice.
- Scrolling a very large history has a slightly larger share of slow frames than in 0.5.1 at the
  default window size. This was seen in one measurement and not proven on the real window; see
  [Frame timing](../project/iterations/iteration-6.md#frame-timing). The measurement of 0.6.1 shows
  the same gap. In 0.6.2, 0.2 % of the frames of the five-minute scroll took over 16.67 ms (0.5 % in
  0.6.1), but the newer GPUI can put a frame off, so the two are not strictly comparable.
- A long branch or tag name is cut in the middle in the Branch/tag column, and a single cut name has
  no tooltip that shows it whole. The width of the text is estimated, so a name of many wide capital
  letters can still show two ellipses.
- When the display scale is 125 % or 175 %, the tooltip of an avatar can show the neighbouring row's
  author far down a long list.
- On the "Uncommitted changes" row the three column lines have a gap right of the graph. At some
  scroll positions a piece of a line can be one device pixel off.
- The right-click menu on a commit row does not change the selection, opens nothing while the graph
  is being rebuilt, and is not on the "Uncommitted changes" row or on a stash. A menu left open
  while the repository refreshes can list a branch that is gone; its lines then do nothing.
- With a repository open, gitMedussa uses about 14 MB more memory at rest than 0.6.1 did (94.0
  against 80.1 MB, worst run of the benchmark on one Mac): the window now usually keeps a third
  drawing buffer. See [Memory](../architecture/memory.md).
- Two more, technical ones are in the reference below.

## Reference: technical known issues

- On Windows, a short (8.3) name of the `.git` folder, the old DOS-style form of a file name, is
  taken for a working file.
- On macOS, after a large diff closes, the memory the system reports for gitMedussa stays higher
  than before, because the memory allocator keeps freed memory for reuse. In the project's
  benchmark run of 2026-12-13 on an Apple M1 Pro, the footprint was 80.2 MB before the first diff,
  and 136.0 to 144.9 MB after diffs were opened and closed five times. The method is in
  [Performance](../performance/overview.md).
