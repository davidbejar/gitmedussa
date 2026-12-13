# What is not there yet

What gitMedussa 0.5.1 does not do, the limits it has, and the known issues, grouped the way you
would look for them. Read this before you decide whether it fits your work.

gitMedussa 0.5.1 is a fast viewer and explorer of Git history. It reads repositories and never
changes them. The actions that write are planned in milestones 2 to 4 of the
[roadmap](../project/roadmap.md); the roadmap gives no dates.

## Changing a repository

None of these exists yet. The toolbar's buttons and the greyed-out commands of the command palette
show where they will be.

| Not there yet | Planned for |
|---|---|
| Stage, unstage, discard, commit | Milestone 2 |
| Create and switch branches (checkout) | Milestone 2 |
| Fetch, pull and push (signing in through your own Git) | Milestone 2 |
| Right-click actions on commits and branches: merge, rebase, cherry-pick, revert, reset, tags, editing a commit message | Milestone 3 |
| Stash, pop, apply and drop stashes | Milestone 3 |
| Dragging a branch onto another to merge or rebase | Milestone 3 |
| A merge conflict tool | Milestone 4 |
| Interactive rebase | Milestone 4 |
| Undo and redo | Not yet placed in a milestone |
| Opening a file in an external diff tool | Not yet placed in a milestone |

## Reading and finding

- The graph cannot be filtered to one branch; **Search commits** highlights matches but does not
  hide the other rows.
- The search does not look in the body of commit messages.
- Lanes are not packed tightly, so the graph can be wider than it needs to be, and messages can be
  cut short while there is empty space beside the graph. Both are open points for after
  milestone 1.
- There is no right-click menu on commits, branches, tags or tabs, and nothing can be dragged.
- Two tabs with the same folder name look the same on the tab bar (hover over a tab for its
  path).
- A folder cannot be dropped onto the window to open it.

## Diffs, history and blame

- No syntax colouring. It is planned for a later milestone, once its memory cost is measured.
- No image preview: a binary file shows its sizes and hashes.
- Files over 20,000 lines or 5 MiB (old and new together) wait for **Load anyway**; files over
  500,000 lines together or 1 GiB on one side are not compared at all.
- A file that needs a filter program (Git LFS, for example) or a custom text encoding has no diff.
- The file history and blame were tried with Git 2.54 only, not with Git 2.31.0.
- More limits of the file history are listed in [File history and blame](file-history-and-blame.md#limits).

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
  way to run them anyway. See
  [Install](install.md).
- **Windows has been tried less.** Beyond the project's automatic builds and tests, nothing of
  version 0.5.1 has been tried on a Windows PC. Earlier versions were tried there by hand:
  installing, opening a repository, search and tabs, and the dark title bar of 0.5.0. On
  Windows 10 before build 18985 the title bar may stay light. The speed and memory figures were measured on a Mac only.
- **Git is not included.** You need Git 2.31.0 or newer installed.

## Later, or not planned

- Integration with hosting services (pull requests and the like) is a later roadmap item.
- Git Flow, managing submodules, Git LFS or hooks, and profiles are not part of the plan today.

## Known issues

These are recorded in the roadmap as known issues of 0.5.1:

- A branch or tag that points at a stash's own commit makes that stash show as an ordinary commit,
  with Git's internal stash commits visible.
- An unusual stash record (a link, a special file, an oversize or malformed record) shows no stash
  rows.
- A hand-edited stash record can show a commit that no branch reaches.
- On Windows, a short (8.3) name of the `.git` folder is taken for a working file.
- A repository written to about 100 ms before it is opened is scanned once more than needed.
- On Windows, a repository folder cannot be deleted while gitMedussa has it open.
- On macOS, a Git process that cannot be stopped is given up after 30 seconds and stays until
  gitMedussa quits.
- On macOS, after a large diff closes, the memory the system reports for gitMedussa stays higher
  than before, because the system's allocator keeps freed memory for reuse. In the 0.5.1
  benchmark run on the maintainer's M1 Pro it was about 80 MB before the first diff and about 136
  to 145 MB after diffs were opened and closed.
- When the list of branches takes more than 250 ms to read as a repository opens, stashes are not
  shown until the next refresh.
- A minimised window is not refreshed until it is shown again.
- In a repository that uses Git's newer "reftable" format, a cherry-pick or revert of a single
  commit that stopped shows no "in progress" notice.
