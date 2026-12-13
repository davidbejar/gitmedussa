# Iteration 1: open a repository and the commit graph

Iteration 1 (open a repository and the commit graph, 2026-12-04, before versions) made the first working viewer. This page holds its plan and its outcome report, whole.

*Section names in this text, such as "Iteration 4" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*


**Goal.** Open a repository and see its history as a graph, fast, at 100,000 commits.

**Demo.** Open the large test repository and a real one. Scroll the graph, see branch and tag
labels, authors and avatars. Open a folder that is not a repository, and run with Git missing or too
old, and read the message.

**Mockup screen.** Main.

**Work packages.** As planned on 2026-12-04. Each package has an author and a separate reviewer;
the model and effort of each is in the table.

| Package | What it is for | Author (model, effort) | Reviewer (model, effort) |
|---|---|---|---|
| 1. Shared types | The data types that the other packages pass around. | Sonnet, high | Opus, medium |
| 2. Test repository generator | The generated 100,000-commit repository for tests and the benchmark. | Sonnet, medium | Sonnet, medium |
| 3. GPUI rules and decision records | New rules in the GPUI rules skill for the graph list, scrollbar, panels and background loading, and the 2026-12-04 decisions written into the docs. | Sonnet, high | Opus, medium |
| 4. Git engine | Find `git`, check its version (the minimum is a PROPOSAL, set here), run it safely on both systems, and give clear error messages when it is missing or too old. | Opus, high | Opus, medium |
| 5. Graph lane layout | Incremental lane layout. The probe's layout was simple and wider than GitKraken's; a better one is product work here. | Opus, high | Opus, medium |
| 6. Commit loading | Streamed, with compact storage, started alongside window start-up, so first rows come before the load ends. | Sonnet, high | Opus, medium |
| 7. Window shell | The Main mockup (tabs, toolbar, panels), the welcome screen, the folder picker and the messages. | Sonnet, high | Sonnet, medium |
| 8. Graph rows | Virtualised list, lanes, branch and tag labels, avatars, scrollbar and selection. | Sonnet, high | Opus, medium |
| 9. Benchmark extension | A repository option, per-frame timing, first rows, the five-minute scroll, and idle with a repository open. | Sonnet, high | Sonnet, high |
| 10. Wrap-up | Installers, the benchmark run, docs and the pull request. | Sonnet, medium | Sonnet, medium |

Merges of reviewed work into the iteration branch are done by Haiku, low.

**The long-lived `git` process moves to iteration 2.** It is built there together with its first
user, the commit details and diff reading. Iteration 1 reads the history with one streaming `git`
run per load, and it never writes into a repository: if the commit-graph file is missing, the
history loads slower and the application shows a hint with the Git command that creates it (see the
[architecture decisions](../../decisions/adr/0041-never-write-into-a-repository-in-milestone-1.md)).

**Risks.** GPUI ships few ready-made parts, so the graph rows and scrolling are built by hand. The
lane layout is the largest piece of design work in the milestone.

**Carried in from iteration 0.**

- An empty window already takes about 185 ms of the 300 ms first-rows gate.
- The benchmark needs a repository or dataset option in the command-line parser, an array type in
  the result writer for per-frame timing, the first-frame seam armed after rows are in the view,
  and the previous-result comparison keyed by dataset (all noted by the package f reviewer).
- The GPUI rules skill lacks rules for: pixel snapping of one-pixel lines on high-density screens,
  hit-testing inside a painted cell, throttling data from the background Git process, autoscroll
  while dragging, horizontal scroll and column resize in a uniform list, application menus, and a
  caret that stops blinking when idle.
- A panic in our own background code aborts the app under `panic = "abort"`.

## Iteration 1 outcome

Dated 2026-12-04. All ten packages are built, reviewed and merged into `iteration/1-commit-graph`.
Package 9 was built in two halves: the groundwork in parallel with the graph view (package 8), and
the repository scenarios after it.

**Official benchmark, attempt 1** ([summary](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md)).
Commit `5e81bbf`, clean working tree, on the maintainer's Mac (M1 Pro, 120 Hz display, on mains
power), dataset `synthetic-100k` (100,000 commits). Result: **PASS**, all three gates, in one
valid pass with no discarded run.

| Gate | Limit | Figure | Result |
|---|---|---|---|
| First rows drawn, warm start | under 300 ms | median 213.0 ms, worst of 10 launches 238.4 ms | PASS |
| Idle memory | under 100 MB | median 74.4 MB, worst of 3 runs 74.9 MB | PASS |
| Memory growth after five minutes of scrolling | under 10% | -0.8 % (105.6 MB at 15 s, 104.7 MB at 285 s) | PASS |

Frame timing, recorded only: 34,044 frames in the 300 s scroll, median 8.3 ms, p95 13.7 ms, p99
18.5 ms, maximum 129.4 ms; 55.2 % of frames over 8.33 ms and 1.9 % over 16.67 ms. There is no
earlier frame timing on a repository to compare with.

Compared with iteration 0 (empty window, no repository):

| Figure | Iteration 0 | Iteration 1 |
|---|---|---|
| Empty window to first frame, from launch (median) | 186.1 ms | 180.4 ms |
| Empty window to first frame, from `main` (median) | 179.9 ms | 172.2 ms |
| Idle footprint of the empty window (median) | 59.4 MB | 59.6 MB |

The load average was 12.66 at the start and 4.78 at the end. The script checks power, the screen
lock and running builds, not the load, and the roadmap sets no load limit, so the run met its
documented conditions. The footprint while scrolling swings
between roughly 99 and 113 MB, and the two growth samples fall in different phases of the 58 s
scroll pattern, so a growth figure near the limit would be noise-prone; this one is far from it.

Installers from CI for the same commit (sizes of the CI artefacts, which are zip files; 1 MB =
1,000,000 bytes): macOS arm64 `.dmg` 2.0 MB, Windows x64 setup 4.1 MB, Windows ARM64 setup 3.8 MB.
Iteration 0, same measure: 1.9, 4.0 and 3.7 MB.

Results folder: [docs/benchmarks/iteration-1/](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md).

Tried by hand by the maintainer (2026-12-04):

- On the Mac, from the dmg: start-up, scrolling, the scrollbar, window resizing, the compact layout
  and the six-column layout, and the branch and tag chips all work. The maintainer called start-up
  time, smoothness and speed "fantastic". "This folder is not a Git repository" shows for a plain
  folder.
- On Windows ARM64, from the installer: it installs and starts. The welcome screen and the folder
  picker work. With no Git on the machine, opening a folder shows "Git was not found on this
  computer". Not tried: opening a real repository on Windows, because the machine had no Git and no
  repository.
- Not exercised: the macOS "Open Anyway" path. The dmg was fetched with `gh run download`, which
  does not mark the file as downloaded from the internet. A browser download would.
- The findings of this test are in the table "Raised by the maintainer after trying iteration 1"
  under "Open points and proposals". Nothing is fixed yet.

