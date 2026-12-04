# Roadmap

Written on 2026-12-03 from an interview with the maintainer. It follows the
[architecture decisions](architecture/decisions.md) and the approved
[design](design/decisions.md), and it says in what order the product is built and how each stretch
of work runs.

Two words are used with care. A **PROPOSAL** is something this document suggests and the maintainer
has not confirmed. **TO VERIFY** marks a fact reported to us that nobody has checked yet. The last
section collects both, with the place where each gets settled.

## Milestones

The product is built in four milestones. Milestone 1 ends with an application the maintainer tries
on the Mac and in the Windows virtual machine. The mockup screens are the approved designs in
[docs/design/mockup](design/mockup/README.md).

| Milestone | Content | Mockup screens it implements |
|---|---|---|
| 1. Read-only viewer | Open a repository. Commit graph with branches and tags. Commit details. Diff views: unified, split, inline and word-level changes. Left panel: local branches, remotes, tags and stashes, where a click jumps to the item in the graph. Uncommitted changes shown read-only: a work-in-progress row, the changed files and their diffs, no staging. Automatic refresh when the repository changes on disk (file watching, incremental, no full reload). Search and filter of commits by message, author and hash. Fuzzy finder. Repository tabs remembered between launches. File history and blame. | Main (without the staging form), Diff, History, Finder (read-only commands) |
| 2. Writing | Stage, commit, create and switch branches, fetch, pull, push. | Main (staging area and commit form) |
| 3. Right-click and drag-and-drop | Merge, rebase, cherry-pick, reset, stash and tags, from menus and by dragging. | Menus |
| 4. Conflicts and rebase | Merge conflict tool and interactive rebase. | MergeTool, Rebase |

File history and blame were first placed in milestone 4 and moved into milestone 1: they only read.

The command palette in the Finder mockup also lists commands that write, such as stage all, discard,
stash, pop stash and fetch. Each of those arrives with the milestone that adds the action.

Syntax colouring in diffs is not in milestone 1. It is a later milestone, and it is measured against
the memory budget before it is adopted.

The probe code under `spikes/` is reference only. The product starts clean and test-first.

## How an iteration runs

Milestone 1 is built in six iterations. An iteration is one whole feature, not a thin slice. Inside
it the work is still cut into small chunks, so that several subagents can work at once, each with
the model and reasoning effort that suits its chunk.

1. **Explain.** The main agent explains the iteration's work packages: what each is for, how it
   will be built, and which model and effort its subagent gets. The maintainer asks questions. A
   question about starting is not a go.
2. **Go.** The maintainer gives an explicit go. One go covers one whole iteration as explained, and
   nothing beyond it.
3. **Iteration branch.** The main agent cuts `iteration/<n>-<short-name>` from main, for example
   `iteration/0-foundations`.
4. **Parallel work.** Subagents work on small branches off the iteration branch, each in its own git
   worktree, so that two of them never share one checkout. Work that depends on other work waits.
   The convention is in [parallel work](development/parallel-work.md).
5. **Independent review.** Every piece of work is reviewed by a second subagent that did not write
   it. Sensitive code (credentials, SSH keys, tokens, destructive Git operations) keeps the stricter
   rule: Opus writes it, tests first, and a separate reviewer checks it.
6. **Merge into the iteration branch.** A subagent merges reviewed work into the iteration branch.
   Nothing is merged into main at this stage.
7. **Park and continue.** The main agent works independently for long periods. It does not stop to
   ask while other work can go on: it takes the conservative choice, or leaves that piece, and lists
   the question or assumption for the end-of-iteration report. It stops only for something risky or
   irreversible, or when nothing else can move.
8. **Installers.** Every iteration ends with a runnable application on both systems, built by CI as
   installers: a `.dmg` for macOS and a Windows installer for x64 and for ARM64. They are unsigned.
9. **Benchmark.** The main agent runs the benchmark on the maintainer's Mac (see the next section)
   and the figures are recorded in the repository.
10. **One pull request.** The maintainer gets one pull request from the iteration branch into main,
    with the report below and builds to try. The maintainer merges it, and starts the next iteration
    with an explicit instruction.

### The end-of-iteration report

The pull request description carries:

- a summary of what was built;
- a demo checklist for the maintainer, for the Mac and for Windows;
- the installers, with where to download them;
- the benchmark figures against the gates, and against the previous iteration;
- the parked questions and assumptions, each with the choice that was taken;
- a table of the subagents used: task, model, effort, tokens and duration, since this repository
  shows how the work is done.

## Speed gates and the benchmark

Speed outranks everything else in this project, so each iteration is measured against fixed gates.
They are the probe pass marks of [2026-11-30](architecture/decisions.md) that the maintainer kept.
The data is the synthetic 100,000-commit repository, on the maintainer's Mac.

| Gate | Limit |
|---|---|
| First rows drawn, warm start | under 300 ms |
| Idle memory | under 100 MB |
| Memory growth after five minutes of scrolling | under 10% |

Frame timing is recorded and reported. A clear drop from the previous iteration is flagged in the
report, but it does not fail an iteration. The maintainer set the two frame-timing marks aside for
GPUI on 2026-12-02.

There are no timing checks in CI. CI builds and tests. The main agent itself runs one benchmark
script on the Mac at the end of each iteration, and the figures are committed to the repository
(PROPOSAL: under `docs/benchmarks/`; settled in iteration 0, package f).

### Three attempts

If a gate is missed, the iteration is retried. Each attempt's figures and what was tried are
recorded. After three failed attempts the figures for that iteration become recorded, not gated, and
the maintainer decides what to do.

### Conditions for a run

- It runs as soon as the iteration's work is done.
- The machine is kept awake with `caffeinate`, display included, so the screen does not lock by
  itself.
- The Mac is on mains power.
- No builds run at the same time.
- Nothing uses `osascript`: it raises permission dialogs.

GPUI stops drawing when the window is not visible, which includes a locked screen (see
[spikes/probe-gpui/NOTES.md](../spikes/probe-gpui/NOTES.md)). If the screen is locked anyway, or the
Mac is on battery, the run waits and the report says so.

## Milestone 1, iteration by iteration

### Iteration 0: foundations

**Goal.** A project that builds, tests and packages itself on both systems, and the tooling that
lets many subagents work at once without trampling each other.

**Demo.** Install the `.dmg` or a Windows installer from CI and open an empty window carrying the
product name. Read the CI results for the three targets. Read the trial report on the component
library.

**Mockup screen.** None.

**Risks.**

- The component trial changes which GPUI the product pins, and the agent skills depend on that pin.
  That is why it goes first.
- Windows installers for ARM64 may need a different tool from x64.
- Parallel subagents on one machine are unproven here. A shared checkout already put a commit on
  the wrong branch on 2026-12-01.

**Work packages.** The model and effort columns are proposals, confirmed when the iteration is
explained.

| Package | What it is for | How | Model and effort | Runs in parallel with | Reviewed by |
|---|---|---|---|---|---|
| a. Component trial | Decide whether to use the `gpui-component` library (Longbridge) for UI parts, or build them. | A tiny window in `spikes/trial-gpui-component/` using the library's text input, menu, scrollbar and virtual list. Measure start-up, idle memory and binary size against `spikes/probe-gpui` with the existing harness method. Build for Windows x64 and ARM64 with the static C runtime. List which parts the library really has, in a short written report. This is the last probe: the spike exception to test-first applies, and `spikes/` is frozen after it. | Sonnet, high | Nothing. It goes first and alone. | A separate Sonnet, medium (PROPOSAL) |
| b. Parallel-work proof | Show that parallel work in this repository is safe, and what it costs. | Two subagents work at once in separate git worktrees. Decide whether they share one cargo build cache or keep separate ones, with build time and disk use measured. | Sonnet, medium | Nothing. It follows a. | A separate Sonnet, low (PROPOSAL) |
| c. Project skeleton | The base every later package builds on. | A Cargo workspace and an empty GPUI window with the product name, test-first from the first line. CI on macOS arm64, Windows x64 and Windows ARM64 runs the format check, clippy with warnings as errors, and the tests. Static C runtime on Windows. The crate layout is a PROPOSAL, shown in the iteration's explanation. | Sonnet, high | e | A separate Sonnet, high (PROPOSAL) |
| d. Installers in CI | Every iteration ends with something installable. | A `.dmg` and a Windows installer for each of x64 and ARM64, as CI build artifacts, unsigned. Installer technology is a PROPOSAL to be compared in this package, for example WiX MSI against Inno Setup. Windows ARM64 support of each is TO VERIFY. Needs c's skeleton. | Sonnet, medium | f | A separate Sonnet, medium (PROPOSAL) |
| e. Agent tooling | Give subagents the GPUI knowledge that the documentation lacks. | Vendor the Zed GPUI test skill, after checking its licence in the Zed repository itself: that repository mixes licences, this project is GPL-3.0, and so far it was read only through a mirror. If the licence does not allow copying, write our own and say so. Write the project GPUI rules skill, with each rule checked against the pinned GPUI source. The maintainer installs the rust-analyzer plugin (the command is reported as `/plugin install rust-analyzer-lsp@claude-plugins-official`, TO VERIFY; it needs the `rust-analyzer` rustup component). Needs a's outcome, because the rules are checked against the GPUI that gets pinned. | Sonnet, high | c | Opus, medium |
| f. Product benchmark | One repeatable way to measure the gates. | Bench modes in the product, and one Mac script that waits for the run conditions, keeps the machine awake, runs, and writes results into the repository (PROPOSAL: `docs/benchmarks/`). The harness under `spikes/measure/` measures the probes only and stays reference. Needs c's skeleton. | Sonnet, high | d | A separate Sonnet, high (PROPOSAL) |

**Order.** Package a runs first and alone. It decides which GPUI snapshot the product pins: the
library reportedly pins its own from crates.io (`gpui-pre =0.3.15`, TO VERIFY), while the probe used
a Zed git commit. Package b follows. Then c and e run together. Packages d and f need c's skeleton
to exist, so they start once c is merged into the iteration branch, and run together.

**The trial's rule.** PROPOSAL for "small cost": at most about 10 MB more idle memory, 30 ms more
start-up and 5 MB more binary than the probe. The library is adopted only if it stays inside those
limits. Outside them, the main agent recommends and the maintainer decides at the end of iteration
0. The skeleton proceeds without the library meanwhile.

### Iteration 0 outcome

Dated 2026-12-03. All six packages are reviewed and merged into `iteration/0-foundations`.

- **a. Component trial.** The trial is in `spikes/trial-gpui-component/`. Against an empty GPUI
  window, `gpui-component` is outside all three proposed limits: about +177 ms start-up, +11 to
  17 MB idle memory and +12.7 MB stripped binary. The skeleton was built without the library, on
  Zed's GPUI. Whether to adopt the library is still open for the maintainer. (Settled on 2026-12-04:
  not adopted, see the [architecture decisions](architecture/decisions.md).)
- **b. Parallel work.** [parallel-work.md](development/parallel-work.md): one git worktree per
  actor, separate build folders, at most two builds at once.
- **c. Skeleton.** The Cargo workspace and its crates (see [crates/README.md](../crates/README.md)),
  an empty window with the product name, and CI on macOS arm64, Windows x64 and Windows ARM64.
- **d. Installers.** A `.dmg` and Inno Setup installers for Windows x64 and ARM64, built by CI;
  see [packaging.md](development/packaging.md).
- **e. Agent tooling.** The two skills under `.claude/skills/` (`gpui-rules`, `gpui-test`);
  see [agent-tooling.md](development/agent-tooling.md).
- **f. Product benchmark.** Bench flags in the product, the script and analyser in `tools/bench/`,
  results and rules in [docs/benchmarks/](benchmarks/README.md).

**Official benchmark, attempt 1** ([summary](benchmarks/iteration-0/attempt-1-20261203T113806Z/summary.md)).
On the maintainer's Mac (M1 Pro, 120 Hz display, on mains power). Result: nothing gated yet. All
three gates are "not measurable yet": they need the 100,000-commit repository and scrolling, which
arrive in iteration 1. Recorded figures for the empty window, not gates:

| Figure | Median | Range |
|---|---|---|
| Empty window to first frame, from launch | 186.1 ms | 162.5 to 188.7 ms |
| Empty window to first frame, from the first statement of `main` | 179.9 ms | 156.8 to 182.8 ms |
| Idle physical footprint | 59.4 MB | 59.4 to 59.5 MB |

The load average was 8.07 at the start and 3.81 at the end.

### Iteration 1: open a repository and the commit graph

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
[architecture decisions](architecture/decisions.md)).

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

### Iteration 1 outcome

Dated 2026-12-04. All ten packages are built, reviewed and merged into `iteration/1-commit-graph`.
Package 9 was built in two halves: the groundwork in parallel with the graph view (package 8), and
the repository scenarios after it.

**Official benchmark, attempt 1** ([summary](benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md)).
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

Results folder: [docs/benchmarks/iteration-1/](benchmarks/iteration-1/attempt-1-20261204T080852Z/summary.md).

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

### Iteration 2: commit details and the diff views

**Goal.** Select a commit and see exactly what it changed.

**Demo.** Click a commit: author, date, message, parents and the changed files appear. Open a file
and switch between unified, split and inline views, with word-level changes highlighted.

**Mockup screens.** Main (right panel) and Diff.

**Work packages.** As planned on 2026-12-04. Each package is written by one subagent and reviewed
by a second, independent subagent, which also merges it into the iteration branch.

| # | Package | Author | Reviewer |
|---|---|---|---|
| 1 | Record the decisions | Haiku, low | Sonnet, low |
| 2 | Open `git` process: a long-lived `git cat-file --batch` per repository, and a safe command builder for diff-related runs | Sonnet, high | Opus, high |
| 3 | Changed files of a commit: status, renames, lines added and removed per file; first parent for merges; root commit | Sonnet, medium | Sonnet, medium |
| 4 | Diff engine (core): line diff with `imara-diff`, hunks with context, ignore whitespace, binary detection, size limit, streamed MD5 | Sonnet, high | Sonnet, medium |
| 5 | Word-level changes | Sonnet, high | Sonnet, medium |
| 6 | Copy button, used on the commit-graph hint and on the commit hash | Sonnet, low | Sonnet, medium |
| 7 | Commit details panel | Sonnet, high | Sonnet, medium |
| 8 | Diff view: unified, split, inline | Sonnet, high | Sonnet, medium |
| 9 | Very large diffs | Opus, medium | Opus, medium |
| 10 | Open and close a repository | Sonnet, medium | Sonnet, medium |
| 11 | Windows program icon | Sonnet, low | Sonnet, medium |
| 12 | Diff benchmark (recorded, not gated) | Sonnet, medium | Sonnet, medium |
| 13 | Close-out: benchmark, roadmap outcome, pull request | Sonnet, low | Sonnet, medium |

**Decisions for this iteration (2026-12-04).**

- Also in this iteration: the Windows program icon (with a smoke-test check) and opening another
  repository in the same window.
- Opening another repository: File > Open Repository menu, Cmd+O / Ctrl+O, the "+" beside the tab,
  and "Close repository", which returns to the welcome screen. Tabs stay in iteration 4.
- Graph layout tuning (messages cut short, lanes wider than needed) is not in iteration 2: it comes
  after milestone 1.
- Commit-graph hint: a copy button only. gitMedussa does not run the command; milestone 1 stays
  read-only.
- Stage, Discard, hunk and line controls on a commit's diff are drawn disabled.
- "Ignore whitespace" is in iteration 2.
- A merge commit is compared with its first parent.
- The file list has both Path and Tree views, with the switch.
- Binary files and images: a message with the old and new size and the Git hash of each side; MD5
  is computed on a click ("Compute MD5"). No image preview yet.
- Very large diffs are not loaded until the user chooses "Load anyway".
- Panel extras: click a parent to jump to it; copy the hash; lines added and removed per file.
  Keyboard up/down in the file list was not chosen.
- View choices (diff mode, word diff, ignore whitespace, Path/Tree) are remembered until the program
  quits. Remembering across restarts comes in a later iteration.
- The diff benchmark is measured and recorded only, not gated.

**Assumptions, proposals the maintainer can change.**

- Large diff limit: 20,000 lines or 5 MB.
- The changed-file list uses one short `git` run per selected commit (about 9 ms on the macOS CI
  runner, about 16 ms on the loaded Mac, 34 to 46 ms on Windows, per `spikes/git-cost/README.md`),
  because the long-lived form has no end-of-reply mark. File
  contents go through the long-lived process. The diff benchmark measures this.
- Escape or a close button closes the diff.
- New dependencies: `imara-diff`, an MD5 crate, and a build-time Windows resource crate.
- Left for iteration 3 (uncommitted changes): the check that the work tree is the opened folder or
  an ancestor of it, and replacing the undocumented `GIT_IMPLICIT_WORK_TREE` with `--bare`.

**Risks.** Large diffs are the likeliest cause of a memory-growth gate miss.

### Iteration 3: left panel, uncommitted changes, automatic refresh

**Goal.** Navigate by branches, tags and stashes, see the uncommitted state, and keep the view
current without reloading it.

**Demo.** Click a branch, tag or stash in the left panel and the graph jumps to it. Edit a file in
another program and watch the work-in-progress row and its diff change, with no reload.

**Mockup screen.** Main (left panel and work-in-progress row).

**Main work packages (indicative; the detailed table comes when this iteration is explained).**

| Package | Model and effort |
|---|---|
| Left panel: local branches, remotes, tags and stashes, with counts. | Sonnet, high |
| Click to jump to the item in the graph. | Sonnet, medium |
| Uncommitted changes: the work-in-progress row, changed files and their diffs, read-only. | Sonnet, high |
| File watching with incremental update of refs and graph. | Opus, high |
| Test: change the repository on disk and check the view updates without a full reload. | Sonnet, high |

**Risks.** Watching a repository is different on macOS and on Windows, and a burst of events (a
checkout, a rebase run elsewhere) must not cause a storm of reloads.

### Iteration 4: search and filter, fuzzy finder, repository tabs

**Goal.** Find things quickly and come back to the same place.

**Demo.** Search commits by message, author and hash. Open the fuzzy finder, and the command palette
with read-only commands. Open several repositories in tabs, quit, and find them again at the next
launch.

**Mockup screen.** Finder. The command palette arrives here with read-only commands only
(PROPOSAL).

**Main work packages (indicative; the detailed table comes when this iteration is explained).**

| Package | Model and effort |
|---|---|
| Commit search and filter by message, author and hash, fast at 100,000 commits. | Sonnet, high |
| Fuzzy finder. | Sonnet, high |
| Command palette with the read-only commands. | Sonnet, medium |
| Repository tabs. | Sonnet, high |
| Saving and restoring the open tabs between launches. | Sonnet, medium |

**Risks.** Search over 100,000 commits must not hold memory beyond the budget or block drawing.

### Iteration 5: file history and blame

**Goal.** Answer "when was this introduced, and by whom".

**Demo.** Pick a file and see its history. Open blame and see, for each line, the commit and author
that last changed it, and jump from there to the commit.

**Mockup screen.** History.

**Main work packages (indicative; the detailed table comes when this iteration is explained).**

| Package | Model and effort |
|---|---|
| File history through the open `git` process, following renames. | Sonnet, high |
| Blame data: reading and parsing the blame output. | Sonnet, high |
| History and blame views per the mockup. | Sonnet, high |
| Jump from a blamed line or a history entry to its commit in the graph. | Sonnet, medium |

**Risks.** Blame on a long file with a long history is slow in Git itself; the view must show
partial results while it waits.

### After iteration 5

Milestone 1 is complete. The maintainer tries it on the Mac and in the Windows virtual machine
before milestone 2 is planned.

## Milestones 2 to 4

These are in outline only and are detailed after milestone 1, when its lessons are known.

**Milestone 2** adds writing: staging, commit, create and switch branches, fetch, pull and push.
Push and pull handle credentials, so the Opus rule for sensitive code applies heavily from here
on.

**Milestone 3** adds the right-click menus and drag-and-drop for merge, rebase, cherry-pick, reset,
stash and tags. Reset, discard and force push are destructive, so they follow the same rule.

**Milestone 4** adds the merge conflict tool and interactive rebase, the two largest pieces of
interface after the graph.

## Known risks carried in

- GPUI ships few ready-made parts and is documented mostly by its source. The probe built its own
  text input, menus, scrollbar and diff view.
- Frame timing in the probe was below the original marks. It is recorded each iteration but does not
  gate.
- Windows was only smoke-tested, never measured. Windows numbers from the virtual machine are
  indicative only.
- Parallel subagents on one machine are unproven here.
- Unsigned installers trigger operating-system warnings on both systems.

## Open points and proposals

Settled in iteration 0:

| Point | Settled as | Where |
|---|---|---|
| Benchmark results location | Under `docs/benchmarks/` | [docs/benchmarks/](benchmarks/README.md) |
| Shared or separate cargo build cache between worktrees | Separate per worktree | [parallel-work.md](development/parallel-work.md) |
| The Zed GPUI test skill's licence | Allowed vendoring (GPL-3.0-or-later, inferred from the repository's statements) | [agent-tooling.md](development/agent-tooling.md) |
| The rust-analyzer plugin command | Confirmed by reading, not yet run. Installing it is the maintainer's step: `rustup component add rust-analyzer`, then `/plugin install rust-analyzer-lsp@claude-plugins-official` at user scope | [agent-tooling.md](development/agent-tooling.md) |
| `gpui-component` pins `gpui-pre =0.3.15` | Verified | `spikes/trial-gpui-component/NOTES.md` |
| Windows ARM64 support of the installer tool | The ARM64 setup installs and uninstalls on a native ARM64 CI runner | [packaging.md](development/packaging.md) |

Settled before iteration 1 (the interview of 2026-12-04):

| Point | Settled as | Where |
|---|---|---|
| Adopt the component library or build our own parts | Built by us on Zed's GPUI; `gpui-component` is not adopted | [architecture decisions](architecture/decisions.md) |
| The GPUI pin | Stays on Zed commit `7ac54b354902618be46dccf90c06edffdf0b87dd` | [architecture decisions](architecture/decisions.md) |
| Writing to a repository in milestone 1 | Never. A missing commit-graph file means a slower load and a hint with the Git command | [architecture decisions](architecture/decisions.md) |
| When the long-lived `git` process is built | Iteration 2, with its first user | [architecture decisions](architecture/decisions.md) |
| Exceptions to test-first | Code that GPUI's test platform cannot observe, listed in each end-of-iteration report | [CLAUDE.md](../CLAUDE.md) |
| Commit order, avatars, how a repository is opened, what the iteration 1 window draws | See the design decisions | [design decisions](design/decisions.md) |

Still open, for the maintainer:

| Point | Where it gets settled |
|---|---|
| PROPOSAL, in use: minimum Git version 2.31.0 (see the [architecture decisions](architecture/decisions.md)) | The maintainer confirms |
| Syntax colouring in diffs: which later milestone, and whether it fits the memory budget | After milestone 1 |
| PROPOSAL, in use: crate layout (`gitmedussa-core`, `gitmedussa`) | The maintainer confirms |
| PROPOSAL, in use: macOS bundle identifier `io.github.davidbejar.gitmedussa` and minimum macOS 12.0 | The maintainer confirms |
| PROPOSAL, in use: Windows installer technology, Inno Setup 6, chosen by package d | The maintainer confirms |
| PROPOSAL, in use: graph layout switch and benchmark window rules (see the [architecture decisions](architecture/decisions.md)) | The maintainer confirms |
| The app icon's tile | The maintainer |
| PROPOSAL: the model, effort and reviewer for each package | Each iteration's explanation |
| PROPOSAL: command palette with read-only commands in iteration 4 | Iteration 4 explanation |

Raised by the maintainer after trying iteration 1 (2026-12-04):

| Point | State | Where |
|---|---|---|
| Copy button on the commit-graph hint | In iteration 2 (decided 2026-12-04) | Iteration 2 above |
| Letting gitMedussa run `git commit-graph write --reachable` itself, from a button on the hint | DECIDED 2026-12-04: no. Copy button only; milestone 1 stays read-only. | [architecture decisions](architecture/decisions.md) |
| The Windows program has no embedded icon: the Start menu, the taskbar and the title bar show a generic icon. The installer file has the icon, the executable does not (there is no Windows resource build step), and the CI smoke test only checks that the shortcut exists. Wrong since iteration 0. | DECIDED 2026-12-04: fix in iteration 2 (embed `packaging/icons/gitmedussa.ico` in the executable; add a check to the Windows smoke test). | Iteration 2 above |
| A repository that is open cannot be swapped for another: the folder picker is reachable only from the welcome screen and from the error messages, so the maintainer had to quit and start again. | DECIDED 2026-12-04: iteration 2, with File > Open Repository, Cmd+O / Ctrl+O, the "+" beside the tab and Close repository. Tabs stay in iteration 4. | Iterations 2 and 4 above |
| The WIP row is always drawn, on a clean repository too, because iteration 1 runs no Git command for it. It is not joined to the `HEAD` commit by a line, and its dashed node can pass for a loading spinner. | PROPOSAL: iteration 3, with the uncommitted changes. The maintainer confirms when iteration 3 is explained. | Iteration 3 above |
| The left panel counts (local, remote, stashes, tags) show 0. | Already planned: iteration 3 builds the left panel with its counts. | Iteration 3 above |
| Commit messages are cut short beside empty space, in the compact and in the six-column layout: the graph column is sized for the widest point of the whole history, and the branch and tag column keeps its width when mostly empty. | DECIDED 2026-12-04: after milestone 1, not iteration 2. | After milestone 1 |
| Lanes are wider than needed: a side branch takes a new lane when another lane ends on that same row (no lane compaction). | DECIDED 2026-12-04: after milestone 1, not iteration 2 (reuse a lane that ends on the same row). | After milestone 1 |
