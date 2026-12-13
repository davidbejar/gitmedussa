# Implementation notes

How some decisions were built: the runs, the threads, the stop contracts, the measured costs and the working choices of each package's author. For engineers who work on that part of the code. These notes are not decisions; the decision records link to them. Statements are as of the iteration they were written; where a later check differs, a line marked "As built today" says so.

| Note | What it covers |
|---|---|
| [The Git engine's safe reads and typed runs](git-engine-safety.md) | How the Git engine reads an untrusted repository without running its programs: the filter switch-off, the work-tree rule, the typed runs and what they guarantee. |
| [The ignored-folder list and the watcher](ignored-folders.md) | How the watcher learns that the list of ignored folders must be read again, what that costs, and the two choices the maintainer confirmed on 2026-12-10. |
| [How stashes are found](stashes.md) | How the history load finds the stashes in the files and the reftable formats, and how the refresh reads the stash record. |
| [The native title bar on Windows](windows-title-bar.md) | How the dark Windows title bar is made: the system calls, when they run, the colours, Windows 10, the crates and the tests. |
| [Blame in the core](blame-core.md) | How the core runs `git blame`, which options it pins and why, and how the blame model and parser are built (iteration 5, package 3). |
| [The file history runs](file-history-runs.md) | The `git log` runs behind a file's history and the ancestor check, with every option explained (iteration 5, package 2). |
| [The file history screen](file-history-screen.md) | Where the file history screen lives, which thread runs what, how every run is stopped, and the seams later packages use (iteration 5, package 5). |
| [The File view and the blame gutter](file-view-and-blame-gutter.md) | How the File view of the history screen is built and stopped, when blame starts, and what it costs in memory (iteration 5, package 6). |
| [The "Uncommitted changes" row of the file history](uncommitted-row.md) | How the history screen shows a file's uncommitted changes, where its state comes from and how its reads are stopped (iteration 5, package 4). |
| [The right-click menu on a file](file-context-menu.md) | How the right-click menu on a file is built: the menu component, its ownership, and how "File blame" opens (iteration 5, package 8). |
| [The shared divider and the saved layout](divider-and-saved-layout.md) | How the panes are resized with one shared divider, how sizes are saved, and the settings compatibility rule (fix round 0.5.1, package 3). |
| [The side panels](side-panels.md) | How the two side panels are sized, collapsed and saved, and what was added after review (fix round 0.5.1, package 4). |
