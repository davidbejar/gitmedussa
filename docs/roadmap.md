# Roadmap

Written on 2026-12-03 from an interview with the maintainer. It follows the
[architecture decisions](decisions/index.md) and the approved
[design](design/decisions.md), and it says in what order the product is built and how each stretch
of work runs.

Two words are used with care. A **PROPOSAL** is something this document suggests and the maintainer
has not confirmed. **TO VERIFY** marks a fact reported to us that nobody has checked yet. The last
section collects both, with the place where each gets settled.

## Milestones

The product is built in four milestones. Milestone 1 ends, after its code review and documentation
iterations, with an application the maintainer tries on the Mac and in the Windows virtual machine.
The mockup screens are the approved designs in [docs/design/mockup](design/mockup/README.md).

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

Milestone 1 is built in six feature iterations (0 to 5), followed by one or more iterations of code
review and documentation. An iteration is one whole feature, not a thin slice. Inside it the work
is still cut into small chunks, so that several subagents can work at once, each with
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
11. **Version and release.** An iteration ends with a version. The maintainer's examples are:
    iteration 4 is 0.4.0, its fix round 0.4.1, and milestone 1 will be 1.0.0. The pattern
    `0.<iteration>.0` and `0.<iteration>.<n>` is a reading of them, not a separate decision. The
    version lives in `Cargo.toml`; setting it before the pull request is the working reading of this
    plan, not a separate decision. After the maintainer has merged the pull request, a release is
    made only on the maintainer's explicit word for that version (for example when the maintainer
    says to release 0.4.1): a subagent pushes the tag `v<version>`, and a CI workflow checks it and
    publishes the GitHub release with the three installers. The decision is in the
    [architecture decisions](decisions/adr/0107-release-by-pushing-a-version-tag.md).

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
They are the probe pass marks of [2026-11-30](decisions/adr/0019-choose-the-ui-toolkit-by-measured-probes.md) that the maintainer kept.
The data is the synthetic 100,000-commit repository, on the maintainer's Mac.

| Gate | Limit |
|---|---|
| First rows drawn, warm start | under 350 ms |
| Idle memory | under 120 MB |
| Memory growth after five minutes of scrolling | under 10% |

The limits were 300 ms and 100 MB until 2026-12-10. The maintainer lifted them from iteration 4 on:
"Lift to 350 ms" and "Lift to 120 MB now", with the words "Probably for 100k repo, we should lift a
bit the gates, I am quite happy with the speed and memory footprint of the app so far." The growth
limit is unchanged. The figures of iterations 0 to 3 below were judged against the old limits and
stay as recorded. The first-rows gate is applied as before (the same figure is compared).

Frame timing is recorded and reported. A clear drop from the previous iteration is flagged in the
report, but it does not fail an iteration. The maintainer set the two frame-timing marks aside for
GPUI on 2026-12-02.

From iteration 5 the benchmark also records, without a gate, five figures of the file history and the blame
(decision 13 of 2026-12-11): the time to the first history entry, to the full history list, to the first blame
result and to the complete blame, and the idle memory with the history open. They are read on the dataset's long
file (`src/graph/layout.rs`, 2,040 commits, one rename) and described in the
[benchmark document](benchmarks/README.md#file-history-and-blame-recorded-not-gated). The three gates above stay
the only gates, and the three-attempt rule is unchanged.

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
[spikes/probe-gpui/NOTES.md](https://github.com/davidbejar/gitmedussa/blob/main/spikes/probe-gpui/NOTES.md)). If the screen is locked anyway, or the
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
  not adopted, see the [architecture decisions](decisions/adr/0039-build-the-ui-parts-ourselves-on-gpui.md).)
- **b. Parallel work.** [parallel-work.md](development/parallel-work.md): one git worktree per
  actor, separate build folders, at most two builds at once.
- **c. Skeleton.** The Cargo workspace and its crates (see [crates/README.md](https://github.com/davidbejar/gitmedussa/blob/main/crates/README.md)),
  an empty window with the product name, and CI on macOS arm64, Windows x64 and Windows ARM64.
- **d. Installers.** A `.dmg` and Inno Setup installers for Windows x64 and ARM64, built by CI;
  see [packaging.md](development/packaging.md).
- **e. Agent tooling.** The two skills under `.claude/skills/` (`gpui-rules`, `gpui-test`);
  see [agent-tooling.md](development/agent-tooling.md).
- **f. Product benchmark.** Bench flags in the product, the script and analyser in `tools/bench/`,
  results and rules in [docs/benchmarks/](benchmarks/README.md).

**Official benchmark, attempt 1** ([summary](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-0/attempt-1-20261203T113806Z/summary.md)).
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
[architecture decisions](decisions/adr/0041-never-write-into-a-repository-in-milestone-1.md)).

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

- Large diff limit: 20,000 lines or 5 MB. *As built:* 5 MiB (5,242,880 bytes), and "Load anyway"
  is refused above 500,000 lines in total and above 1 GiB a side (see the outcome below).
- The changed-file list uses one short `git` run per selected commit (about 9 ms on the macOS CI
  runner, about 16 ms on the loaded Mac, 34 to 46 ms on Windows, per `spikes/git-cost/README.md`),
  because the long-lived form has no end-of-reply mark. File
  contents go through the long-lived process. The diff benchmark measures this. *As built:* two
  concurrent `git diff-tree` runs per commit, one for the list and one for the counts, not one.
- Escape or a close button closes the diff.
- New dependencies: `imara-diff`, an MD5 crate, and a build-time Windows resource crate. *As
  built:* `gix-imara-diff` 0.3.4 instead of `imara-diff` (0.2.0 takes quadratic time on repeated
  lines), `md-5` 0.10.6, `embed-resource` 3 and `bstr`.
- Left for iteration 3 (uncommitted changes): the check that the work tree is the opened folder or
  an ancestor of it, and replacing the undocumented `GIT_IMPLICIT_WORK_TREE` with `--bare`.

**Risks.** Large diffs are the likeliest cause of a memory-growth gate miss.

### Iteration 2 outcome

Dated 2026-12-05. Packages 1 to 12 are built, reviewed and merged into
`iteration/2-commit-details-diff`. Package 13 (the close-out: the official benchmark, this
outcome and the decisions documents) is merged too, with the official benchmark attempt. Only a
last round of documentation corrections follows it. Several packages were built in more than one
step, and some were resumed after review findings.

**Official benchmark, attempt 1**
([summary](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2/attempt-1-20261205T034411Z/summary.md)). Commit `9a89533`, clean
working tree, on the maintainer's Mac (M1 Pro, 16 GB, 120 Hz display, on mains power), dataset
`synthetic-100k` (100,000 commits). Result: **PASS**, all three gates, in one valid pass with no
discarded run. The script waited 771 s for its conditions (the Mac's screen was locked at first;
that try wrote no attempt).

| Gate | Limit | Figure | Result |
|---|---|---|---|
| First rows drawn, warm start | under 300 ms | median 223 ms, worst of 10 launches 229 ms | PASS |
| Idle memory | under 100 MB | median 75.8 MB, worst of 3 runs 76.0 MB | PASS |
| Memory growth after five minutes of scrolling | under 10% | -0.3 % (106.0 MB at 15 s, 105.7 MB at 285 s) | PASS |

Frame timing, recorded only, against iteration 1: 35,411 frames in the 300 s scroll (iteration 1:
34,044), median 8.3 ms (8.3), p95 9.7 ms (13.7), p99 15.8 ms (18.5), maximum 42.9 ms (129.4);
53.9 % of frames over 8.33 ms (55.2 %) and 0.7 % over 16.67 ms (1.9 %).

Compared with iteration 1 (medians, same machine):

| Figure | Iteration 1 | Iteration 2 | Change |
|---|---|---|---|
| Empty window to first frame, from `main` | 172.2 ms | 194.2 ms | +22.0 ms (+12.8 % slower) |
| Empty window to first frame, from launch | 180.4 ms | 201.0 ms | +20.6 ms (+11.4 % slower) |
| First rows on the repository, from launch | 213.0 ms | 223.4 ms | +10.4 ms (+4.9 % slower) |
| First rows on the repository, scroll run, from launch | 215.7 ms | 234.7 ms | +18.9 ms (+8.8 % slower) |
| Idle footprint of the empty window | 59.6 MB | 60.8 MB | +1.2 MB (+2.0 %) |
| Idle footprint on the repository | 74.4 MB | 75.8 MB | +1.3 MB (+1.8 %) |
| Scroll frame p95 | 13.7 ms | 9.7 ms | -29.4 % |
| Scroll frame p99 | 18.5 ms | 15.8 ms | -14.9 % |

Start-up and first rows are slower than in iteration 1, by 4.9 to 12.8 %. All stay inside the
gates. The cause is not investigated. The load average was 24.38 at the start of the run and 4.62
at the end. That is high at the start, and the script checks power, the screen lock and running
builds, not the load, so the run met its documented conditions; the figures above may still be
affected by it. Iteration 1 started at 12.66. The official attempt is not re-run. Choices for the
maintainer: accept it, an unofficial re-check on a quiet machine, or investigate in iteration 3.

**Diff measurements (recorded, not gated).** From the diff dataset `synthetic-100k-diff` (the
100,000-commit history with two commits of large files on top): 5 timed repetitions after one
discarded, and 5 open and close cycles. Times are polled every millisecond, so each is the end of
its work plus about a millisecond.

| Figure | Median | Max |
|---|---|---|
| Selection to the changed-file list, fixture commit, read from Git | 16.0 ms | 17.2 ms |
| Selection to the final line counts, fixture commit, read from Git | 84.4 ms | 85.5 ms |
| Same two, from the worker's cache | 2.1 ms | 2.8 ms |
| Selection to the changed-file list, ordinary commit, read from Git (50 runs) | 17.5 ms | 27.9 ms |
| File click to first painted rows, typical file (about 300 lines) | 32.3 ms | 35.9 ms |
| File click to first painted rows, file at the limit (20,000 lines) | 44.2 ms | 52.4 ms |
| Forced file: click to the "too large" panel | 24.3 ms | 28.0 ms |
| Forced file: "Load anyway" to first painted rows (200,000 lines a side) | 69.7 ms | 104.7 ms |

Rows painted: typical 54, at the limit 1,800, forced 36,000. Footprint per cycle (`footprint`):
before any diff 95.4 MB; open 125.7, 122.1, 129.6, 129.3, 129.1 MB; closed 97.5, 122.2, 115.4,
122.8, 114.0 MB. `git` child processes of the product: 1 before any diff, 3 with a diff open (the
file reader adds two), 1 after closing, in every cycle.

- The footprint before any diff in the diff run was taken 2 s after a warm-up that selects about 13
  commits. It is not the idle gate figure and cannot be compared with it.
- The closed footprint stays above the "before" level (+19.5 % over before; the last closed
  reading is +16.9 % over the first), because the macOS allocator keeps freed buffers. The live
  heap, measured with a counting allocator in tests, returns to its baseline. This is an open
  point for the maintainer (presizing buffers in the core), not a gate.

Results folder: `docs/benchmarks/iteration-2/`.

What was built, by package:

1. Decisions recorded.
2. A long-lived `git cat-file --batch` reader (`ObjectReader`) and the safe diff command builder.
   Opus reviewed it in three rounds. They found and fixed a submodule bypass of the safe options,
   the builder not being the only door to `git diff`, and unsafe variants of other subcommands.
3. The changed files of a commit, with status, renames and line counts.
4. The diff engine: line diff, hunks, ignore whitespace, binary check, size limit and streamed MD5.
5. Word-level changes, and with them the inline layout, the aligned split layout and the whole file
   with its headers, all in the core.
6. The copy button, on the commit-graph hint and on the commit hash.
7. The commit details panel and the per-repository details worker. The worker has its own
   commit-object parser, because the commit store keeps no message body.
8. The diff view, in two steps. Step one: unified and split, the states, the header switches. Step
   two: inline, word marks, whole file, sticky hunk headers, the hatch, and escapes for
   bidirectional text.
9. Very large diffs, split in two with Opus: the loading path in the core (its own slot, a second
   reader, a compute thread, limits) and its wiring into the window.
10. Open and close a repository (menu, Cmd+O / Ctrl+O, the tab "+" and "×"), with a test
    follow-up and a fix for a flaky test.
11. The Windows program icon, embedded in the executable and checked by the smoke test.
12. The diff benchmark, recorded and not gated.

Added during the iteration, not in the plan the maintainer was given, each reviewed:

- Allocation-counting tests count per thread, after a flaky failure on Windows.
- A measurement of diff time on very large files. It found that the histogram algorithm of the
  library takes 22 s for 1,000,000 lines a side with evenly spaced changes. The cost is in the
  library, not in our code. It led to the Myers switch in package 9.
- Test fixtures that end by themselves, and a CI check that none is left. Thirteen orphaned fake
  `git` processes had piled up on the Mac.
- A fix to the benchmark script: a failed diff dataset no longer aborts the gate runs.

**How the plan changed.**

- Package 9 was split in two (core, then window) and written by Opus.
- Package 8 was built in two steps, and the diff library was changed (see the assumptions).
- Package 13 was planned at Sonnet, low. The documentation job that wrote this outcome ran at
  Sonnet, medium, a deviation from the explained plan.
- The briefs had two errors by the main agent: the timing in the brief for package 1 was wrong,
  and the brief for package 8 asked for horizontal scrolling where the mockup wraps lines.

**Assumptions taken.** Each is a proposal the maintainer confirms or changes. The decisions
documents ([architecture](decisions/adr/source-map.md#proposal-in-use-iteration-2-diff-and-details-choices), [design](design/decisions.md)) carry the
same list.

- Diff library: `gix-imara-diff` 0.3.4, gitoxide's maintained copy of `imara-diff`, because
  `imara-diff` 0.2.0 is quadratic on repeated lines. Also `md-5` 0.10.6, `embed-resource` 3 at
  build time for the Windows icon, and `bstr`.
- Large-diff limit: 20,000 lines or 5 MiB (not 5 MB); the interface prints it as "5.0 MB
  (5,242,880 bytes)". "Ignore whitespace" ignores space, tab, CR
  and LF, as Git's `-w` does for these.
- Above 100,000 lines (old plus new) the engine uses Myers instead of histogram
  (`HISTOGRAM_MAX_LINES`). For 1,000,000 lines a side with evenly spaced changes this took the
  time from 22.5 s to 91 ms. Myers is itself slow on one input: both sides drawn from 16
  repeated lines took 1.17 s at 250,000 lines a side and 9.2 s at 1,000,000. So "Load anyway" is
  refused above 500,000 lines in total (`MAX_FORCED_LINES`) and above 1 GiB a side. A running diff
  cannot be interrupted, because the library has no hook for it. It runs on its own thread, one
  running and one waiting, and stale results are dropped. Alternative: fork the library to add a
  cancel check. Not done without approval.
- Changed-file list: two concurrent `git diff-tree` runs per commit (the list and the counts), not
  one. On a 3-file commit the list took 12.7 ms and the counts 13.5 ms, against 12.7 ms for a
  single run. With 20,000 files the list took about 31 ms against about 800 ms. Windows was not
  measured.
- While a diff is open there are two more `git cat-file` processes (about 11.5 MiB). They close
  when the diff closes, and the first file after that pays about 65 ms to restart them.
  Alternative: keep them alive until the next commit is selected.
- A newer request cancels a `git` read only when the read has been stuck for 100 ms
  (`STALLED_READ_AFTER`). Large reads and MD5 streams are cancelled at once. The 100 ms is not
  measured on Windows or on large repositories.
- Selecting another commit, the work-tree row or nothing closes the open diff. A click in the
  panel while a diff is shown gives the keys to the diff, so that Escape works.
- Differences from the mockup in the diff view. Horizontal scrolling instead of line wrapping (the
  main agent's brief error, kept on the reviewer's advice: the maintainer decides). Menlo and
  Consolas instead of JetBrains Mono. No function name after `@@`, and the hunk header always
  prints `,1`. The hatch has 7 px stripes at 45 degrees, not 5 px at 135. A glyph instead of the
  SVG status marker. No "Stage picked", no trash icon and no pill on the hunk header. The
  one-column graph beside the diff is not built: authors and reviewer recommend a package of its
  own. The whole-file switch converts in the background for large files, and the reviewer
  recommends making it synchronous (about 1 ms even at 1,000,000 lines).
- Word-level marks: the tokeniser marks words inside strings and comments (the mockup treats each
  as one token). Lines are paired by similarity above 40% within a window of 16. Blocks over 64
  lines, and lines over 4,096 bytes or 1,024 tokens, get no marks.
- Commit details panel: a fixed header, a scrolling message block and a separately scrolling,
  virtualised file list (the mockup scrolls one column). The mockup's commit panel has no
  Path/Tree switch (only staging has one), so the Tree view follows the staging tree, flat, one
  row per folder with its full path. Folder rows are 28 px (mockup 26). Added beyond the mockup: a
  Committer row when it differs from the author, the author's UTC offset in the long date,
  per-file line counts, and notes for symlink, submodule, mode and type changes. "Stash" never
  shows, because stash refs are not loaded. The copy button gives no "Copied" feedback.
- State wording is the authors' own, because the mockup draws only the text diff: too large (with
  and without "Load anyway"), unchanged (same content, whitespace only, mode changed, renamed),
  missing (shallow or partial clone), failed (a red box, possibly louder than wanted) and MD5
  failures. The strings are in `crates/gitmedussa/src/diff/messages.rs`.
- Windows has no native menu bar in the pinned GPUI, so Ctrl+O and the tab "+" open a repository
  and the tab "×" closes it. A Quit menu and Cmd+Q were added on macOS. Opening the folder that is
  already open reloads it.
- Memory on macOS: after a large diff closes, the heap is freed (live heap 5.1, 43.6 and 5.1 MB
  over five cycles, measured with a counting allocator in tests), but the process footprint stays
  above its starting level. A review with the real worker on a 200,000-line file measured the
  footprint at 27.1 MB before any diff, and about 15, 22 and then 26.5 MB above that after
  successive open-and-close cycles, then flat. The official benchmark (a different run, with the
  100,000-commit repository open) reads 95.4 MB before any diff and 97.5, 122.2, 115.4, 122.8
  and 114.0 MB closed. They are different measurements. Both show the macOS allocator keeping
  freed buffers that grew by reallocation. Open question: presize the buffers in the core.

**Test-first: uses of the approved exception** (code the test platform cannot observe):

- `crates/gitmedussa/build.rs` (the Windows resource step).
- The diff view's paint and prepaint closures in `crates/gitmedussa/src/diff/body.rs` (rows,
  word-mark quads, hatch, sticky strip) and the scrollbar paint in
  `crates/gitmedussa/src/diff/scroll.rs`.
- The demo entry (`GITMEDUSSA_DIFF_DEMO`) and the launch calls in `crates/gitmedussa/src/lib.rs`
  and `main.rs`.
- The native macOS menu bar and the Quit handler (`crates/gitmedussa/src/main_window.rs`).
- In the commit details panel, `crates/gitmedussa/src/shell/commit_details/glyph.rs`:
  `paint_arrow`, `folder_icon` and the box of `status_glyph`.

**Test-first slips.** These are not approved exceptions. The maintainer decides whether they
stand.

- Package 10: code before tests. The tests were then verified by mutation, and gaps were closed in
  a follow-up.
- Packages 2 and 4: some pieces were written together with their tests.
- Package 7 (commit details panel): seven tests passed against the stubs when they were written,
  and several tests were written after the code (the real-repository end-to-end test, the
  `Derived` and parent-ids tests in `text.rs`, and two width tests). One assertion was weakened
  after the code: in the long-message test, "top block at most half the panel" became "at most the
  panel minus 150 px". The tooltip view and the committer text format have no test, although the
  approved exception does not cover them.
- Package 8, step two: the implementation commit came before the view tests.
- Package 9, core: six pieces were written without a failing test first. They were later covered
  by tests checked by mutation, or removed. The suite was red for several commits after the Myers
  switch.
- Package 9, wiring: one fix without its own failing-test commit, some plumbing inside Red
  commits, and five tests that passed at their Red commit.
- Package 12: `bench-mac.sh`, the READMEs and a compile-time assertion have no Red/Green pair.
- Three small test gaps remain in the core worker (see the open points).

From package 9 on, authors committed failing tests first (`Red:` commits) and reviewers checked
the order from the history.

**What nobody has seen by eye.** Screen capture is not permitted for agents, and there is no real
Windows machine. Tests read back quads and layout, not pixels. So these have not been looked at:
the diff view in every layout and state, word marks under horizontal scroll and with tabs, the
hatch, the sticky hunk header, the commit details panel, and the Windows icon in Explorer, in the
taskbar, in the title bar and in Properties. The demo checklist in the pull request covers them.

**Process notes.**

- One author ran mockup JavaScript through `osascript -l JavaScript`. That broke a rule, and the
  cause was a brief that omitted the rule. The rule is now in every brief.
- Two merge commits carry no model trailer (`d80ef2c`, `6099e3a`). They were not rewritten.
- Two reviewers merged without first merging the iteration branch into the work branch. There
  were no conflicts, and CI was green afterwards on `b40348e` and `50f7f22`.
- GitHub's API rate limit was hit by polling agents, and macOS CI jobs were often cancelled while
  queued.
- The first benchmark try waited on a locked screen and wrote no attempt.
- The load average was 24.38 at the start of the official run (the script does not check load).

### Iteration 2 fix round outcome

Dated 2026-12-05. After iteration 2 was merged into `main`, the maintainer tried the application by
hand and reported findings. The fix round ran on the branch `iteration/2-fixes`, cut from `main`
at `463d10f`. Seven packages were written, independently reviewed and merged into it. The close-out
(the threshold wording, the official benchmark and this outcome) went in on `it2/fixes-closeout`,
and a second benchmark attempt with corrections on `it2/fixes-closeout-2`. The
pull request carries the subagent table with each author's and reviewer's model and effort. Every
commit of the round names Claude Sonnet 5.5 as its model. The finding numbers are the maintainer's
list; 7 was not a code fault and has no row.

| Finding | What changed | Review faults found |
|---|---|---|
| 1. A subfolder of a repository showed its own name in the tab, toolbar and status bar | They show the top of the working tree, from the loader's existing data (no extra Git run). For a few milliseconds after opening, the subfolder name still shows before it switches. A linked worktree shows its own folder. | none recorded |
| 2. Only the Graph / Commit message divider could be dragged, and only in the header | Every divider drags along its full height: five in the wide layout, three in the compact one. Widths last for the session. | none recorded |
| 3. Copy buttons gave no feedback | The button reads "✓ Copied" for 1.5 s, only for the text actually copied. | A stale "Copied" fault, fixed before merge |
| 4. "Stage all" was cut off in the right panel; Stage/Discard, the hunk buttons and the per-line pick box showed on diffs of past commits | "Stage all" fits. The others are hidden for committed diffs. The application cannot open an uncommitted diff yet, so that side is tested at view level only. | A missing test for the pick box, added before merge |
| 5. The commit-graph hint showed on a 28-commit repository | It shows only when the commit-graph file is missing and at least 10,000 commits have loaded. | none recorded |
| 6. A commit with a "?" avatar and no author name | Not a parsing fault: that commit has an empty author name and an empty email (a deploy tool with no Git identity), so "?" stays for it. A commit with an email but no name now shows the email's local part and takes its initials from it. | none recorded |
| 8. The macOS smoke test looked for "first frame drawn"; the application prints "first frame presented" | The script and the packaging document match the application, and the CI smoke test reports the frame. | none recorded |

The threshold of 10,000 commits for the hint is the maintainer's decision of 2026-12-05. The cost
of a missing commit-graph, first rows, medians of 5, generated repositories, 50 branches:

| Commits | With the file | Without it |
|---|---|---|
| 1,000 | 49 ms | 47 ms |
| 10,000 | 48 ms | 86 ms |
| 100,000 | 92 ms | 567 ms |

Total load time is nearly equal at every size. The figures were measured during package 5 by its
author, with the `load-timing` example on generated repositories (release build, 50 branches,
medians of 5). The raw data was not kept, so they cannot be re-checked from the repository.

**Checks before the benchmark.** On `iteration/2-fixes` at `dcf285f`, the workflows "CI" (run
47523283292) and "Package" (run 47523283241) succeeded on macOS arm64, Windows x64 and Windows
ARM64.

**Official benchmark, two attempts.** Both are official, on the maintainer's Mac (M1 Pro, 16 GB,
mains power), dataset `synthetic-100k` (100,000 commits), release build, clean working tree. Both
passed all three gates. Attempt 2 was not a retry after a miss. It was run after review to settle
the anomalies of attempt 1, and the product code and the script were not changed between them.

- Attempt 1
  ([summary](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-1-20261205T131906Z/summary.md)): commit
  `d95d751`. The script waited 0 s for its conditions. Its launches sum to about 20.0 minutes
  (1,200 s, of which 664 s are the two discarded scroll launches).
- Attempt 2
  ([summary](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-2-fixes/attempt-2-20261205T142557Z/summary.md)): commit
  `fb5d2a3`, the merge of attempt 1's close-out; only documents differ from `d95d751`. The script
  waited 1,649 s: the screen was locked until it was unlocked. Nothing was discarded. Its launches
  sum to about 8.9 minutes (535 s).

| Gate | Limit | Attempt 1 | Attempt 2 | Iteration 2 |
|---|---|---|---|---|
| First rows drawn, warm start | under 300 ms | median 229 ms, worst of 10 launches 266 ms | median 208 ms, worst 220 ms | median 223 ms, worst 229 ms |
| Idle memory | under 100 MB | median 76.9 MB, worst of 3 runs 93.5 MB | median 77.1 MB, worst 93.8 MB | median 75.8 MB, worst 76.0 MB |
| Memory growth after five minutes of scrolling | under 10% | +5.0 % (101.8 MB at 15 s, 106.9 MB at 285 s) | -2.9 % (105.9 MB at 15 s, 102.8 MB at 285 s) | -0.3 % |

Other figures, attempt 1, attempt 2 and iteration 2 (medians, same machine):

| Figure | Attempt 1 | Attempt 2 | Iteration 2 |
|---|---|---|---|
| Empty window to first frame, from `main` | 184.0 ms | 171.9 ms | 194.2 ms |
| Empty window to first frame, from launch | 191.1 ms | 178.6 ms | 201.0 ms |
| First rows on the repository, scroll run, from launch | 244.9 ms | 216.2 ms | 234.7 ms |
| Idle footprint of the empty window | 62.1 MB | 62.1 MB | 60.8 MB |
| Frames in the 300 s scroll | 35,935 | 35,767 | 35,411 |
| Scroll frame p95 / p99 / maximum | 8.4 / 8.8 / 25.9 ms | 8.8 / 11.5 / 34.4 ms | 9.7 / 15.8 / 42.9 ms |
| Frames over 16.67 ms | 0.1 % | 0.4 % | 0.7 % |

The load average at the start was 10.12 in attempt 1 and 25.65 in attempt 2 (3.69 and 5.27 at the
end). The diff measurements are in each summary. The footprint before any diff was 98.5 MB in
attempt 1 (95.4 MB in iteration 2).

**What attempt 1's record shows.**

- `window_active` is false in the three `idle-repo` runs and in `first-rows-07`, and true in every
  other run that records it. In iterations 1 and 2 it was true throughout. So the application's
  window was not the active one in those launches: something else on the Mac was in front or had
  the focus. In attempt 2 it is true in all 16 runs that record it.
- Two scroll launches were discarded: the application's own watchdog ended them (status `timeout`,
  exit code 3, "the scroll did not end within 330 s of its start (is the window visible?)"). The
  process was alive and its footprint flat (98.4 to 98.1 MB and 94.6 to 94.2 MB), about 8 MB below
  the valid run's end figure. The scroll driver advances on `window.on_next_frame`, which fires
  only while the platform delivers frames, so a covered window ends exactly this way. The timeout
  files hold no frame count, so a stall is not proven. No earlier official attempt had a
  discarded scroll launch. The third launch was valid and drew 35,935 frames, none dropped.
- The slow launches came in bursts: start-ups 2 and 3 at 362 and 304 ms (the others 167 to 200
  ms), first rows 4 to 6 at 264 to 266 ms (the others 202 to 236 ms). Normal runs came before and
  after each burst, which is the pattern of load from outside.
- Growth of +5.0 % comes from a low start sample (101.8 MB, against 106.0 and 105.6 MB in
  iterations 2 and 1). The end figure (106.9 MB) is in line with earlier rounds (105.7 and 104.7
  MB). With two samples only, this cannot be proven either way.
- A review of the round's code found no way for it to stop the frame chain.

**What the two attempts together support.** With the window active throughout and nothing
discarded, attempt 2 shows the first-rows figures (worst 220 ms), the growth (-2.9 %) and the
start-up figures at or better than iteration 2. That supports reading attempt 1's slow first-rows
bursts, its growth and its discarded scroll launches as the effect of the window not being active
and of load from outside, not of the round's code. It does not prove it: the cause of the lost
focus was not identified, and no stall was measured. One thing is not explained. One of three
idle runs on the repository read 93.5 MB in attempt 1 (the first) and 93.8 MB in attempt 2 (the
second), the others 76.8 to 77.1 MB. In attempt 2 the window was active, so lost focus does not
explain it. Iteration 2's idle runs were 75.8 to 76.0 MB. The worst idle figure has about 6 MB of
room left under the gate. The start-up slowdown of iteration 2 (4.9 to 12.8 % over iteration 1)
was not investigated in this round. Attempt 2's start-up figures are below iteration 2's, but the
two runs were made under different load.

Results folder: `docs/benchmarks/iteration-2-fixes/`.

**Test-first: uses of the approved exception.** No code in this round used the four approved
categories. One piece of code was left untested that is not one of them: the resize cursor on the
divider strips (one `.cursor_col_resize()` call in `crates/gitmedussa/src/graph/view.rs`). The
pinned GPUI's `TestPlatform::cursor_style()` is `pub(crate)`, so tests cannot read it. The
maintainer is asked to accept this, or to name a way to test it.

**Parked questions and assumptions**, each with the choice taken:

- Both name and email empty: the details panel shows an empty name. A placeholder such as
  "(unknown)" is the maintainer's call.
- The tick is the "✓" character in the interface font (the diff view's checkbox already uses it).
  It was not seen rendered on Windows. If it shows as an empty box there, draw it as a shape like
  `shell/commit_details/glyph.rs`.
- Column dividers: after a drag of one of the graph column's own two dividers, the graph column
  stops widening with the number of lanes for the rest of the session. The hover tint is a 6 px
  band over the full height. Grabbing up to 3 px off the line makes the divider jump by that much.
  Drag, cursor and tint are verified on GPUI's test platform only, not on a real screen.
- Re-opening the same repository through Open resets the hint: it reappears only after 10,000 rows,
  and a dismissal is forgotten.
- The status bar shows the path as Git reports it, so a repository opened through a symbolic link
  shows the real path.
- "Main folder" was taken to mean the top of the working tree.
- Still open from before: `hdiutil create` prints a deprecation warning for the options
  `packaging/macos/build-dmg.sh` uses, and the start-up slowdown of iteration 2.

**Process slips.**

- One author pushed a commit with a failing test (fixed in its next commit) and force-pushed its own
  work branch after a rebase.
- One author wrote a fix before its tests, then committed the failing tests first.
- Two authors polled CI more often than once every five minutes.
- Two reviewers handed back before CI finished and had to be resumed.
- Several `Red:` commits fail by not compiling (the new API did not exist yet) rather than on an
  assertion.
- Several final merge commits were not re-tested as merge results by their reviewers. The iteration
  branch's own CI covers its tip.
- CI runners were backed up that day: runs took 20 to 60 minutes.

### Iteration 3: left panel, uncommitted changes, automatic refresh

**Goal.** Navigate by branches, tags and stashes, see the uncommitted state, and keep the view
current without reloading it.

**Demo.** Click a branch, tag or stash in the left panel and the graph jumps to it. Edit a file in
another program and watch the work-in-progress row and its diff change, with no reload. On a clean
repository there is no work-in-progress row.

**Mockup screen.** Main (left panel and work-in-progress row).

The content below was settled in the interview of 2026-12-06. The iteration started on the
maintainer's explicit go and is built; its outcome is at the end of this section, with the result
of its official benchmark (all three gates passed). Everything is DECIDED 2026-12-06 by the
maintainer unless it is marked PROPOSAL.

**Left panel.**

- The whole left panel of the Main mockup: four sections (Local, Remote, Stashes, Tags) with real
  counts, sections that fold, a group row per remote, branch folders (names with `/`), the filter
  box, and a tick on the checked-out branch.
- One click on an item scrolls the graph to its commit, selects it and shows its details. A click
  on a folder or a remote group folds or opens it. A double-click does nothing until checkout
  exists (milestone 2).
- Filter: case-insensitive "contains" on the full name, across all four sections. Folders holding
  a match open by themselves, a section with no match says "No matches", and the counts keep
  showing totals.
- Order: branches and folders by name, folders before branches; tags by version number, highest
  first; stashes newest first. The checked-out branch keeps its alphabetical place.
- Folding: on first open, Local is open with its folders open, and Remote, Stashes and Tags are
  folded. What the user folds is remembered until the program quits, not saved to disk.
- A detached HEAD is a row "HEAD (detached at <short hash>)" with the tick, at the top of Local,
  not counted in the Local count.
- Ahead and behind counts for every local branch that tracks a remote, computed in the background
  after the panel is drawn. If this takes more than 500 ms for 500 branches on the 100,000-commit
  data, only the checked-out branch gets counts, and the report says so. Replaced on 2026-12-10
  (the maintainer's answers "Batches, parallel, cache", "3 second safety net" and "Retry on the
  next refresh"): the counts are made in batches, the checked-out branch first, then the rows in
  view, then the rest, with up to four Git processes at once, and are cached by the two commit
  ids, so a refresh counts again only what moved. A 3 s safety net covers the whole count; past
  it only the checked-out branch is counted on, and the next refresh tries again. The full
  record is in the [architecture decisions](decisions/adr/0097-count-ahead-and-behind-in-batches.md).
- PROPOSAL: the remote's own `HEAD` pointer (`origin/HEAD`) is not listed.

**Stashes.**

- Each stash is its own row in the graph, attached to the commit it was made on, as the mockup
  draws it (a dashed square). The stash's internal helper commits are never drawn.
  Fix round after iteration 3: each stash row also carries a "STASH" badge in front of its message,
  like the "WIP" badge, so a stash is not taken for uncommitted work.
- Selecting a stash shows its message, date and branch, and one file list with everything the
  stash holds, the untracked files it saved included. Each file opens its diff against the commit
  the stash was made on.

**Uncommitted changes (read-only).**

- The work-in-progress row is drawn only when the repository has uncommitted changes. It is joined
  to `HEAD` by a dashed line. Its node was built as a hollow ring (a solid outlined circle with an
  empty centre, in the lane colour); since the fix round of 2026-12-10 it is a snake head, see
  "An idea of the maintainer (2026-12-09)" in "Iteration 3 outcome".
- Row text: "Uncommitted changes" followed by counts per kind (staged, unstaged, untracked), a zero
  count left out. The author, date and hash cells stay empty. During a merge, rebase, cherry-pick
  or revert, a notice such as "Merge in progress" stands in front.
- Right panel: three lists, Staged, Unstaged and Untracked. Ignored files are never shown. Each
  list shows at most 1,000 files, then "and N more".
- An untracked folder is one row. It opens and closes with a chevron like the folder rows of the
  Tree view, and its files are listed only when it is opened.
- Merge, rebase, cherry-pick or revert in progress: the notice only. Conflicted files are listed
  like any other changed file.
- Programs named by the repository's configuration (clean filters, Git LFS for example) are never
  run. A file that needs one is still listed when Git can tell without the filter, and its diff
  area says the diff is not available because the file uses a filter. This is sensitive code: Opus
  writes it, tests first, and a second Opus reviews it.
- PROPOSAL: conflicted files appear in the Unstaged list. The counts on the row are exact even when
  a list is cut at 1,000, and an untracked folder counts as one. The 1,000 limit also applies
  inside an opened untracked folder. The three lists get the same Path/Tree switch as the commit
  file list.
- TO VERIFY, settled by the first Opus package and reported: whether `git status` itself runs a
  repository's filters for some files; how older stashes are listed safely, since the safe command
  builder refuses `stash` and `reflog` today.

**Automatic refresh.**

- Both the `.git` folder and the working files are watched. Events from ignored folders are
  discarded without running Git. A burst of events is grouped into one refresh.
- When the refresh runs: on macOS while any part of the window is visible (macOS reports a fully
  covered window); on Windows only while gitMedussa is the active window (Windows reports
  minimised and hidden windows, not covered ones). In both cases one refresh happens when the
  window comes back.
- A refresh keeps the selected commit selected and in place on screen. If the selected commit no
  longer exists, the selection moves to `HEAD` and the details panel says the commit is gone. An
  open diff stays open if its file still exists.
- Manual Refresh: a View > Refresh menu item, Cmd+R on macOS and Ctrl+R and F5 on Windows, and a
  button in the toolbar.
- A folder that cannot be watched: a lasting note in the status bar, "Automatic refresh is off for
  this repository. Use Refresh." The manual Refresh still works, and the window still refreshes
  once each time it becomes active. When a watch is lost, the one catch-up refresh shows the note
  "Refreshing…" while it runs (decided 2026-12-10); when it ends and the watch is still lost,
  the off note shows until the watch is back.
- Watcher library: a first package measures the Rust `notify` crate against calling macOS and
  Windows directly, for memory and threads, on the benchmark repository against the 100 MB
  idle-memory gate. The subagent picks and reports. PROPOSAL for the pick rule: lower idle memory
  wins; within 1 MB, the option with fewer dependencies.
- Tests: the logic (filtering events, grouping a burst, incremental update) is test-first with
  injected events. A few end-to-end tests use real files on macOS arm64, Windows x64 and Windows
  ARM64, with generous timeouts. No new test exception.

**A Git command that does not answer.**

- A command the user started: after 30 seconds without output a notice asks "Git is not answering.
  Keep waiting or stop?", and nothing is stopped without the user's click. PROPOSAL: loading a large
  history is not cut off while rows keep arriving (it follows from counting seconds without
  output).
- A command started by the automatic refresh: stopped by itself after 45 seconds without output,
  with a note in the status bar. PROPOSAL: it is not retried by itself until the next change on
  disk or a manual Refresh.

**Speed.**

- The three existing gates (first rows, idle memory, growth) stay and run on the unchanged
  `synthetic-100k` data, now with the watcher running and the left panel filled.
- New measurements are recorded and do not gate in this iteration: the time from a change on disk
  to the view showing it, idle processor use with the watcher on, and the time for the ahead and
  behind counts.
- A second data set with 500 branches, 500 tags and a few stashes is added. The same measurements
  on it are recorded without gating.

**Small items and carry-overs.**

- Hash column: the cell never wraps, and its default width is set from the real font so that seven
  characters fit, with a test. (Found by the maintainer on 2026-12-06: at the default width the
  seventh character wrapped onto a second line.)
- An author with neither name nor email: the cell is left empty, with no placeholder.
- The resize cursor on the column dividers stays untested, under the standing exception for what
  the test platform cannot observe.
- Carried in from the iteration 2 open points: the Git time-out (above), the memory that stays
  high after a large diff is closed, and the one-column graph beside an open diff. The other open
  points stay open; in particular the diff view keeps scrolling sideways for now.
- The row of the open points about working-tree diffs, clean filters and the missing `stash` and
  `reflog` builders stays in this iteration, now with the behaviour decided above.

**Work packages.** Explained to the maintainer on 2026-12-06; the iteration started on the
maintainer's go. This is the plan; the packages added during the iteration, and the models actually
used, are in the outcome table below.

| # | Package | Author | Reviewer |
|---|---|---|---|
| 1 | Write the decisions into the design and architecture decision files | Sonnet, low | Haiku, medium |
| 2 | Safe Git reads: status, working-tree diff without filters, stash listing | Opus, high | Opus, high |
| 3 | Watcher comparison, measured against the 100 MB memory gate | Sonnet, high | Sonnet, medium |
| 4 | Core data for the panel: branches, remotes, tags, stashes, detached HEAD, ahead and behind | Sonnet, high | Sonnet, high |
| 5 | Left panel view: sections, folders, filter, tick, counts, click to jump | Sonnet, high | Sonnet, high |
| 6 | Hash wrap fix | Sonnet, low | Haiku, medium |
| 7 | Uncommitted changes: status model, the row, three lists, expanding folders, the notice | Sonnet, high | Sonnet, high |
| 8 | Stash rows in the graph and stash details | Sonnet, high | Sonnet, high |
| 9 | One-column graph beside the diff | Sonnet, high | Sonnet, medium |
| 10 | Watcher and incremental refresh, visibility rules, keeping the user's place | Opus, high | Opus, high |
| 11 | Manual Refresh (menu, shortcut, toolbar) and the "cannot watch" notice | Sonnet, medium | Sonnet, medium |
| 12 | Git time-out: the question, the automatic stop | Sonnet, high | Opus, high |
| 13 | Memory after a large diff | Sonnet, high | Sonnet, medium |
| 14 | Benchmark: second data set and the new measurements | Sonnet, medium | Sonnet, medium |
| 15 | Real-file watcher tests on the three platforms | Sonnet, high | Sonnet, medium |
| 16 | Close-out: installers, benchmark run, roadmap outcome, pull request | Sonnet, medium | Sonnet, medium |

Packages 6, 7, 8 and 9 all change the graph view files and run one after another. Package 10 waits
for packages 2, 3 and 7. This is about three times the five packages first planned. Packages 9 and
13 are independent and could move to a later iteration, which the maintainer has not yet decided
(PROPOSAL: they stay).

**Risks.** Watching a repository is different on macOS and on Windows, and a burst of events (a
checkout, a rebase run elsewhere) must not cause a storm of reloads. Idle memory is the tightest
gate: one idle run in three read about 93.5 to 93.8 MB against 100 MB in the iteration 2 fix round,
and the watcher adds to it.

**Fixes packages (decided 2026-12-08, explained, go given 2026-12-08, built).** After packages 8,
10b, 10c and 15, the maintainer decided that iteration 3 gains fixes packages before its
close-out. They come from the decisions of 2026-12-08 in the
[architecture decisions](decisions/adr/source-map.md#decisions-of-2026-12-08-iteration-3), items 1, 2, 6, 8, 11, 13, 16, 17, 18, 20 and
26, and from the second interview round of the same day. The table in the outcome below says which
package built which item. In short: package G (test debts), D (refresh rules), E (the error page),
B (the watcher class for ignore-rule files), H (smaller batches for a refresh's comparison load),
11 (manual Refresh and the "off" note), F (stashes in reftable repositories and the stash line rule)
and C (the ignored folders connected to the watcher). The memory kept after a large diff was not
built: it is a known issue (decided 2026-12-09).

### Iteration 3 outcome

Written on 2026-12-09 and completed the same day with the benchmark results. The work ran on the
branch `iteration/3-left-panel-wip-refresh`; every package was built on its own branch, reviewed by
a second subagent and merged into it. The tip when the first part was written was `0ac2923`; the
benchmark results were merged as `11a1420`. Commits name the
model that made them. The pull request carries the same table. In the table, "Author" and
"Reviewer" are model and effort. The merge commits are the first-parent merges of the iteration
branch, checked against `git log --first-parent --merges`.

**Benchmark: official attempt 1 passed all three gates.** The run is on commit `6f10aa7`, clean
working tree, on the maintainer's Mac (M1 Pro, 16 GB, mains power), dataset `synthetic-100k`
(100,000 commits), release build. The script waited 0 s for its conditions (load average 5.05 at
the start, 2.77 at the end), so the conditions were met. Summary:
[iteration-3/attempt-1-20261209T131906Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3/attempt-1-20261209T131906Z/summary.md).

| Gate | Limit | Figure | Verdict |
|---|---|---|---|
| First rows drawn, warm start | under 300 ms | median 237 ms, worst of 10 launches 244 ms | PASS |
| Idle memory | under 100 MB | median 80.2 MB, worst of 3 runs 80.5 MB (the three samples: 79.8, 80.2 and 80.5 MB) | PASS |
| Memory growth after five minutes of scrolling | under 10% | -4.1 % (107.3 MB at the start, 102.9 MB at the end) | PASS |

The gate run is on `6f10aa7`. Since then the iteration branch has gained only benchmark tooling,
result files and documents; for 14b, two bench scenarios in the product (`bench/ahead.rs` and
`bench/change.rs`) and a small left-panel state (`TrackingOutcome`, with a `cx.notify()` on a
failed tracking step). The gates were not re-run on the later tip.

Other figures of this run (medians, same machine):

| Figure | Iteration 3 | Iteration 2 fixes, attempt 2 |
|---|---|---|
| Empty window to first frame, from `main` | 204.8 ms | 171.9 ms |
| Empty window to first frame, from launch | 211.1 ms | 178.6 ms |
| Idle footprint of the empty window | 64.4 MB | 62.1 MB |
| First rows on the repository, first-rows launches, from launch | 236.5 ms | 207.7 ms |
| First rows on the repository, scroll run, from launch | 229.2 ms | 216.2 ms |
| Frames in the 300 s scroll | 35,659 | 35,767 |
| Scroll frame p95 / p99 / maximum | 10.0 / 13.3 / 33.3 ms | 8.8 / 11.5 / 34.4 ms |
| Frames over 16.67 ms | 0.3 % (100) | 0.4 % (127) |

The diff measurements, recorded and never gated (five repetitions): selection to the changed-file
list of the fixture commit, read from Git, 14.6 ms; to the final line counts 75.0 ms; from the
worker's cache 2.1 ms for both; a file click to the first painted rows 30.1 ms for a typical file
and 41.0 ms for a file at the limit of 20,000 lines; a forced file (200,000 lines a side) 57.8 ms
from "Load anyway" to the first painted rows. The footprint before any diff was 100.4 MB; with the
diff open it ran from 137.7 down to 130.7 MB over five cycles, and after closing it stayed within
0.1 MB of the open figure (130.6 MB at the last cycle); the summary notes that this macOS allocator
does not give freed, grown buffers back. In iteration 2 fixes attempt 2 the figures were 98.5 MB
before any diff and 136.8 to 149.3 MB open. These are the summary's figures; see it for the rest.

**Compared with iteration 2 fixes, attempt 2** (the previous official result of this machine; the
summary has the full table). What got slower: the first rows by about 29 ms (median 207.7 to 236.5
ms, +28.8 ms, +13.9 %) and the empty-window start-up by about 33 ms (171.9 to 204.8 ms from
`main`, +19.1 %), so both by roughly 30 ms; the scroll frame p95 from 8.8 to 10.0 ms (+14.0 %) and
p99 from 11.5 to 13.3 ms (+15.5 %). Idle footprint on the repository rose from 77.1 to 80.2 MB (+4.1
%) and the empty window's from 62.1 to 64.4 MB (+3.7 %). The scroll frame median stayed at 8.3 ms.
The causes were not measured and none is claimed here. The gates have room: first rows are 56 ms
under the limit.

**The known risk named before the run did not show in this run.** The memory investigation
measured idle memory of 98.3 and 102.9 MB after refreshes, against the 100 MB gate. In this run the
three idle samples read 79.8 to 80.5 MB. That is a fact about this run, taken 25 s after launch on
an idle window. The investigation's finding stands: the figures after refreshes are its
measurements, and this run did not repeat them.

**The refs data set run, recorded and not gated.** The data set `synthetic-100k-refs` has branches,
tags and stashes. The gates apply to `synthetic-100k` only (the maintainer's decision of
2026-12-06), so this run is recorded, not gated. It was run on `44e0bc2`, a results-only commit on
top of `6f10aa7` (only the benchmark results of the first run were added), with a clean tree, after
the script waited 101 s for its conditions (load average 9.99 at the start, 4.52 at the end).
Summary:
[iteration-3-refs/attempt-1-20261209T141117Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-refs/attempt-1-20261209T141117Z/summary.md).
Figures: first rows median 235 ms, worst of 10 launches 245 ms; idle memory median 84.8 MB, worst
of 3 runs 85.0 MB; growth after the five-minute scroll -1.8 % (111.9 MB to 109.9 MB); empty window
to first frame 186.2 ms from `main`; scroll frame p95 9.7 ms, p99 12.6 ms, maximum 129.3 ms over
35,708 frames; 81 frames were over 16.67 ms and the longest frame was 129.3 ms. The run has no diff
measurements: the diff scenario needs the diff data set.

**What happened around the run.** Facts, for the record.

- Both runs ended with the script's exit code 12. Its personal-data check matched the machine's
  short host name inside the hardware model identifier (the "MacBookPro18,3" style string), which
  every earlier result also holds. No personal data was in the files.
- The maintainer decided on 2026-12-09, in the question dialog: "Keep run, fix check after". The
  check was then fixed: it ignores a name only inside the exact recorded model identifier, and it
  now stops the script whenever it cannot prove the files clean.
- The refs summary first read "NOTHING GATED YET". The analysis expected 100,000 commits and the
  refs data set has 100,006 (five stash rows and one commit that only a stash reaches). The
  analysis was corrected and the refs summary was regenerated from unchanged raw files. The refs
  summary's run-conditions line still says "100000 commits" for the data set, while the runs
  record 100,006; it is left as generated. Both fixes were merged as `11a1420`.

**Package 14b, the recorded measurements (not gated).** The measuring code was built and reviewed
on `it3/bench-14b`. It measures the time from a change on disk to the view showing it, idle
processor use with the watcher on, and the time for the ahead and behind counts. Two recorded-only
runs were made with
`tools/bench/bench-mac.sh --recorded-only` (it runs the build, the run conditions and the three
recorded speed measurements, and no gate launches). They are not gate attempts and have no gate
verdict. The plain data set was run on `de32a32` and the refs data set on `b9e0e7e`, a results-only
commit on top of it; both trees were clean. A separate Sonnet, medium agent made the runs.
Summaries:
[iteration-3-recorded/attempt-1-20261209T155315Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded/attempt-1-20261209T155315Z/summary.md)
and
[iteration-3-recorded-refs/attempt-1-20261209T155606Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-3-recorded-refs/attempt-1-20261209T155606Z/summary.md).

| Figure | `synthetic-100k` | `synthetic-100k-refs` |
|---|---|---|
| Change on disk to the view showing it: median, min, max (5 repetitions after 1 discarded) | 313.2, 255.8, 314.2 ms | 314.2, 296.7, 328.4 ms |
| Change on disk to the state, before the frame: median, min, max | 307.1, 252.7, 309.9 ms | 307.4, 288.0, 320.7 ms |
| Idle processor use with the watcher on (2 runs): percent of one core, median, max | 0.02 %, 0.03 % | 0.02 %, 0.03 % |
| Ahead and behind counts: the step's own time, median, min, max (3 launches) | not applicable | 539.7, 538.7, 543.7 ms |

- The watcher's quiet period of 200 ms is inside the change-to-view figure (a change is passed on
  only after nothing has changed for 200 ms).
- Idle processor use is below the 10 ms resolution of the `ps` reading (0.00 to 0.01 processor
  seconds over about 30 s), so read it as "close to zero", not as a precise value.
- Ahead and behind, plain data set: not applicable, because no local branch has an upstream.
- Ahead and behind, refs data set: 400 local branches have an upstream. In all three launches the
  step ran in mode "checked-out-only": the 500 ms budget was reached, the full count was cut, and
  the product fell back to counting the checked-out branch only. The 539.7 ms (median; min 538.7,
  max 543.7) is the step's own time in that mode; the full count's own time was not measured. From
  the first statement of `main` to the counts it took 815.1 ms (median; min 810.8, max 872.8).

**Decisions of the maintainer on 2026-12-09, after the first part of this outcome.** Each is
recorded with the words given. The same list is in the
[architecture decisions](decisions/adr/0094-close-iteration-3-and-plan-a-fix-round.md).

- The timing of the benchmark and of 14b: "We do this later tonight", then "go, run the benchmarks
  now".
- The idle memory gate risk: "I am currently ok with this, let's see if this becomes a problem
  later."
- Package I (the third window drawing buffer investigation): "Iteration 4." It needs its own
  explanation and go there. Update 2026-12-10: moved to iteration 5 (see "Iteration 4" below).
- The four commits that hold a stray file Windows cannot check out: "Merge as usual". A known
  oddity of the history; nothing is rewritten.
- Follow-ups from the open questions: "A fix round after iteration 3". It needs its own
  explanation and go, together with the findings from trying the product by hand on Windows.
- Question rounds on the open questions: "After the benchmark tonight". They were held the same
  night; the answers are below.
- Trying on a real Windows machine: "will try after we merge iteration 3, we may add a bug fixing
  round before iteration 4."
- The exit code 12 of the benchmark script: "Keep run, fix check after".
- A local macOS CI (see "Checks" below), in the maintainer's words: "could we setup a local ci to
  run the mac CI? if so we can put it in the code, build it and test it for iteration 4, so we only
  rely on github for windows, and then for now we assume mac ci working since windows does work. my
  assumption is that mac resources are expensive and in high demand hence github  rations their
  availability". It is owed to iteration 4 and needs that iteration's own explanation and go
  (Update 2026-12-10:
  to be built in iteration 4, package 2, as a script in the repository). The
  "for now" merges on green Windows CI plus local macOS checks were a working choice of the main
  agent.

**What was built.**

| # | Package | Author | Reviewer | Merge |
|---|---|---|---|---|
| 1 | Iteration 3 decisions in the design and architecture decision files | Sonnet, low | Haiku, medium | `d00d629` |
| 2 | Safe reads of status, working-tree diffs without filters, stash listing | Opus, high | Opus, high | `9a97eae` |
| 2b | Every Git run is a typed run built from a fixed template (added) | Opus, high | Opus, high | `e717fcc` |
| 3 | Watcher comparison; native operating-system calls picked | Sonnet, high | Sonnet, medium | `360a58d` |
| 4 | Core data for the left panel | Sonnet, high | Sonnet, high | `8a5c198` |
| 5 | The left panel | Sonnet, high | Sonnet, high | `30e8dc2` |
| 5b | Left panel follow-ups from review (added) | Sonnet, high | Sonnet, medium | `1a1cf77` |
| 6 | The hash cell never wraps | Sonnet, low | Haiku, medium | `bcd3a30` |
| 7 | The uncommitted changes row and its view | Sonnet, high | Sonnet, high | `78ab7aa` |
| 7b | Exact placement of the row's ring, and a fallback on wide histories (added) | Sonnet, high | Sonnet, high | `3c59f0f` |
| 8 | Stash rows in the graph and stash details | Sonnet, high | Sonnet, high, and an Opus, high engine reviewer | `cb2419c` |
| 9 | The one-column graph beside an open diff | Sonnet, high | Sonnet, medium | `0ff057b` |
| 10a | The native file watcher (package 10, first part) | Opus, high | Opus, high | `e84048a` |
| 10b | Automatic refresh, from a change on disk to the updated view (package 10, second part) | Opus, high | Opus, high | `6f63c02` |
| 10c | The folders Git ignores as a whole, for the watcher (package 10, third part) | Opus, high | Opus, high | `bf89512` |
| 12 | A Git command that does not answer | Sonnet, high | Opus, high | `ecb0968` |
| 13 | A measurement tool for memory after a large diff (a tool only, no fix) | Sonnet, high | Sonnet, medium | `a005627` |
| 14a | A second data set with branches, tags and stashes | Sonnet, medium | Sonnet, medium | `7306d35` |
| 14b | The recorded measurements: the measuring code (`--recorded-only`), reviewed on `it3/bench-14b`, and its two recorded runs (see "Package 14b" above) | Sonnet, medium (the runs by a separate Sonnet, medium agent) | Sonnet, medium (three review stages) | `8a24442` |
| 15 | Real-file watcher tests on the three platforms | Sonnet, high | Sonnet, medium | `d7e6d70` |
| | The maintainer's decisions of 2026-12-08, and their corrections | Sonnet, low | Haiku, medium | `7bdbbe1`, `7e68eaa` |
| G | Test debts | Sonnet, medium | Sonnet, medium | `94e51de` |
| D | Refresh rules | Sonnet, high | Sonnet, high | `ae859ff` |
| E | The error page with a way to the rows loaded | Sonnet, high | Sonnet, high | `879a8c8` |
| B | The watcher hears ignore-rule files and a listed folder's own path | Opus, high | Opus, high | `aaed940` |
| H | Smaller batches for a refresh's comparison load | Sonnet, high | Sonnet, high | `7986de3` |
| 11 | The manual Refresh control and the note for a repository that is not watched | Sonnet, high | Sonnet, high | `eaf07c1` |
| F | Stashes in reftable repositories, and the stash record read by Git's line rule | Opus, high | Opus, high | `8c6991c` |
| C | The watcher is told the ignored folders, read at the changes that can move them | Opus, high | Opus, high | `0ac2923` |
| | Memory investigation (an investigation, not merged) | Opus, high | none | none |
| I | Investigation of the third drawing buffer (builds nothing; incomplete, not merged) | Opus, high | none | none |
| 16a | Close-out, part 1: documents and this outcome, on `it3/close-out` | Sonnet, medium | Sonnet, medium | `6f10aa7` |
| 16b | The official benchmark results (the run, then the refs data set run) and the two fixes to the benchmark script's checks: the personal-data check, and the refs commit count | Sonnet, medium | Sonnet, medium | `11a1420` |
| 16c | Close-out, part 2: this update of the documents (the benchmark results, the 14b figures, the answers of 2026-12-09) | Sonnet, medium | Sonnet, medium (two rounds) | this merge |
| 16 | The pull request that ends the iteration | to come | to come | to come |

The first original table above lists the plan. What differs from it: packages 2b, 5b, 7b and the
fixes packages were added, package 10 was built in three parts, package 14 was split into 14a (done)
and 14b (built after the plan, with recorded-only runs), package 13 built a measurement tool
only, and package 11 merged after G, D, E, B and H and before F and C. Packages 9 and 13 stayed in
the iteration, as proposed.

What the packages built, in short:

- **Safe reads (2, 2b).** Status, working-tree diffs and the stash listing read without running
  any program that a repository's configuration names. Every Git run is now one of a finite list
  of typed runs; the builder is private to the engine.
- **Watcher comparison (3).** Native calls were picked over the `notify` crate: 1.7 MB and 1
  thread against 2.2 MB and 3 threads. Windows was not measured.
- **Left panel (4, 5, 5b).** Sections with counts, folders, the filter, the tick, jumping to a
  commit, ahead and behind counts.
- **Hash cell (6).** The cell never wraps.
- **Uncommitted changes (7, 7b).** The row, its ring and link, three lists, folders that open.
- **Stashes (8).** Stash rows in the graph, and stash details.
- **One-column graph (9).** Beside an open diff.
- **Automatic refresh (10a, 10b, 10c, 15).** The native watcher, the ignored folders, and the
  refresh from a change on disk to the updated view, with real-file tests on the three platforms.
- **A Git command that does not answer (12).** The question to the user and the automatic stop.
- **Memory after a large diff (13).** A measurement tool; the decision on what to do is in the
  [decisions of 2026-12-09](decisions/adr/0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md).
- **Second data set (14a).** A repository with branches, tags and stashes.

**The fixes packages, and which built which item.** After packages 8, 10b, 10c and 15, the
maintainer decided on 2026-12-08 that iteration 3 gains fixes packages before its close-out. They
were explained and the maintainer gave the go on 2026-12-08. They are built. The item numbers are
those of the decisions of 2026-12-08 in the [architecture decisions](decisions/adr/source-map.md#decisions-of-2026-12-08-iteration-3).

| Item | Built by |
|---|---|
| Memory step after the first refresh that reads history (item 1) | Package H (reduce at the source, no zone, decided 2026-12-09). The memory investigation measured that a separate zone returned nothing |
| Memory kept after a large diff (item 2) | Not built. Known issue, decided 2026-12-09 |
| No catch-up refresh for an unwatched repository within 1.5 minutes (item 6) | Package D |
| Ahead/behind counts of an automatic refresh run with the Refresh origin (item 8) | Package D |
| One retry, after 3 minutes, of a refresh Git stopped | Package D |
| Windows: a renamed or moved repository folder ("the repository is gone") (item 18) | Package D |
| Reftable repositories show no stashes (item 11) | Package F |
| An unusual stash record (item 13) | Package F: Git's own line rule is followed exactly |
| Ignored folders through a watcher class for ignore-rule files (item 16) | Package B (the watcher), package C (the wiring) |
| An ignored folder replaced by a file of the same name (item 17) | Package B |
| The guard for `core.ignoreCase=false` on a case-insensitive volume (item 20) | Package B |
| The error page with "Show the rows loaded" beside "Retry" (item 26) | Package E. "Retry" stays (decided 2026-12-09) |
| Manual Refresh (menu, Cmd+R on macOS, Ctrl+R and F5 on Windows, toolbar) and the "off" note | Package 11 |
| Test-only package: no background maintenance in test repositories, a deterministic budget test, the ignored-folders mutants, a hard failure on Windows machine-wide set-up, one more order check | Package G |

Item 1 also named the one-time memory step; package H cut the comparison load's batches after the
first from 4,096 to 512 commits. Its figures are in the decisions file.

**Decisions of 2026-12-09.** Recorded in the [architecture decisions](decisions/adr/source-map.md#decisions-of-2026-12-09-iteration-3-close-out):
the memory after a large diff stays a known issue (Windows not measured; an assumed behaviour is
written there as an assumption); "Reduce at source, no zone"; the third drawing buffer is "moved
out of iteration 3"; "Keep Retry"; "Prepare now, bench later"; 14b "Later today, with the
benchmark". The maintainer also approved stopping three test processes left over from 2026-12-07
(stash listing runs blocked on a pipe, from an early version of a test). They were stopped, and the
test now cleans up after itself (package F's `Unblock` guard).

**Package I (not done, owed).** The investigation of the third drawing buffer builds nothing. Its
first try ran on a locked screen and measured nothing, so it is incomplete. The maintainer decided
on 2026-12-09: "Move it out of iteration 3", and later the same day: "Iteration 4." It is owed to
iteration 4, where it needs its own explanation and go. Update 2026-12-10: moved on to iteration 5
("Postpone
it to iteration 5").

**Checks.** CI on the iteration branch is green at `0ac2923` (workflows CI and Package, on macOS
arm64, Windows x64 and Windows ARM64). The official benchmark passed (above); the two
recorded-only runs of 14b are done (above).

From about 15:10 UTC on 2026-12-09 GitHub gave the macOS arm64 jobs no runner. Each was cancelled
after 15 minutes in the queue with no step run. This is why the CI and Package runs on `11a1420`,
`de32a32` and `24260d3` show a cancelled or failed macOS job. Windows x64 and Windows ARM64 were
green. The maintainer said, word for word: "could we setup a local ci to run the mac CI? if so we
can put it in the code, build it and test it for iteration 4, so we only rely on github for windows,
and then for now we assume mac ci working since windows does work. my assumption is that mac
resources are expensive and in high demand hence github  rations their availability". What followed
was a working choice of the main agent for "for now": merges went in on green Windows CI plus the
full local checks on macOS on the merge result (fmt, clippy, 2,538 Rust tests passed with 17
ignored, 259 Python tests, the orphans check). A local macOS CI is owed to iteration 4 and needs
that iteration's explanation and go; whether it is a script in the repository or a self-hosted
runner is not decided. Update 2026-12-10: a script in the repository, package 2 of iteration 4.

Corrected on 2026-12-10, against the CI runs on GitHub and `git`. This part first said that the
merge of 14b (`8a24442`) and the merge of the document update (`17c7a39`) went in without a macOS
CI result. What the records show:

- The second parent of `17c7a39` is `835b066`, and its tree is identical to the tree of `17c7a39`
  (both `5355e88`). The CI run 48355991244 on `835b066` was green on all four jobs, macOS arm64
  included, and the Package run 48355991207 on `835b066` was green. So a macOS result exists for
  the exact content of `17c7a39`.
- The two CI runs on `17c7a39` itself (48356631628 and 48356651275) had Windows x64, Windows ARM64
  and the benchmark tools green and the macOS job cancelled in the queue. Both Package runs on
  `17c7a39` (48356631841 and 48356651089) were green on all platforms.
- The CI runs on the 14b merge `8a24442` that were read had the macOS job cancelled. This part did
  not check whether the macOS jobs ran green on other commits of 14b's branch.

The maintainer merged the pull request that carried these commits.

**Test-first: uses of the approved exception.** Code written without a test because GPUI's test
platform cannot observe it:

- Package 5: the icon path painting; the filter input's line painting, caret and selection; the
  look in the draw code; caret placement by the mouse.
- Package 7: the dashed link and the ring pixels; the ring, link and count colours.
- Package 9: the strip painting (dashed borders, halo, hover, colours).
- The resize cursor on the column dividers (`cursor_col_resize`; accepted by the maintainer).
- The fixes packages G, D, E, B, H, 11, F and C claim no use. The merge commits carry no report,
  so this was not checked against the reports.

**Process slips.** Listed plainly. The maintainer decides whether they stand.

- Tests not first:
  - Package 5: the wiring was written green before its tests; two commits had no Red.
  - Package 4: one function was implemented in its Red commit.
  - Package 2: several tests came with or after the code; one commit had clippy failing; one push
    left the workspace red.
  - Package 7: the panel part.
  - Package 2b: the fix round.
  - Package 10a: two commits were not clippy-clean; a drop rewrite had no Red.
  - Package 12: five tests were in green commits; two commits do not compile workspace-wide.
  - Package 8: the first fix round raised the cost before the first row, and was sent back.
  - Package B: the pinning and hostile tests of the new run were never seen failing at Red.
  - Package D: a probe commit; several tests without Red.
  - Package E: 14 of 16 Red tests failed by a helper panic, not an assertion.
  - Package G: test-only, no Red.
  - Package 11: the Red was not whole.
  - Package H: one test was green at Red.
  - Package F: many failure-path tests came after the code; the review pins were checked by
    mutation instead of by Red.
  - Package C: the unit tests arrived with the code; two tests were never run red; two state flags
    arrived without a failing test first; a stray file was committed (below). In its last round, the
    author's claim that a new test fails under two named code changes was not accurate: the reviewer
    found that other tests catch them. Coverage is unchanged.
- Main agent: a CI watch script bug delayed two merges by minutes; a wrong statement to the
  maintainer that the subcommand allow-list "closes the whole class"; a wrong statement that
  bisect was in the roadmap list; two reviewers merged in the main checkout at once and one test
  run was disturbed (no harm; the pushed result was tested); working choices were recorded as
  decisions in a decisions file (caught by review, twice, in package F).
- Reviewers: they were forced to hand back before CI finished several times; one reviewer used a
  process kill by pattern that was not limited to its own folder (no damage seen).
- Stale test binaries after merges misled three subagents.
- A usage limit cut subagents mid-task twice. Earlier subagents could not be resumed after a
  restart, so fresh authors and reviewers took over with full briefs.
- The first try of package I ran on a locked screen and measured nothing.
- The project rule "CI green on three platforms before a merge" was not met on the merge commits
  themselves for the CI workflow's macOS job, on the 14b merge (`8a24442`) and on the document
  update (`17c7a39`), because GitHub gave no macOS runner (see "Checks"; the content of `17c7a39`
  had a green macOS CI run on its second parent `835b066`). It was decided as "for now" (a working
  choice of the main agent): green Windows CI and the full local checks on macOS.
- The benchmark fix branch's history was rewritten and force-pushed once, on the main agent's
  instruction, before merge, to remove the machine's short host name from test examples and from
  one commit message. It was an unmerged work branch, and the results commits were untouched.
- In the benchmark fix branch one mutant-level gap is accepted: no test drives `bench-mac.sh`
  itself, so the line that passes on the check's exit code is checked by reading and by hand.
- Package 14b: the Red commits are not clean. Two follow-up "Fix" commits were needed, and the
  Rust Reds were built on compiling stubs.
- The benchmark script's personal-data check stopped both runs with exit code 12 (see "What
  happened around the run"). The check was too narrow in what it knew, and it was fixed after the
  runs.

**History that cannot be changed.** Four commits of package C's branch contain a stray file, left
at the repository root by a failed text edit. Its name holds quote, bar and backslash characters,
which Windows cannot check out. The commits are `14c18ed`, `142f0d7`, `e3cebbb` and `5e3a257` (a
merge). Commit `ef647f1` removes the file. The final tree is clean and CI is green. The maintainer
decided on 2026-12-09: "Merge as usual". Those four commits will be in `main`'s history; it is a
known oddity and nothing is rewritten.

**Flaky test candidates (investigated in iteration 4, package 3).**

- `panel_tracking`: `a_step_stopped_while_the_count_runs...` timed one real count and used that
  time as the clock of a second run. Cause confirmed by reading the test (the race is the
  machine's speed between two runs; not reproduced on demand). Fixed: it uses a fake `git`
  that sleeps until killed, stops it when the fake says its count has started, requires the
  join within 10 s and checks that the count process is gone.
- `watch_real::the_products_own_status_read_writes_nothing_the_watcher_reports` saw
  `WORK_FILES|RESCAN`. The watcher sends a rescan when the system drops events (seen in the
  burst tests) or delivers the creation of the repository folder late, which a busy machine
  does. The product was right; the test asked for a silence the system cannot promise. The
  cause is PROBABLE, NOT PROVEN (found by reasoning and by reading the stream's events; the
  failure was not reproduced on demand). Changed: the test checks the files of the git dir
  directly, treats a round with a rescan as inconclusive and reads again, asserts no `INDEX`
  signal in a conclusive round, and the watcher must report the control's index rewrite. The
  same fragility may remain in other `watch_real` tests that assert no rescan; none has been
  seen to fail. A file made and removed in the git dir within the read, under a name the
  watcher does not drop, is a rescan and cannot be told from a dropped event.
- `load_stash_reftable::refs_later_than_the_wait_after_the_listing_hide_nothing` assumed the
  load starts its stash wait within two seconds of the listing's end. Cause confirmed: forcing a
  stall of 2.5 s between the end of the listing and the start of the wait made the old test
  fail. Fixed: the refs run waits for a release the test gives when the first rows arrive;
  with the same forced stall the new test passes.
- `watch/tests.rs`: `a_panicking_sink_loses_the_watch_without_crossing_the_boundary` is not
  flaky; the panic message is printed because the panic is on a dispatch thread, which the test
  harness does not capture. Nothing to do.
- Windows ARM64 CI: 13 `work_tree_diff` tests failed once with Git exit code 0xC0000142 (a runner
  fault; the rerun passed). Not investigated; the cause is unexplained.

**Known issues, nothing built.**

- `rust-objcopy` warns about stripping in release builds (the local toolchain lacks
  `libLLVM.dylib`).
- `MainView::set_scope` does not notify.
- Memory kept after a large diff is closed: about 48 MB on macOS (decided 2026-12-09).
- The watcher comparison document's FSEvents path budget of about 21 repositories is inferred from
  the `notify` source, and the claim that the fd-0 fault also hits native calls is an assumption.

**Owed after this iteration.**

- Package I: moved to iteration 4 ("Iteration 4."), where it needs its own explanation and go.
  Update 2026-12-10: moved on to iteration 5.
- A local macOS CI, for iteration 4 (it needs that iteration's explanation and go; a script in the
  repository or a self-hosted runner, not decided). Update 2026-12-10: a script in the repository,
  package 2
  of iteration 4.
- The fix round after iteration 3 ("A fix round after iteration 3"). It was explained and run on
  2026-12-10; see "Iteration 3 fix round outcome" below. The findings from trying the product by
  hand on Windows are not part of it.
- Building anything from the memory investigation (a drawable limit, an arena) needs its own
  explanation and go.
- Windows: nothing in this iteration was measured or tried by hand on a real Windows machine. The
  maintainer: "will try after we merge iteration 3, we may add a bug fixing round before
  iteration 4."

**Answers of the question rounds of 2026-12-09.** The old list of open questions held 20 entries
(19 bullets and the question about the stray-file history). Of these, 17 became the 18 rows of the
table below (three bundled bullets split into two rows each, and three stash bullets share row 17).
One entry was not asked (the stash record origin and entry parents; other details not asked sit
inside entries that were, and are listed below). Two were left open (the threat model; Stop
killing the real `git.exe`). Rows 13 and 16 are new questions. That is 20 rows: 18 from the old
list and 2 new. The maintainer answered them in the question dialog the same night. Each answer is
quoted. What an answer means is the main agent's reading. The same answers, in the same words, are
in the [architecture decisions](decisions/adr/0096-answer-iteration-3s-open-questions.md).

| # | Question | The maintainer's answer | What it means |
|---|---|---|---|
| 1 | The watcher pick rule ("lower idle memory wins; within 1 MB, fewer dependencies") and the native watcher | "Rule and pick stand" | The rule is no longer a PROPOSAL. Windows stays unmeasured |
| 2 | Move the GPUI pin past the upstream display-sleep fix | Asked "In the fix round" with a benchmark before and after; answer: "1, but we dont need to rerun the benchmarks" | In the fix round, with the full tests (the option's text said "with the full tests and a benchmark run before and after"), without an extra benchmark run. (Note: superseded on 2026-12-10: the pin move is now a larger package with a benchmark before and after.) |
| 3 | The extra `git config` run for `ignoreCase` | "Fold into existing run" | The value is read in the run that already reads the conversion settings, in the fix round. The `ignoreCase` cache was not built, because it cannot be exact |
| 4 | An index change costs 5 Git processes instead of 2 | "Accept, look at 14b figures" | Accepted. The option's text said: "Accept it for now. The new change-to-view and idle processor measurements will show whether it matters; reduce it only if they do." The 14b change-to-view runs create a new untracked file, so they do not exercise an index change; the 5-process cost itself is not measured by them |
| 5 | Ignored-folder gaps | "Fix 1 and 2 in the fix round" | In the fix round: a rename of a folder that holds a `.gitignore`, and a change on a listed folder's own path (which closes the Windows gap). An excludes file inside the work tree stays a known limit |
| 6 | A stopped or failed read of the ignored folders in an automatic refresh (one retry after 3 minutes, then wait; a failed read empties the list; after a refresh that Git stopped, a manual one or the retry itself, a stale folder list reads nothing until a change on disk, a lost watch or a manual Refresh) | "It stands" | No change |
| 7 | "The repository is gone" needs both an invalid watcher and a missing path (on Windows x64 a repository folder cannot be renamed while a Git child holds it) | "It stands" | No change |
| 8 | Manual Refresh: button placement (the toolbar button has no place in the mockup), Cmd+R and F5 in the filter box, the glyph | "Accept, check glyph on Windows" | Accepted. The chosen option's text said: "if it renders badly, the fix round replaces it with a drawn icon" |
| 9 | The error page disappears when a background refresh succeeds | "Yes, it vanishes" | No change |
| 10 | The labels "Show the rows loaded" and "History is incomplete.", and two notes at once | "Keep labels, one note at a time" | In the fix round the status bar shows only the more important note, incomplete history first |
| 11 | Smaller batches for the first load and a rebuild | "Measure first, in the fix round" | A measurement first, in the fix round |
| 12 | Git's fallback file for an unreadable stash log | "No, keep as it is" | A known, rare difference from `git stash list` |
| 13 | Ahead and behind falling back at 400 tracking branches (new, from the refs run) | "Look at it in the fix round" | In the fix round. A note: the question as put to the maintainer said "the full count took about 540 ms", which was imprecise. The 539.7 ms is the step's own time in checked-out-only mode: the 500 ms budget was reached, the full count was cut, and the product fell back to the checked-out branch. The full count's own time was not measured |
| 14 | Two silence questions in a row in a hanging reftable repository | "Accept it" | No change |
| 15 | A stash whose place in the graph is not known | "A note in the status bar" | In the fix round |
| 16 | The snake-head idea (new) | "Iteration 4" | Owed to iteration 4; built in the fix round after iteration 3 instead (see below) |
| 17 | Five stash reading details: a stopped stash read shows the refresh as stopped; a failed read shows no stashes; an unknown storage format means the files format; in a reftable repository the 250 ms wait starts after the listing ends; a Git too old for a reftable repository shows Git's own text | "All five stand" | No change |
| 18 | A catch-up always re-reads the status, and the folder list is handed to the watcher only when it changed | "Both stand" | No change |
| 19 | The "automatic refresh is off" note during the catch-up after a lost watch | `3, "Refreshing" or something like that and refresh is off until the watch is back` | The wording changes in the fix round (something like "Refreshing" while the catch-up runs). Automatic refresh stays off, and the off note shows, until the watch is back. The exact wording and behaviour are confirmed when the fix round is explained; no final wording is set |
| 20 | The stray-file history | "Merge as usual" (answered earlier, see above) | A known oddity of the history, nothing rewritten |

**Candidates for the fix round after iteration 3.** They came from the answers above and, later,
from the maintainer's hand test on Windows. The round was explained and run on 2026-12-10; what it
built is in "Iteration 3 fix round outcome" below. The hand test on Windows has not happened.

- Move the GPUI pin past the display-sleep fix, with the full tests and no extra benchmark run (2).
  (Note: superseded on 2026-12-10: the pin move is now a larger package with a benchmark before
  and after.)
- Read the `ignoreCase` value in the run that already reads the conversion settings (3).
- Close the two ignored-folder gaps: a renamed folder that holds a `.gitignore`, and a change on a
  listed folder's own path (5).
- If the refresh glyph renders badly on Windows, replace it with a drawn icon (8).
- One status-bar note at a time, incomplete history first (10).
- Measure smaller batches for the first load and a rebuild before changing them (11).
- Ahead and behind at 400 tracking branches, where the count falls back to the checked-out branch
  (13).
- A note in the status bar for a stash whose place in the graph is not known (15).
- The wording of the note during the catch-up after a lost watch, something like "Refreshing" (19).
- The findings from trying the product by hand on Windows.

**Still open and not asked.**

- The threat model section stays a PROPOSAL until the end-of-milestone security pass.
- Only a real Windows machine shows that Stop kills the real `git.exe`. This needs the
  maintainer's hand test on Windows.

Not asked in the question rounds. These stay working choices of the authors and the main agent
(the behaviour as built), not decisions of the maintainer:

- Stashes (package F): the stash record at rest uses the Refresh origin; stash entries are kept
  whatever their parents; a CR at the end of a stash message is stripped.
- Stashes (package F): the tests hard-fail without reftable support unless
  `GITMEDUSSA_TEST_NO_REFTABLE=1`. Oversize, links and FIFO handling are unchanged.
- Package B: a subtree rescan on a listed folder costs a status read.

Earlier in the iteration, items of 2026-12-08 were accepted and stay accepted: the one-column graph
follows the selection and does not follow a renamed file; the left panel deviations from the
mockup; the uncommitted row's link details; the 250 ms stash wait and what shows when it is
missed; frozen rows during a rebuild; stash details capped at 1,000 files; filtered (LFS) files;
the ahead/behind default.

**An idea of the maintainer (2026-12-09), built in the fix round after iteration 3.** The
maintainer said: "The dotted hollow circle that we use to indicate WIP not committed, we could use
instead snake heads with the tongue out like in the logo of gitMedussa. It would align with the
logo and I think would be a nice design touch." Asked where it belongs, the maintainer first
answered "Iteration 4"; on 2026-12-10 the maintainer moved it into the fix round and decided, in
the words of the chosen options:

- Which rows: "The WIP row only". The uncommitted-changes row gets the snake head. Stashes keep
  their dashed circles, so the two kinds stay easy to tell apart.
- Colour: "The lane's colour". Same colour as the lane it sits on, like every other node, so the
  graph's colour coding stays intact. The tongue could take the logo's accent colour.
- Placement: "Head up, body is the line". The head faces up with the tongue out above it, and the
  dashed line down to the commit reads as the snake's body. About the size of a commit node.
  (Changed by the rework below: the line became a tapering banded tail.)
- Approval: "Merge, I look myself". No screenshot; it merges after review and the maintainer
  judges it when running the app.

First version built (replaced the same day, see below): a snake head with a green tongue on a
dashed line, in the full graph and in the one-column graph beside a diff.

**Rework of the snake head (2026-12-10).** The maintainer saw the first version on screen: "I think
it doesn't look too much alike" to the logo. As built, that version had a small head, a green tongue
that read as a sprout and a head on a hairline that read as a balloon. Two sheets of variants
followed. The decisions, in the words of the chosen options: tongue colour "The lane's colour, as in
the logo (Recommended)"; head shape "As in J"; tail "Banded, tapering (Recommended)" (thick at the
head, about 7 points, thin at the commit, about 2 points, in solid segments with small gaps);
priority "Balanced (Recommended)". Built: a shield-shaped head 12 points wide and 12 high with a
short forked tongue in the lane colour and the logo's eyes, and the link to the commit drawn as the
snake's tail, banded and tapering, in the lane colour, from the head down to the commit's circle, in
the full graph and in the one-column graph. The shape, the numbers and the working choices of the
build (taper length, short and bent tails, band shape) are in "Work-in-progress node, snake head and
tail (rework)" in `docs/design/decisions.md`. The approved mockup still shows the old circle. Not
judged without eyes: how it looks on macOS and on Windows, at the scalings of each, and whether it
reads as a snake at a glance; that is the maintainer's look in the running app.

**Placement of the tail (2026-12-10).** The maintainer saw a real capture and said: "The design
looks good but the mock has an error, the snake comes from a branch that has a yellowish color, so
the snake should follow that color, in the mock it is blue." The changes hang from the checked-out
commit, so the colour (that commit's lane, blue for `main`) was right and the path was wrong: in a
wide history the graph column stopped growing at 240 points, the snake's lane did not fit and the
tail was drawn down the yellow branch's lane, behind its circle (the old dashed link did the same).
Decision, 2026-12-10: "Fix the path, keep the colour (Recommended)". Width decision, 2026-12-10:
"Grow, up to 360 points (Recommended)": the automatic graph column grows just enough to show the
snake's lane, to at most 360 points (eleven lanes fully visible; twelve would need 372, open for
the maintainer); beyond that, or when the user dragged the column narrower, the tail is drawn on
the last visible lane, a documented limit. A dragged width still wins, and the message column
keeps its minimum; the room comes from the message column first in the wide layout and from the
labels first in the compact one (details in `docs/design/decisions.md`).

**A collapsible right panel (2026-12-10), built in the fix round after iteration 3.** The
maintainer asked: "Can we make the right panel collapsable with auto-collapse if no node is
selected? In the case I saw that would allow the extra width to be visible and perhaps even more
text of the commit messages." The decisions, in the words of the chosen options:

- When: "In this fix round".
- Collapsed shape: "A thin strip at the right edge".
- Strip content: "An arrow and a vertical label". Label: "\"Details\" (Recommended)".
- Manual toggle: "Yes, until the selection changes (Recommended)" (option text: clicking the strip
  opens the panel even with nothing selected, and a small arrow in the open panel's header closes
  it even with a commit selected; the manual choice holds until the next change of selection,
  then the automatic rule applies again).
- Motion: "1. We may put slide in iteration 4 if I observe it being too ugly" (option 1 was:
  instantly, in one frame). Settled on 2026-12-10: not built ("Number 2 is not needed, to me it
  looks good as it is, and is fast, which is normally a priority in this project.").
- Clearing a selection: "Escape, and a click on the selected row (Recommended)" (option text:
  Escape first closes an open diff; pressed again, or with no diff open, it clears the selection
  and the panel collapses; clicking the already selected row also clears it).
- Freed width: "To the commit message column (Recommended)" (the graph column keeps its own rule).
- Models: "Opus high, reviewed by Sonnet high".

Built: the panel is open while a commit, a stash or the uncommitted-changes row is selected, and
collapsed to the strip while nothing is; the app starts collapsed; the panel opens again at the
width it had. The strip says "Show details" when the pointer rests on it. Collapsed, none of the
panel's content is built or laid out; opening it again reads nothing that is already loaded. The
working choices of the build (strip width, stacked letters, the header arrow, the layout rule, the
edge cases of Escape and clicks) are listed in "Right panel, collapsible" in
`docs/design/decisions.md`; they are not decisions of the maintainer. Not judged without eyes: how
the strip, the stacked label and the arrow look on macOS and on Windows.

### Iteration 3 fix round outcome

Written on 2026-12-10. Iteration 3 was merged into `main` by the maintainer on 2026-12-10 (pull
request #23). The same day the maintainer said "go for the fix round", which covered the ten
packages as explained and nothing beyond them. The round ran on the branch `iteration/3-fixes`,
cut from `main` at `4c20e8d`; every package was built on its own branch `it3f/<name>`, reviewed by
a second subagent and merged into it. The tip of this part of the record is `c92ea84`. The merge
commits below are the first-parent merges of `iteration/3-fixes`, checked against
`git log --first-parent origin/main..origin/iteration/3-fixes`. The model that made each merge is in
its `Co-Authored-By` line. The numbers P1 to P11 are the main agent's working numbers of the round,
not the maintainer's.

**What was built.** Test counts are those the main agent recorded for the merge result; where the
table has a dash, no count was recorded for that merge.

| Package | What it was | Merge | Tests |
|---|---|---|---|
| P4 | The status bar shows one note at a time. The order is: incomplete history, Git not answering, refresh failed or repository gone, then "Refreshing…" or the "automatic refresh is off" note | `96f4187` | - |
| P2 | `core.ignoreCase` is read in the run that already reads the conversion settings; the product parses a safe subset of the boolean values itself, and any other value falls back to the old single-key run | `9645fc6` | - |
| P7 | A status bar note for a selected stash with no place in the graph | `8dd2a72` | - |
| P3 | The watcher asks for the ignored folders again when a listed folder, or a folder above one, is created or renamed (the two gaps of 2026-12-09) | `422d58c` | - |
| P8 | "Refreshing…" in the status bar while the catch-up after a lost watch runs | `c0b7a4c` | - |
| | The note for the unplaced stash reads "This stash is not in the rows loaded." | `4be9e8b` | - |
| P11 | The README rewritten as a teaser with screenshots, the roadmap and the status at the bottom | `37b120a` | - |
| | The snake head, first version, on the uncommitted-changes row in both graphs | `a94717d` | - |
| | The README promises that gitMedussa is free forever | `f7a0203` | - |
| P6b | Ahead and behind counted in batches, four Git processes at most, cached by the two tips, retried on the next refresh | `85db39c` | 2,634 |
| | Stash rows carry a "STASH" badge in front of their message | `0b789b3` | 2,641 |
| P1 | The GPUI pin moves to `0b8d056` and the main window opens asynchronously | `036acab` | 2,644 |
| | The snake rework (banded tapering tail, shield head) and a free lane for it up to 360 points | `1df4ded` | 2,679 |
| | The rule that published screenshots redact the start of the status bar path | `1e0e0d8` | - |
| | The GPUI third-drawable write-up, `docs/research/gpui-third-drawable.md` | `027346f` | - |
| | The collapsible right panel | `c92ea84` | 2,733 |

P5 (the batch size study) and P6 (the ahead and behind measurement) built nothing. Their figures
are below. P9 is this document work.

Authors and reviewers, from the main agent's notes (model, effort): P2, P3, P6b, P1 and the panel
were written by Opus at high effort; P2, P3, P6b and P1 were reviewed by Opus at high effort, the
panel by Sonnet at high effort. The snake head and its rework, the STASH badge, the README and the
documents were written by Sonnet (high effort for the snake, medium for the badge, the mock-ups and
the write-up); the screenshot rule by Haiku at low effort. The notes do not give the author model of
P4, P7 and P8, nor the reviewer model of all of them. The pull request, when it is opened, carries
the subagent table.

The decisions of the maintainer that shaped these packages are in the next parts, each quoted. What
the packages record of themselves is in the architecture and design decision files; this part does
not repeat it.

**P5, the batch size study (no change).** The refresh's comparison loads history in batches of 4,096
commits after the first (package H cut them to 512 in iteration 3 for refreshes; the first load and
a rebuild keep 4,096). The maintainer's answer of 2026-12-09 was "Measure first, in the fix round".
Measured on 2026-12-10 on the maintainer's Mac, which he had freed ("Mac is free now"), with
batches of 4,096, 1,024, 512 and 256 commits, dataset `synthetic-100k`:

| Batch | First rows, median | Idle | Peak, median of 12 interleaved runs |
|---|---|---|---|
| 4,096 (as built) | 221 ms | 77.5, 94.6 and 77.3 MB (three runs) | 86.1 MB (range 68.8 to 102.7) |
| 1,024 | 213 ms | about 95 MB | 103.2 MB |
| 512 | 214 ms | about 95 to 97 MB | 104.7 MB |
| 256 | not recorded | not recorded | 104.4 MB |

Smaller batches did not lower the memory: they sat at the high level of the baseline's two idle
levels, and their first-rows medians (213 and 214 ms against 221 ms) differ by less than 10 ms. One
full pass per size was made; a second pass was blocked because the screen was locked. A rebuild was
not exercised (it uses the same loader). The baseline's idle level was bimodal (about 77 and about
95 MB) and was unexplained at that time; the benchmark of the pin move below explains it (one extra
window drawable). The maintainer's answer to "no change" was "No change, investigate now", which led
to that investigation. The code was not changed. Raw files were kept outside the repository.

**P6, the ahead and behind measurement (nothing changed).** Before P6b, on the refs data set
(`synthetic-100k-refs`: 400 branches with an upstream), Git 2.54, a loaded machine (load average 19
to 38), 15 runs of the full count (`for-each-ref` with `%(upstream:track)` over `refs/heads`):

- Median 1,306 ms (min 1,189, max 1,995); without a commit-graph file 1,512 ms.
- About 4 ms per branch that differs from its upstream (290 of 400 differ).
- One run for 40 branches 166 to 196 ms; batches of 25: first batch 119 ms, all counted 1,702 ms;
  batches of 50: 232 and 1,428 ms; four parallel runs over the 290: 350 ms (840 ms at load 38 for
  all 400).
- A `rev-list` per branch about 8 s. `%(ahead-behind)` was not usable: 17.9 s at k=100, and it
  needs Git 2.41 while the minimum is 2.31.

Three options were put to the maintainer; he chose "Batches, parallel, cache" (below). Package
P6b's own figures, on the same data set: the old full count median 1,137 ms
(the two sources differ because the machine's load differed; both are recorded); with batches, the
listing 13 to 22 ms, the first batch 128 to 154 ms, all counts 421 to 463 ms; a refresh where
nothing moved 14 ms; 13 Git processes on the first open at 400 branches and 1 on an idle refresh.

**The GPUI pin move: the benchmark before and after.** The build before is `0b789b3` (pin
`7ac54b3`), the build after is `036acab` (pin `0b8d056`). They were run interleaved (ABBA), release
builds, `synthetic-100k`, window of 2560 x 1600 pixels. Raw files were kept outside the repository.

| Figure | Before (`0b789b3`) | After (`036acab`) |
|---|---|---|
| First rows, warm start, 50 launches each: median (min to max) | 225.5 ms (196.7 to 275.3) | 231.0 ms (209.1 to 264.7) |
| Idle at 25 s, 15 launches each: median (min to max) | 78.9 MB (78.4 to 95.4) | 78.5 MB (77.9 to 95.2) |
| Idle launches at the high level | 1 (95.4 MB) | 2 (94.9 and 95.2 MB) |
| Growth over a 300 s scroll, two runs | -3.29 % and -2.24 % | +2.25 % and +4.33 % |

- First rows: the mean difference is +4.1 ms (95 % interval -1.7 to +9.8, p = 0.19), no change
  beyond noise. No launch was over 300 ms.
- Idle peaks were 85.2 to 86.8 MB at the low level and 102.3 to 102.7 MB at the high level. The low
  level after the move is 0.46 MB lower.
- Scroll runs: start 107.1 and 103.8 MB, end 103.5 and 101.5 MB before; start 105.0 and 103.2 MB,
  end 107.3 and 107.7 MB after; peaks 114.6 and 114.7 MB before, 114.0 and 114.3 MB after; frame
  p95 about 9 ms, p99 about 11 ms, 57 to 71 frames over 16.67 ms of about 35,800.
- All three gates passed on both builds (worst values 275.3 ms, 95.4 MB, +4.33 %). The margin of
  the idle gate at the high level is about 4.6 MB.
- This is a comparison of the two builds named above, not an official gate attempt.
- Caveats. The run conditions were not met: 94 of the 130 launches started above the planned
  load limit of 3 (highest 8.0). Data from a smoke accident was excluded. Two first-rows launches
  on the before build (107.0 and 113.2 MB) and one on the after build (112.8 MB) had a peak that
  is unexplained. The idle count of the high level is 1 and 2 in the summary; an earlier count by
  the investigation was 2 of 15 on each pin. The summary's figures are used here. Any shift
  between the builds may come from other upstream changes in the 110 commits of the move (the
  glyph atlas rewrite, #67659, bears on idle memory), not from the product.

**What the two idle levels are.** They differ by one extra window drawable, an IOSurface of
16,646,144 bytes: low runs hold two, high runs hold three. A launch reaches three by chance at
start-up, and any scroll puts the window at three, where it stays. The detail, the options, what
is unknown and the text for the GPUI project are in
[docs/research/gpui-third-drawable.md](research/gpui-third-drawable.md). The maintainer decided on
2026-12-10:

- The buffers: "1 and 4, in the sense that we go with 1 but we also report to upstream and see if
  we get an answer before iteration 4 tackles this." Option 1 is to measure two drawing buffers
  properly in iteration 4; option 4 is to prepare the evidence so he can raise it with the GPUI
  project. Nobody has posted it.
- The idle memory gate: "Decide with the buffer question in iteration 4".

Both were owed to iteration 4. Update 2026-12-10: package I moved to iteration 5 and the gate was
lifted (see
"Iteration 4" below).

**The close-out gate run: all three gates passed, first attempt.** The build is `c92ea84`, the
tip of all the code of the round (the later merge `7982e33` changed documents only). It was
measured on 2026-12-10 on the maintainer's Mac, with the same driver as the pin comparison above
(it copies the official launch of `bench-mac.sh`), dataset `synthetic-100k` (100,000 commits),
release build, a window of 2560 x 1600 pixels (1280 x 800 points at scale 2). It was the first
attempt and was not repeated. One earlier start of the run was stopped before any counted launch
because the screen was locked; it is not an attempt. The raw files are in the round's scratch
folder, outside the repository. The figures below were recomputed from them; the main agent's
notes agree with the raw files on every figure. The load average at the start of a launch was 2.25
to 3.00; the driver waited 0 s, 15 s and 105 s for its conditions before the three blocks.

| Gate | Limit | Figure | Verdict |
|---|---|---|---|
| First rows drawn, warm start, from launch | under 300 ms | median 246.9 ms over 30 launches, range 207.4 to 294.7, none over 300 | PASS |
| Idle memory at 25 s | under 100 MB | median 78.4 MB over 9 launches, range 77.9 to 97.7 | PASS |
| Memory growth after five minutes of scrolling | under 10 % | +0.17 % (103.8 MB at 15 s, 104.0 MB at 285 s) | PASS |

Every single value, in launch order (three blocks of ten for the first rows, three of three for
idle), in ms and in MB (decimal, as in the gates):

| Block | First rows, ms | Idle at 25 s, MB |
|---|---|---|
| 1 | 236.2, 241.0, 248.2, 220.0, 264.4, 224.0, 293.8, 240.5, 249.7, 239.8 | 97.7, 78.7, 94.9 |
| 2 | 237.9, 251.9, 264.4, 230.8, 254.8, 274.2, 268.0, 240.1, 235.9, 244.7 | 77.9, 78.4, 78.4 |
| 3 | 257.0, 274.9, 265.8, 272.6, 294.7, 237.1, 263.5, 207.4, 245.6, 215.0 | 95.1, 78.2, 78.3 |

- Six idle launches are at the low level (77.9 to 78.7 MB). Three are at the high level (94.9,
  95.1 and 97.7 MB): the extra window drawable of the third-drawable note.
- The scroll run: 35,808 frames, none dropped, a peak footprint of 114.8 MB.
- Against the build before the snake rework and the collapsible panel (`036acab`; median 231.0 ms,
  range 209.1 to 264.7 over 50 launches), the first-rows median is 15.9 ms higher (+6.9 %), and
  the slowest launches (293.8 and 294.7 ms) are close to the gate. The measuring subagent judged
  this probably beyond run-to-run noise. A likely explanation, not a measured one: the right
  panel now starts collapsed, so at this window the centre is 1012 points instead of 660 and more
  message text is shaped per row on the first frame. Nothing was measured to confirm it.
- The idle high level reached 97.7 MB once, 2.3 MB under the gate.

**Other decisions of the maintainer in the round**, quoted from the question dialog of
2026-12-10 unless a message is named.

- The note order in the status bar: "The order stands (Recommended)": incomplete history, Git
  silence, refresh failed or repository gone, "Refreshing…" or the off note, then the stash note.
- The "Refreshing…" note, two details: "Both stand (Recommended)". When the watch comes back
  during the catch-up the note stays until the refresh ends; a retry while the watch is lost shows
  the off note. What the maintainer chose for the off note itself: "Two notes in turn
  (Recommended)": while the catch-up runs "Refreshing…", when it ends and the watch is still lost
  "Automatic refresh is off" until the watch is back, then no note.
- The stash note wording: "This stash is not in the rows loaded." It replaced the author's proposal
  "This stash has no place in the graph.".
- The two ignored-folder points of P3, (a) a deletion alone does not read the list again, and (b)
  a folder moved into a newly ignored place is not added until the next read: "Both stand
  (Recommended)". The PROPOSAL marks are removed in the
  [architecture decisions](decisions/adr/0084-read-the-ignored-folder-list-when-ignore-rules-change.md).
- The ahead and behind count: "Batches, parallel, cache"; the count limit "3 second safety net
  (Recommended)" (it replaces the 500 ms rule); the fallback "Retry on the next refresh
  (Recommended)". The details are in the architecture decisions.
- The GPUI pin: "Do it now, larger package". It replaced the answer of 2026-12-09, "1, but we dont
  need to rerun the benchmarks".
- Screenshots: "Yes, capture now (Recommended)", under a temporary exception, in the maintainer's
  words: "why your rules forbid you to take screenshots when I ask you explicitly to do so for a
  very specific task and application? this is not greenlight for everything is just a temporary
  and constrained exception". Scope as stated back: the gitMedussa window only, synthetic data
  only, for README images in this round.
- The README (his message): "The readme.md of the project needs also a fix, put it in this
  iteration. The Readme should start with information about the project for someone that doesn't
  have the context, what it is intended to do, what it features, why is special, what sets it
  appart, then can eventually add roadmap, and what currently is leading, which is some kind of
  status update should be at the bottom. Basically readme.md in a public repo should serve as a
  teaser first, if someone comes to the project needs to be excited about it. Ideally it would
  even include some screenshots, or mock ups. Probably write it as a marketing persona, not as an
  engineer, leaving the engineer created content in deep links". Pictures: "A as hero, B and C
  below (Recommended)".
- The README logo tile: "Like 1 and there's no light theme for the app. We could revisit if we
  ever put light theme in the app". Option 1 was to keep the dark tile.
- The README claims: "Add \"free forever\"". On the wording he said: "As I said I want a marketing
  specialist to write the Readme as a sales pitch. I reckon probably both are fine, one as a
  highlight and another one as an elaborated PR to promote the tool. The fact is that I am not a
  marketing specialist myself, so I'd recommend you spin 3 marketing agents, they come with wording
  proposals and they reach an agreement? Would that be possible?". Three Sonnet agents (medium
  effort) wrote proposals, read each other's, and met in two rounds and a vote. Their agreement
  (a working result of the agents, which the maintainer was shown) is the short line "It is free
  forever, with no paid tier, it is open source, and it needs no account." (2 of 3 votes) and the
  paragraph "Free forever, and open." (3 of 3) now in the README.
- Mac time: "Free now, start when ready" (the Mac stays unlocked and awake, and runs start when
  their package is ready, without asking again in this round).
- The snake head and the right panel decisions are recorded in the parts above ("An idea of the
  maintainer" to "A collapsible right panel") and in the design decisions.
- Screenshots in published documents: the maintainer said the status line shows the path, which is
  good, except in the README screenshots; he asked for the start of the path to be hidden, with a
  black or blurred box, so that only the part from the repository's folder onwards is visible, and
  for this to become a rule. In the words of this record: the start of the path in the status bar
  is redacted in every published screenshot. The rule is in `CLAUDE.md`. (His message gave an
  example path with a home folder; it is not repeated here.)
- Branch housekeeping, done on 2026-12-10 with the maintainer's agreement. His words: "Do as
  recommended with those branches. I agree." What was recommended: tag the two probe branches as
  `archive/...`, delete those two branches, and delete the branches already merged into `main`. The
  tags are `archive/it3-drawables` and `archive/it3-mem-investigation`; 65 merged remote branches
  were deleted.

**Test-first: uses of the approved exception in this round.** Code written without a test because
GPUI's test platform cannot observe it, collected from the packages' own records:

- The snake head: `paint_snake` (the head, tongue and eyes), and in the rework the trivial paint
  calls of the tail (`graph/tail.rs`).
- The collapsible panel: the `CHEVRON_LEFT` icon path and the strip's letter glyphs and arrows.
- The GPUI pin move: the window-opening wiring in `lib.rs`, the launch and the wiring of the first
  window (the entry code).
- The other packages of the round claim no use. The merge commits carry no report, so this was
  checked against the packages' decision records and the main agent's notes only. The STASH badge
  claims none; its text is not asserted because the test platform cannot read text.

**Process slips of the round**, from the main agent's notes. The panel package: a known-red test
(`418503a`), and later tests written after the code. Package P6b: the halt fix has no test, and a
Red expectation was corrected in the Green commit. A quote fault was caught in review: the design
record had put the main agent's own words ("too small, the tongue a sprout and the head a balloon
on a hairline") among the maintainer's; only "I think it doesn't look too much alike" is his. It
was corrected before the merge. The main agent told the maintainer wrongly that the snake's head
narrowed to the tail's width; it was corrected to him.

**Open points for the maintainer** (working choices of authors, not decisions; each is also in the
decision files):

- Snake: 360 points show eleven lanes, not twelve (twelve need 372). In the compact layout the
  labels column shrinks to 40 points first when the graph grows. The tongue colour and the look of
  the head, the seam at 125 % and 150 % scaling, and the size, are to be judged in the running app.
- Panel: with the panel collapsed, the layout stays compact between about 1002 and 1353 points of
  window width although the wide one would fit. A double click on the selected row collapses the
  panel and opens it again, with one extra read of the details. Escape with a panel opened by hand
  and nothing selected does nothing. The strip shows on the welcome page and the error page. A
  refresh that removes the selected commit selects `HEAD`'s commit, so the panel stays open. A
  slide animation was left to iteration 4 ("1. We may put slide in iteration 4 if I observe it
  being too ugly"); settled on 2026-12-10: not built.
- The wiring of the start-up work to the window handle (`when_opened`, a defer in the build
  closure) is the author's working choice.
- Batches of ahead and behind: 25 branches per batch, at most 64 names and 8 KiB per run, a cache
  of 4,096 pairs, 40 rows before the first layout (all working choices).
- The idle memory gate and the third drawable: were owed to iteration 4 (above); settled on
  2026-12-10: the gate is lifted to 120 MB and package I moved to iteration 5. The idle margin at
  the
  high level is 2.3 MB (97.7 MB against 100 MB in the close-out gate run), tied to the
  third-drawable question.
- The first-rows cost of the collapsed start: about 16 ms at the median (246.9 against 231.0 ms),
  with the worst launches (293.8 and 294.7 ms) near the 300 ms gate. To be measured and decided in
  iteration 4; the options are the maintainer's. Settled on 2026-12-10: accepted, not investigated
  ("Frankly 16ms are not something a human notices, not worth bothering"), and the gate is 350 ms.

**Leftovers and open points carried forward.**

- Windows hand tests, none done by 2026-12-09 (a first try on 2026-12-10 is noted under "Iteration
  4"): close and quit (#67847), glyph edges at scaling (#67659),
  right-to-left text, emoji, the taffy layout, tooltips on scroll, the macOS menu items (#67831),
  display sleep and wake, the strip and its stacked label, and the snake head.
- Git 2.31.0, the minimum: the reviewer of P6b could not run it, and no run on Git 2.31.0 is
  recorded in this round.
- `parse_autocrlf` reads values more loosely than Git does (found in P2, not fixed).
- A Windows within-tree move of a listed ignored folder (`target` to `old/target`) is expected to
  arrive as removed and added; unverified.
- Flaky tests: `watch_real` (flaked 2 of 4 full runs in the pin move; the base failed 3 of 10 under
  load), and a new one, `refs_later_than_the_wait_after_the_listing_hide_nothing` in
  `load_stash_reftable`. Investigated in iteration 4 (package 3); see the list above (one cause probable, not proven).
- In `crates/gitmedussa-core/src/store/batch.rs`, the guard on the report order in `work()`
  (`number > *last`) is untested (a refactor can remove it unseen), and `parse_batch` runs while
  the lock is held.
- The memory kept after a large diff stays a known issue (decided 2026-12-09); Windows behaviour
  is unknown.
- The threat model stays a PROPOSAL until the end-of-milestone security pass.
- A local macOS CI: planned for iteration 4 (package 2).
- Only a real Windows machine shows that Stop kills the real `git.exe`.

### Iteration 4: search and filter, fuzzy finder, repository tabs

**Goal.** Find things quickly and come back to the same place.

Iteration 4 is version 0.4.0 (decision of 2026-12-11).

**Demo.** Search commits by message line, author and hash. Open the finder with Cmd/Ctrl+P, and
the command palette with Cmd/Ctrl+Shift+P. Open several repositories in tabs, quit, and find them
again at the next launch.

**Mockup screen.** Finder.

**Decisions of the interview of 2026-12-10.** The maintainer answered in the question dialog and
gave the go for the iteration as explained ("ok, undertood. Go."). The full record is in the
[architecture decisions](decisions/adr/source-map.md#decisions-of-2026-12-10-interview-for-iteration-4-gates-tabs-saving-matcher) and the [design decisions](design/decisions.md).

- Gates: first rows 350 ms and idle memory 120 MB from this iteration on ("Lift to 350 ms", "Lift to
  120 MB now"); growth stays under 10%. The collapsed start's first-rows cost (about 16 ms) is
  accepted: "Frankly 16ms are not something a human notices, not worth bothering". No measurement
  step before the work. The end-of-iteration benchmark gates on the two limits and records,
  without gating: search time on 100,000 commits, memory with three tabs open, and first rows with
  restored tabs.
- Package I (the third window drawing buffer) moves to iteration 5: "Postpone it to iteration 5,
  hopefully by then there's something in the discussion, otherwise we reconsider between options 1,
  2 and 3, or others". The upstream discussion (zed-industries/zed discussion 68093) had no reply
  on 2026-12-10. The idle gate no longer waits for it.
- The panel slide animation is not built: "Number 2 is not needed, to me it looks good as it is,
  and is fast, which is normally a priority in this project."
- Search: typing in "Search commits" keeps the graph whole; matching rows are highlighted and the
  others dimmed, with a match count and next/previous (Enter, Shift+Enter). It looks in the first
  message line, the author and the hash, not the message body. Working choices, not asked:
  substring, case-insensitive; the hash by prefix; results grow while the history loads.
- Finder: open and recent repositories; branches, tags and stashes (Enter jumps to the item in the
  graph); changed files (Enter opens the diff: "Also files, opening the diff"); and commands.
  Commands are what the app can do, plus the mockup's write commands greyed out ("Same, plus writes
  greyed out"); a greyed-out command cannot run. Working choices, not asked: the files are those of
  the selected commit or of the work in progress; greyed-out commands rank below usable ones.
- Keys (Cmd on the Mac, Ctrl on Windows): +P finder with everything; +Shift+P commands only; +F
  caret in "Search commits"; +1..9 and Ctrl+Tab switch tabs.
- Matcher: `nucleo-matcher` alone, without `nucleo` and without rayon. The package measures the
  binary size before and after; more than 300 KB added comes back to the maintainer.
- Tabs: a background tab stays loaded; file watching goes on but the refresh runs when the tab is
  selected again. Opening a folder already open (or a subfolder of it) switches to its tab.
- Saving: open tabs, the active tab, 10 recent repositories, and the view choices, in one small
  line-based text file in the per-user application folder, written and parsed by us, no new
  dependency, never inside a repository. At launch only the active tab loads. A saved tab whose
  folder is gone keeps its tab and shows the message page with Close and Choose folder. Working
  choice, not asked: view choices are saved once for the app.
- A local macOS CI as a script in the repository, not a self-hosted runner. The flaky tests are
  investigated and fixed.
- At most two builds or test runs at once.

**Windows, tried on 2026-12-10.** The maintainer opened gitMedussa's own repository (1,334 commits)
on Windows: the first recorded run of a real repository there. Task Manager showed 34.7 MB (private
working set, not the same measure as the macOS footprint). The general view and the "Show details"
tooltip looked right ("I have not found anything, this screenshot shows the tooltip and the
general view, it looks good to me"). On the Mac the same repository showed 84.7 MB in Activity
Monitor at first and 51.1 MB after a while; not investigated. Still untried: close and quit, glyph
edges at scaling, right-to-left text, emoji, display sleep and wake, and that Stop kills the real
`git.exe`.

**Work packages.** Author and reviewer, model and effort. Merges are done by Haiku, low. Packages 1
to 8 go first, at most two builds at once; then 9, 11 and 12 after 5; then 10 and 13; then 14 and
15.

| # | Package | Author | Reviewer |
|---|---|---|---|
| 1 | Decisions and gates | Sonnet, low | Sonnet, low |
| 2 | Local macOS CI script | Sonnet, medium | Sonnet, low |
| 3 | Flaky tests | Sonnet, high | Sonnet, medium |
| 4 | Shared text input | Sonnet, medium | Sonnet, medium |
| 5 | Per-repository unit, one per tab, no behaviour change | Opus, high | Opus, medium |
| 6 | Settings store in the core | Sonnet, high | Sonnet, medium |
| 7 | Commit search in the core | Sonnet, high | Opus, medium |
| 8 | Matcher in the core, `nucleo-matcher` | Sonnet, medium | Sonnet, medium |
| 9 | Tabs | Sonnet, high | Opus, medium |
| 10 | Save and restore | Sonnet, high | Sonnet, medium |
| 11 | Search in the window | Sonnet, high | Sonnet, medium |
| 12 | Overlay and finder | Sonnet, high | Sonnet, medium |
| 13 | Finder sources and commands | Sonnet, high | Sonnet, medium |
| 14 | Benchmark extension, recorded not gated | Sonnet, medium | Sonnet, medium |
| 15 | Close-out | Sonnet, medium | Sonnet, medium |

Package I is not in this iteration (see above). The snake-head idea, first owed here, was built in
the fix round after iteration 3.

**Risks.** Search over 100,000 commits must not hold memory beyond the budget or block drawing.
Memory with several tabs open is recorded, not gated, in this iteration.
*As built (package 14):* the benchmark records, without a gate, the search time on 100,000 commits (two
queries), the idle memory with three tabs open and the first rows with restored tabs, in their own section of
the summary; see [the benchmark README](benchmarks/README.md#search-tabs-and-restored-tabs-recorded-not-gated).

### Iteration 4 outcome

Written on 2026-12-11. The iteration is finished. Updated on 2026-12-11 after the merge: the
maintainer merged it into `main` on 2026-12-11 (pull request #25; merged at 04:17 UTC), and it is
version 0.4.0, tagged `v0.4.0` on that commit (`e7dfba7`) without a release. Iteration 5 was
started on 2026-12-11 (see "Iteration 5" below). The work ran on the branch
`iteration/4-search-finder-tabs`; every package was built on its own branch, reviewed by a second subagent and merged into it by a Haiku subagent.
The tip before the close-out was `e5b8c2b`. Commits name the model that made them. The pull request
carries the full table of packages, subagents (model, effort, tokens, duration) and the list of
working choices.

**What was built.** Fourteen packages and one fix, all merged into the iteration branch.

- Package 1: the gates lifted to 350 ms and 120 MB, and the decisions recorded.
- Package 2: a local macOS CI script, `tools/ci-local.sh`, with the same steps as CI.
- Package 3: the flaky tests investigated and fixed (one cause probable, not proven).
- Package 4: one shared single-line text input.
- Package 5: one repository page per open repository, no behaviour change.
- Package 6: the settings store in the core, a per-user text file.
- Package 7: commit search in the core, in bounded slices.
- Package 8: the fuzzy matcher in the core, on `nucleo-matcher` without rayon (148,752 bytes added
  to the binary, under the 300 KB limit).
- Package 9: repository tabs.
- Package 10: tabs, recent repositories and view choices saved and restored.
- Package 11: commit search in the window, matches highlighted and the rest dimmed, with a count.
- Package 12: the overlay layer and the finder.
- Package 13: the finder's sources (repositories, branches, tags, stashes, changed files) and its
  commands (16 that run, 12 greyed out; 17 that run since About in 0.4.1).
- Package 14: the benchmark records the three new figures.
- Fix: reading the settings file on Windows waits a moment for a file another program holds (CI
  found a race with the replacing write).
- Package 15: this close-out.

**Benchmark: official attempt 1 passed all three gates** (the first attempt of three). The run is
on commit `e5b8c2b`, clean working tree, on the maintainer's Mac (M1 Pro, 16 GB, mains power),
dataset `synthetic-100k` (100,000 commits), release build. The script waited 0 s for its
conditions (load average 6.71 at the start, 5.34 at the end). Summary:
[iteration-4/attempt-1-20261210T212136Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4/attempt-1-20261210T212136Z/summary.md).

| Gate | Limit | Iteration 4 | Iteration 3 |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms (was 300) | median 211 ms, worst of 10 launches 225 ms: PASS | median 237, worst 244 |
| Idle memory | under 120 MB (was 100) | median 78.5 MB, worst of 3 runs 79.2 MB: PASS | median 80.2, worst 80.5 |
| Memory growth after five minutes of scrolling | under 10% | 0.1 % (103.2 MB to 103.4 MB): PASS | -4.1 % |

Recorded, not gated (decision of 2026-12-10):

- Search over 100,000 commits, from the query to the count settled: median 148 ms for a common word
  ("the", 28,825 matches, 18 slices) and 42 ms for a word that matches nothing (4 slices). The
  figure is paced by frames (one slice of about half a millisecond per frame), so it is the time a
  user waits, not processor time.
- Idle memory with three tabs of 100,000 commits each, all loaded: median 104.2 MB, worst of 3
  runs 120.4 MB. This is the worst case, three full histories.
- First rows with three restored tabs: median 227 ms, worst of 10 launches 232 ms (one tab loads).

The empty window to first frame was 195.6 ms from `main` (median), against 186.2 ms in the last
earlier result of this machine, which is the iteration 3 refs run (+5.0 %); the empty window's idle
footprint was 61.7 MB against 65.4 MB. The scroll frame median stayed at 8.3 ms (p95 8.6 ms, p99
10.8 ms; 0.2 % of 35,824 frames over 16.67 ms). The summary has the diff, speed and frame figures.

**Postponed.** Package I, the investigation of the third window drawing buffer, moved to iteration
5 by the maintainer on 2026-12-10. The upstream discussion had no reply that day. The panel slide
animation was not built, by the maintainer's decision.

**Windows.** Nothing of this iteration has been tried on Windows. CI builds and tests it for x64
and ARM64. Still untried from earlier iterations: close and quit, glyph edges at scaling,
right-to-left text, emoji, display sleep and wake, and that Stop kills the real `git.exe`.

**Open points that matter** (the pull request lists every working choice, none of them asked).

- Nobody has seen the new screens by eye except in the close-out screenshot: the tab bar, the search
  box and count, the dimming, the finder and its icons. The maintainer's demo is the first look.
- The working choices are listed for the maintainer to confirm or change: search matching and
  dimming; tab order, closing and width; the finder's wording, row limits and command list; what is
  saved and when; the three-tabs benchmark worst case.
- The design decisions file says the error page offers "Close and Choose folder"; the product's page
  offers "Retry" and "Open another folder". Neither was changed.
- A settings file that is damaged gives the defaults without a notice (there is no place for one).
- Not explained: the Windows ARM64 `work_tree_diff` fault 0xC0000142 seen in CI before this
  iteration; one failure of `stash_record_port_silence` under heavy load; one hung
  `work_tree_status` test binary; one `hdiutil` failure in the local package step. None was
  reproduced.
- Several `Red:` commits do not compile because the API did not exist yet, and some tests were
  written after the code; the pull request lists them. Code written under the standing exception:
  the pixel painting of the tab bar, the finder and the overlay, `launch` and `wire`, and quit.

### Iteration 4 fix round (0.4.1)

**Goal.** Give the product versions and a way to release them, and fix three things found after
iteration 4.

**Go.** The maintainer gave the go on 2026-12-11. The round runs on the branch `iteration/4-fixes`,
cut from main at `e7dfba7` (the merge of pull request #25, version 0.4.0). Work branches are
`it4f/<name>`, each in its own worktree. It ends with one pull request into main; the release of
0.4.1 follows only on the maintainer's word (see "How an iteration runs", step 11).

**Decisions of 2026-12-11.** The full record is in the
[architecture decisions](decisions/adr/source-map.md#decisions-of-2026-12-11-fix-round-after-iteration-4-versions-tags-and-releases) and the [design decisions](design/decisions.md).

- Versions: iteration 4 is 0.4.0, this round is 0.4.1, milestone 1 will be 1.0.0. The version lives
  in the workspace version of `Cargo.toml`; the installers' file names follow it.
- Releases: from 0.4.1 on, each version gets a tag `v<version>` on main and a GitHub release with
  the three installers. `v0.4.0` has no release. A CI workflow runs when the tag is pushed. Every
  release below 1.0.0 is a pre-release with a note that the installers are unsigned.
- About: a card on the overlay layer with the logo, the name, "Version 0.4.1 (e7dfba7)" and a link
  to the repository; from the Mac's application menu and from a finder command on both systems.
- Search: two arrow buttons in the search box (previous and next match), a short count ("2/2") in a
  narrow window.
- Tabs: a loaded tab is saved with the repository's root folder, not the folder that was opened.

**Work packages.** Author and reviewer, model and effort. Merges are done by Haiku, low.

| # | Package | Author | Reviewer |
|---|---|---|---|
| 1 | Version | Sonnet, medium | Sonnet, medium |
| 2 | About dialog | Sonnet, high | Opus, medium |
| 3 | Search arrows | Sonnet, high | Sonnet, high |
| 4 | Tab root | Sonnet, high | Opus, medium |
| 5 | Release workflow | Opus, high | Opus, high |
| 6 | Documents | Sonnet, medium | Sonnet, medium |
| 7 | Close-out | Sonnet, medium | Sonnet, medium |

### Iteration 4 fix round outcome

Written on 2026-12-11. Updated on 2026-12-11 after the merge and the release (see "After the
merge" below). The maintainer gave the go on 2026-12-11. The round ran on the branch `iteration/4-fixes`, cut from `main` at
`e7dfba7`; every package was built on its own branch `it4f/<name>`, reviewed by a second subagent
and merged into it by a Haiku subagent at low effort. The tip before this close-out is `4726873`.
The tag `v0.4.0` (annotated, on `e7dfba7`) was created and pushed on the maintainer's word on
2026-12-11, without a release. The merge commits below are the first-parent merges of the branch,
checked against `git log --first-parent e7dfba7..origin/iteration/4-fixes`. The pull request
carries the tables of subagents and of working choices.

**What was built.** The merges, in order.

| Package | What it was | Merge |
|---|---|---|
| 6 | The documents for versions, tags and releases, About, search arrows and the saved root | `7a9c5a0` |
| 3 | Previous and next arrows inside the search box, shown only with matches; a short count ("k/n") in a narrow window | `f9728ba` |
| 1 | Version 0.4.1 in `Cargo.toml` and `Cargo.lock`; `build.rs` bakes the short commit into the build; `version_text()` gives "Version 0.4.1 (abc1234)" | `87d614c` |
| 4 | A loaded tab and its recent entry are saved as the repository's root, so a restored tab has the right name; a folder on the command line switches to the saved tab that holds it | `cf5398e` |
| 2 | The About card on the overlay layer, from the Mac application menu and the finder command "About gitMedussa" (runnable commands 16 to 17, all commands 28 to 29); the logo is painted from a table of 35 path elements; the release binary grew by 16,672 bytes | `d81b4c9` |
| 5 | `.github/workflows/release.yml`, `packaging/release/release.sh` and its test (150 checks against a fake `gh`); `package.yml` can be called by the release workflow; `GITMEDUSSA_COMMIT` set in the Package and CI workflows | `4726873` |

Package 7 is this close-out. The CI Package run for the tip, 48750365060, and the CI run of the
package 5 tip were green on all three systems.

**After the merge (2026-12-11).**

- The maintainer merged pull request #26 into `main` on 2026-12-11 (merge commit `4e359d3`).
- Before the merge, GitHub code scanning raised three high alerts
  (`actions/cache-poisoning/poisonable-step`) on `package.yml`. They were fixed by the merge
  `aeb8396`: the Package workflow takes no `commit` input, and the release check and the build
  assert the checked-out commit. `tools/test_workflows.py` (20 tests) checks the workflow files for
  these safety rules.
- On the maintainer's word of 2026-12-11 the tag `v0.4.1` (annotated, on `4e359d3`) was pushed.
  The release workflow's first real run (run 48790206266) succeeded and published the pre-release
  "gitMedussa 0.4.1" with the `.dmg`, the two Windows setup files and `SHA256SUMS`.
- The maintainer tried 0.4.1 on the Mac and on Windows on 2026-12-11 and reported that search works
  on both and that the tab name works. Still untried on Windows: close and quit leaving no process,
  right-to-left and emoji text, display sleep and wake, and Stop killing `git.exe`.

**Defects found by the independent reviews, fixed before merging.**

- Package 1: a watched path that does not exist made cargo rerun the build script on every build;
  the first fix watched the nearest existing folder, and creating any unrelated branch then
  recompiled the crate. It now watches four files, each only when it exists.
- Package 2: the test of the version line compared `version_text()` with itself and never read what
  the card draws; the logo tests did not catch a wrong coordinate. The card now draws from one
  value kept at open, and the logo table is compared exactly with the SVG file.
- Package 4: no test ran the maintainer's scenario end to end; Retry rebuilt from the opened
  folder; a dead function was edited; and the package would have saved a git directory with a work
  tree elsewhere under the work tree, where git finds no repository. A flag from the core now keeps
  the opened folder for that case.
- Package 5: two safety lines at the publish moment had no test; nothing checked the release notes
  before publishing; and hardening: an explicit gate for release builds, no `${{ }}` inside any
  `run:` (this also closes a script-injection path in `package.yml` for pull requests from forks,
  read-only token, no secrets), the first-parent rule for "on main", timeouts, pinned actions.
- Package 3 was approved with no must-fix point.

**Benchmark: official attempt 1 of the round passed all three gates.** The run is on commit
`d81b4c9` (the tip before package 5, which changes no application code), clean working tree, on the
maintainer's Mac, dataset `synthetic-100k`. Summary:
[iteration-4-fixes/attempt-1-20261211T085024Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-4-fixes/attempt-1-20261211T085024Z/summary.md).

| Gate | Limit | Fix round | Iteration 4 |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 250 ms, worst of 10 launches 279 ms: PASS | median 211, worst 225 |
| Idle memory | under 120 MB | median 94.5 MB, worst of 3 runs 94.8 MB: PASS | median 78.5, worst 79.2 |
| Memory growth after five minutes of scrolling | under 10% | 2.5 % (105.3 MB to 107.9 MB): PASS | 0.1 % |

The load average at the start was 9.73 (iteration 4: 6.71): other subagents had just finished
building and testing, and one merge ran during the run. The empty window to first frame was 226.0 ms
(iteration 4: 195.6); the scroll frame median stayed at 8.3 ms (p95 10.6 ms, p99 15.5 ms; 0.5 % of
35,228 frames over 16.67 ms). Search for a common word settled in a median of 151.6 ms; three tabs
idle used a median of 104.3 MB (worst 124.3 MB); first rows with restored tabs 215.4 ms.

Idle memory was 16 MB higher and first rows about 40 ms slower than in iteration 4, so a subagent
(Sonnet, high effort) measured the iteration 4 build (`e7dfba7`) against the fix round build
(`d81b4c9`), alternating on the same machine on the same day: 14 idle runs and 6 first-rows
launches each. There was no difference between the builds. The idle footprint is bimodal on both,
about 74 MB or about 90 to 94 MB, decided by 5 s after launch; each build was on the high level in
6 of 14 runs. The whole difference is IOSurface, one extra window drawable of about 16.6 MB: the
third-drawable effect of [the research note](research/gpui-third-drawable.md), which has the
evidence. First rows, alternating and unloaded: `e7dfba7` median 226 ms, `d81b4c9` median 215 ms;
under deliberate load 475 to 650 ms. Read as (inferred): the three high idle runs of the official
run were draws of the high state, and its slower first rows were the machine's load. Not
established: what decides whether a run reaches the third drawable, and why today's levels (74 and
90 MB) are about 4 MB under those of the official runs (78.5 and 94.5 MB). The remedy for the
memory is the buffer work postponed to iteration 5. Suggested, not built: report the IOSurface
total beside the footprint, or run enough idle repetitions to show both levels.

**Limits and open points.**

- Nothing of this round has been seen by eye and nothing has been tried on Windows: the About card
  and its painted logo, the Mac menu item, the search arrows and their accent, the short count. No
  screenshot was taken. CI builds and tests Windows x64 and ARM64.
- The release workflow has run only against a fake `gh` for the calls that write to GitHub (create
  the draft, delete drafts, publish). Its `check` job has never run on a real tag. The first real
  run is the release of 0.4.1 (it ran on 2026-12-11, see "After the merge"). A temporary rehearsal workflow ran once on the work branch, was
  removed, and left no release, draft or tag.
- Pre-releases never become "Latest", so the repository shows no latest release until 1.0.0.
- Package 1: with reflogs off and a branch stored only in `packed-refs`, the baked hash can be
  stale until a recompile. The logic of `build.rs` has no unit test; it was checked in a scratch
  repository. A source archive without git was not tried.
- Package 2: the test cannot read rendered text, so a card drawing other text of similar width
  would pass; the logo test skips SVG elements other than path and circle. The Mac menu item with
  the window minimised was not tried.
- Package 3: "narrow" is the graph's compact layout, so it depends on the dragged panel widths. An
  arrow click during an input-method composition steps where Enter would confirm it.
- Package 4: an already-saved subfolder tab keeps the wrong name until it has loaded once; a
  command-line path through a symlink or in another spelling can still give a second tab; Windows
  path spellings are untested; the command-line walk is synchronous on the main thread before the
  first frame and could block on a hung network volume.
- Not in this round, still open from iteration 4: settings replaced by defaults when the file
  cannot be read at start; recents counting the open tabs; full paths in the finder.
- Several tests were written after the code or without a separate Red commit (packages 3 and 4);
  the pull request lists them. Code written under the standing exception: `logo::paint`,
  `logo::mark`, the About card's styling and colours, and the drawing and colours of the two search
  arrows. Outside the exception and without unit tests: the logic of `build.rs` and the workflow
  YAML (checked with actionlint and by CI runs).
- The working choices of every package were taken without asking and are listed in the pull
  request for the maintainer to confirm or change. The repository settings named there (a tag
  ruleset for `v*`, immutable releases, pinned actions) are information, not a change.

### Iteration 5: file history and blame

**Goal.** Answer "when was this introduced, and by whom".

**Demo.** Pick a file and see its history. Open blame and see, for each line, the commit and author
that last changed it, and jump from there to the commit.

**Mockup screen.** History.

**Go.** The maintainer gave the go on 2026-12-11. The iteration runs on the branch
`iteration/5-history-blame`, cut from main at `4e359d3`. Work branches are `it5/<name>`, each in
its own worktree. The version is 0.5.0, in the workspace `Cargo.toml` only; a release follows only on
the maintainer's word. The mockup is [History.dc.html](https://github.com/davidbejar/gitmedussa/blob/main/docs/design/mockup/History.dc.html).

**Decisions of the interview of 2026-12-11.** Recorded in the
[design decisions](design/decisions.md#iteration-5-file-history-and-blame) and the
[architecture decisions](decisions/adr/source-map.md#decisions-of-2026-12-11-interview-for-iteration-5-file-history-and-blame).
In short:

- Ways in: a "History" button in the diff header, an icon on changed-file rows, and a right-click
  menu with "File history", "File blame" and "Copy file path". The finder stays as it is.
- History starts at the commit the user came from and goes back, following renames. A line "Show N
  later commits" adds the later commits of the checked-out branch above. One "Uncommitted changes"
  row at the top when the file differs from HEAD.
- "Show in graph" closes the history and selects the commit in the graph. No syntax colours. The Diff
  view is the product's own, with its options.
- Blame is plain by default, with two switches, "Detect moved lines" and "Detect copied lines", off
  at every start. The history screen always opens in Diff view; "File blame" opens File view with
  blame on. Large and binary files follow the diff view's limit; blame can be stopped.
- The Windows title bar is forced dark by a Windows call. A settings file that cannot be read is kept
  as a backup with a notice. The finder shows `~` for the home folder. The caret of an empty text box
  is drawn before the placeholder.
- Benchmark: history and blame figures are recorded, not gated; the window-buffer memory is
  reported beside the footprint. The three existing gates stay the only gates.
- Not in this iteration: recents counting the open tabs, and the third window buffer.

**Work packages** (author; reviewer). The models, efforts and the merges by Haiku at low effort are
the main agent's plan as explained to the maintainer before the go, not separate decisions.

| Package | Author | Reviewer |
|---|---|---|
| 1. Documents and version | Sonnet, medium | Sonnet, medium |
| 2. File history in the core: two streamed git runs and their parser | Sonnet, high | Opus, high |
| 3. Blame in the core: streamed `git blame --incremental`, the two detection switches, partial results, stop | Sonnet, high | Opus, high |
| 4. The file on disk: data for the "Uncommitted changes" row, kept current by the automatic refresh | Sonnet, high | Sonnet, high |
| 5. History screen: header, commit list, Diff view, right panel, close, "Show in graph" | Sonnet, high | Sonnet, high |
| 6. File view and blame gutter | Sonnet, high | Sonnet, high |
| 7. History button in the diff header and the row icon | Sonnet, medium | Sonnet, medium |
| 8. Right-click file menu | Sonnet, high | Sonnet, high |
| 9. Dark Windows title bar | Sonnet, high | Opus, high |
| 10. Unreadable settings file kept as a backup, with a notice | Sonnet, high | Sonnet, high |
| 11. Finder paths with `~`, caret before the placeholder | Sonnet, medium | Sonnet, medium |
| 12. Benchmark: dataset with a long file, history and blame figures, window-buffer memory | Sonnet, high | Sonnet, high |
| 13. Close-out | Sonnet, medium | Sonnet, medium |

Package I (the third window drawing buffer) was moved here from iteration 4 on 2026-12-10
("Postpone it to iteration 5, hopefully by then there's something in the discussion, otherwise we
reconsider between options 1, 2 and 3, or others"). On 2026-12-11 the maintainer postponed it again:
it is not in this iteration. The upstream discussion (zed-industries/zed, discussion 68093) had no
reply on 2026-12-11. The clause "look at the discussion again when the review iterations are
planned" is from the text of the option the maintainer chose, "Postpone again, not in iteration
5"; the same option adds that the benchmark reports the window-buffer memory beside the footprint.

**Risks.** Blame on a long file with a long history is slow in Git itself; the view must show
partial results while it waits.

### Iteration 5 outcome

Written on 2026-12-12. The iteration is built and waits for the maintainer's merge. The work ran
on the branch `iteration/5-history-blame`, cut from `main` at `4e359d3`; every package was built on
its own branch `it5/<name>`, reviewed by a second subagent and merged into it by a Haiku subagent
at low effort. The tip before this close-out is `85df4864`. The merge commits below are the
first-parent merges of the branch, checked against `git log --first-parent 4e359d3..85df4864`. The
pull request carries the tables of subagents and of working choices. Version 0.5.0 is in the
workspace `Cargo.toml`. It is released only on the maintainer's word, after the merge: nothing is
tagged or published.

**What was built.** The merges, in order.

| Package | What it was | Merge |
|---|---|---|
| 1 | Version 0.5.0, the interview decisions recorded, the 0.4.1 records corrected | `6683906` |
| 11 | The finder shows the home folder as `~` in repository paths; the caret of an empty focused text box stands before the placeholder | `296d124` |
| 10 | A settings file that cannot be read is moved aside as a backup and a notice is shown | `ccf6725` |
| 9 | The native Windows title bar is forced dark and coloured to match the app | `36e9604` |
| 12 (A) | The benchmark dataset gains a long file with a rename; the window-buffer memory is recorded beside the footprint | `e8458d2` |
| 3 | Blame in the core: `git blame --incremental` read as it arrives, at a commit or for the file on disk, the two switches, stop | `fc7aad3` |
| 2 | The history of one file in the core: earlier and later commits, renames followed | `e339d78` |
| 5 | The file history screen: list, strip, Diff view, "Show N later commits", "Show in graph" | `fe90cfd` |
| 7 | The "History" button in the diff header and the history icon on changed-file rows | `10617e8` |
| 6 | The File view with the blame gutter and its two switches | `8921c1d` |
| 4 | The "Uncommitted changes" row, following the automatic refresh, with an uncommitted rename shown under its new name | `ebb2df6` |
| steadier tests | Tests that depended on machine speed made steady; a stalled read being replaced is tested on all three systems | `390dc4e` |
| 8 | The right-click menu on a file: "File history", "File blame", "Copy file path" | `dde32d3` |
| 12 (B) | The benchmark records the file history and the blame: five figures, recorded and not gated | `85df486` |

Package 13 is this close-out.

What the user gets:

- **The file history screen.** It takes the place of the graph. The list starts at the commit the
  user came from and goes back in time, following renames. When the file has later commits on the
  checked-out branch, a line "Show N later commits" at the top adds them above. The right side has
  a Diff view (the product's own, with its option bar) and a File view (the file as lines, with a
  blame gutter and two switches, "Detect moved lines" and "Detect copied lines", both off at every
  start). One "Uncommitted changes" row stands at the top when the file differs from the checked-out
  commit; it follows the automatic refresh, and an uncommitted rename shows under its new name.
  "Show in graph" closes the screen and selects the commit in the graph. Escape and the X close it.
- **Three ways in.** The "History" button in the header of the diff view; an icon that appears on a
  changed-file row under the pointer; and a right-click menu on files with "File history", "File
  blame" and "Copy file path". The menu's "File blame" opens the File view with blame on.
- **The Windows title bar** is the system's own, forced dark.
- **The leftovers.** A settings file that cannot be read is kept aside as a backup, with a notice
  (up to five backups are kept; see the [settings file](development/settings-file.md#a-file-that-cannot-be-used)). The
  finder shows `~` for the home folder. The caret stands before the placeholder of an empty box.
  Tests that depended on machine speed were made steady.

**Benchmark: official attempt 1 passed all three gates** (the first attempt of three). The run is
on commit `85df4864`, clean working tree, on the maintainer's Mac (M1 Pro, 16 GB, mains power),
dataset `synthetic-100k` (100,000 commits, with the long file), release build. The script waited 0 s
for its conditions; the load average was 5.76 at the start and 2.72 at the end. Summary:
[iteration-5/attempt-1-20261212T025544Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5/attempt-1-20261212T025544Z/summary.md).

| Gate | Limit | Iteration 5 | Fix round (0.4.1) |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 251 ms, worst of 10 launches 263 ms: PASS | median 250, worst 279 |
| Idle memory | under 120 MB | median 80.8 MB, worst of 3 runs 81.4 MB: PASS | median 94.5, worst 94.8 |
| Memory growth after five minutes of scrolling | under 10% | -0.2 % (105.7 MB to 105.5 MB): PASS | 2.5 % |

Recorded, not gated (decision 13 of 2026-12-11), on the dataset's long file `src/graph/layout.rs`
(4,985 lines; 2,040 entries in its history across the rename), three launches each:

| Figure | Median |
|---|---|
| First history entry | 51.0 ms |
| Full history list | 382.5 ms |
| Text of the file | 51.7 ms |
| First blame result | 333.8 ms (includes the product's own wait of 200 ms before a blame starts) |
| Complete blame | 1,219.1 ms (the slowest launch 1,408.8 ms) |
| Idle memory with the history open | 103.3 MB (102.9 to 106.7) |

The 103.3 MB was read on the high window-buffer level: three window drawables, 49.9 MB of IOSurface.
Every other idle run of this result was on the low level (two drawables, 33.3 MB). The figure is
therefore not comparable with the 80.8 MB of the idle gate, which was on the low level. One
drawable is about 16.6 MB (49.9 less 33.3), so, arithmetic only: the history itself costs about 6
MB on top of the 80.8 MB plus one drawable. That is arithmetic on three launches, not a
measurement of the history's own memory. See [the research note](research/gpui-third-drawable.md).
The blame is measured after the history list is complete, so git's caches are warm and the blame
runs alone; the menu's "File blame" starts both at once.

Other recorded figures: search for a common word ("the") settled in a median of 187.1 ms (fix
round 151.6 ms); three tabs idle used a median of 106.8 MB; first rows with restored tabs were
256.5 ms (fix round 215.4 ms). The empty window to first frame was 225.0 ms (fix round 226.0 ms).
The scroll frame median stayed at 8.3 ms, p95 12.5 ms (fix round 10.6 ms), p99 16.6 ms.

Read honestly from the comparison table of the summary:

- The single scroll launch's first rows were 280.6 ms against 209.2 ms in 0.4.1. That is one
  launch and not a gate. The ten gated first-rows launches are unchanged (median 250.9 ms against
  250.2 ms). The run was not repeated.
- The scroll frame p95 is 12.5 ms against 10.6 ms. Frame timing is recorded and never gated.
- The machine was loaded while the run went: the load average was 5.76 at the start (it is in the
  run conditions). A possible reason for the load, not established and not checked against this run: a
  leftover test run of the analysis script of a review (a Python job, which the script's wait for
  quiet conditions does not see). No cause is claimed for the slower scroll launch or the higher
  p95.
- The idle memory on the dataset is 80.8 MB against 94.5 MB in 0.4.1. This is consistent with the
  window-buffer level: every idle run of this result was on the low level. The 0.4.1 result did not
  record the level; the fix round outcome above reads its idle runs as the high level, which is an
  inference. So the difference is not shown to come from the program.

**Postponed.** Package I, the third window drawing buffer, by the maintainer's decision 12 of
2026-12-11 ("Postpone again, not in iteration 5"). The benchmark now reports the window-buffer
memory beside the footprint, which it did not before. Recents that count the open tabs: not in
this iteration (decision 11). Both stay in the table of open points at the end of this document.

**Windows.** Nothing of this iteration has been tried on Windows beyond CI, which builds and tests
x64 and ARM64. That includes the dark title bar and the stop of `git` processes on closing.

**Release.** 0.5.0 is released by the maintainer's word after the merge, by pushing the tag (see
"How an iteration runs"). Nothing is tagged.

#### Open points for the maintainer

Collected from the as-built sections and the packages' reports. Each pointer holds the full
text. The differences from the mockup are listed in full in the same sections. The main ones are:
in package 5, the strip has no +/- counts, the close button is a character, the footers are 54 px
list items and the header is a row of two halves; in package 6, the system's monospace font
(Menlo, Consolas) in place of the mockup's JetBrains Mono, the hover on a whole block, lines cut at
4,096 bytes with a marker, and the delays of 200 ms and 1 s before a blame starts. **Nothing here was asked of the maintainer**, except where a decision is named: every point
is a working choice of a package author, or a fact found on the way, and each can be changed.

*1. Almost nothing of this iteration was seen on screen.* Every look was checked from code and
tests. The history screen on the File side, with the blame gutter and the two switches, was first seen in
a README screenshot of 2026-12-12 (taken by a subagent, and looked at by it and by a reviewer, not
by the maintainer); the main window was retaken in the same round. Still unseen by anyone: the Diff side of the history, "Show N later commits", "Renamed to
...", the right-click menu, the hover icon, the History button, and everything on Windows. A list to
try by eye:

- The history screen: the list, the strip, the two stacked headers (the strip and the diff view's
  own file header), "Show N later commits", the "Uncommitted changes" row and its strip text, and
  "Renamed to ...". What the reviewer of the screenshot noticed in the History list: the "Uncommitted
  changes" row reads as a bare heading with much padding and no detail.
- The File view: the gutter widths, the band colours, the 1 px line between blocks, the strip with
  the two switches above the text, and the hover. What the reviewer noticed in the screenshot: the
  gutter's ages ("6y ago") read differently from the graph's wording ("5 years ago") for the same
  dates (a rounding difference); and author names are cut in the gutter ("Ines Marqu...").
- The menu: its look, the highlighted row, no icons and no "⌥⌘C" hint against the mockup.
- The row icon covering the line-count badge on hover, and the clock icon, which is drawn in code.
- On Windows: the dark title bar (any white flash at start; the colours), `~\` in the finder,
  Ctrl-click and right-click.

*2. Choices about what the screens do* ([design decisions, package 5](design/decisions.md#the-file-history-screen-as-built-iteration-5-package-5),
[package 6](design/decisions.md#the-file-view-and-the-blame-as-built-iteration-5-package-6),
[package 4](design/decisions.md#the-uncommitted-changes-row-as-built-iteration-5-package-4)):

- **Typing in the toolbar's search box while the history is open** filters the graph underneath,
  which is hidden, so nothing shows the result. Should focusing the search close the history? Open.
- **"File blame" on an uncommitted file** opens with the checked-out commit selected, not the
  "Uncommitted changes" row. The blame shown is the committed file's, and no line says "Not
  committed yet" until the top row is clicked. Decision 2 was followed literally; decision 3
  suggests the file on disk. One small step would select the uncommitted row when the menu was
  opened from an uncommitted file.
- **After a switch change** the gutter is cleared and refilled as results arrive (decision 7 as
  worded). The alternative, to keep the old gutter until the new run is complete, is recorded in
  the package 6 section; it was the first version and the review changed it.
- **"Detect copied lines" implies "Detect moved lines"** (git's own rule): the moved switch shows
  checked and disabled meanwhile.
- **The blame strip sits above the text,** not in the header, because it overlapped the Diff / File
  switch.
- **A deleted file's row** says "File deleted" and shows no text. The alternative is the file as it
  was before.
- **The gutter entry shows only at the first line of a block** (as in the mockup), so a long block
  can fill the screen with no attribution. Pinning it is about 20 lines.
- **Band colour comes from the commit id,** not from the graph's lane colour as in the mockup.
- **Clicking a blame switch moves the keyboard to the text;** a click on a commit row gives it back
  to the list. Reported by the File view's reviewer, not confirmed from the code in the close-out
  review; to try by eye.
- **An uncommitted rename:** the History button, the icon and the menu ask the history under the
  OLD name; the row compares the old file with the file on disk under the new name. Git decides
  what counts as a rename. A file renamed after the start commit has no row.
- **History screen:** all rows are kept in memory (15.8 MB for 100,000 rows); a failed run for later
  commits shows nothing, no line and no error.
- **Silent gaps of the "Uncommitted changes" row:** a file past the panel's 1,000-entry limit; a
  file whose only change a clean filter hides; and a row that says nothing differs (a staged change
  undone on disk; `git rm --cached` with the file left).
- **The MD5 button on the uncommitted row** answers "not available", as in the graph's diff of
  uncommitted files. The row's diff is read again in the background while the File side is shown
  (an accepted small cost).
- **The menu** ([package 8](design/decisions.md#the-right-click-menu-on-a-file-as-built-iteration-5-package-8)):
  there is a one-frame window in which a refresh can make the menu open for the row now at that
  position; a staged copy asks the history of its source; conflicts "added by us", "both added" and
  "deleted by them" have the items on and the other three have them off; there is no keyboard way to
  open it; stash rows have history and blame off; the menu works while a history is open and
  replaces it. A name that is not UTF-8 turns "Copy file path" off; names are copied unquoted;
  Ctrl-click on a Mac opens the menu (read in the framework's source, not tried).

*3. Choices in the core* ([architecture decisions, package 2](architecture/notes/file-history-runs.md),
[package 3](architecture/notes/blame-core.md)):

- **History:** a merge is a row only when it changed the file against its first parent; renames are
  followed forwards for later commits at one extra `git` run per move (cap 32; renames on side
  branches are not followed); copies are rows; names with a colon are refused on Windows. Merge rows are the maintainer's to
  drop (the package 2 section says how). `core.precomposeUnicode` was verified by one manual try;
  `--no-follow` since 2.31 is read from the source only.
- **Blame:** `.mailmap` is applied to names (git does it and it cannot be switched off); during a
  merge the work-tree blame credits the merged branch; `--no-ignore-revs-file` is always passed. A file new on the merged branch is reported as not in
  HEAD; a file converted by a filter or a working-tree encoding is refused.
- **Not verified on git 2.31.0,** the oldest Git the product supports ([minimum Git
  version](decisions/adr/0089-require-git-2-31-0.md)): everything of the history
  and the blame was run on git 2.54 only. The documents say which options are read from the Git
  source at v2.31.0 and which only assumed.

*4. The leftovers* ([settings file](development/settings-file.md#a-file-that-cannot-be-used),
[title bar](decisions/adr/0111-force-the-native-windows-title-bar-dark.md)):

- **Settings backup:** at most five backups are kept; a second running instance saves nothing.
- **Finder:** `~\` on Windows. **Caret:** a 3 px inset in an empty box.
- **Windows title bar:** the colours are a working choice (the tab strip's colour and the primary
  text colour; the caption and text colours replace the user's "Show accent colour on title bars"
  setting and may remove the difference between an active and an inactive window; on Windows 10
  before build 18985 the colour calls fail quietly and the bar may stay light). A white flash at start is possible, because GPUI shows the window before the call
  runs; a follow-up would be to show the window only after the first frame. On a Mac in light mode
  the native bar does not match. Nothing of it was seen on Windows.

*5. Found on the way, older than iteration 5* (reported by the packages' authors; not in the
decisions documents, so not checked again by the close-out except where noted):

- The stall timer of a git reader starts when the process is created. On a slow Windows machine a
  held-down arrow key can keep killing fresh readers until the key is released (commit details and
  the diff share the design).
- A load whose branch list takes over 250 ms to arrive shows no stashes until the next refresh
  (the 250 ms wait is documented in `crates/README.md`).
- Six wall-clock bounds remain in core unit tests (`details/compute_tests.rs:158`,
  `diff/words.rs:609`, `file_log/pump.rs:179`, `diff/aligned.rs:478`, `diff/pairing.rs:572`,
  `diff/inline.rs:378`) and one in `gitmedussa-core/tests/file_log.rs:786-792`. The close-out
  checked that these lines hold such bounds at this tip.

*6. The benchmark* ([benchmark document](benchmarks/README.md#file-history-and-blame-recorded-not-gated)):

- The scroll start may be worth watching in the next official run: its first rows were 280.6 ms
  against 209.2 ms in 0.4.1 and its frame p95 12.5 ms against 10.6 ms, in a run made on a loaded
  machine and not repeated (see above).
- There is no warm-up launch for the history scenario, so the first of its three launches may be
  the coldest.
- The first blame figure includes the product's 200 ms settle.
- The memory with the history open is on the high window-buffer level (see above).
- The dataset's head changed against iteration 4 (the long file was added) with the graph
  unchanged. The dataset's pack could be repacked from 127 to 51 MiB; that was reported by the
  package's author and is not done or recorded elsewhere.
- The synthetic blame is easier than a real file measured earlier on another repository (13,462
  lines, 2,815 commits, 3.1 s plain, 13.7 s with copy detection; see the
  [architecture decisions](decisions/adr/0109-stream-blame-with-git-blame-incremental.md)).
  The synthetic file is 4,985 lines and its blame took 1.2 s. The ratio is not quoted here because
  the documents do not hold the comparison.

*7. Method.*

- **Test-first was not followed in places.** Taken from the packages' reports as passed on to the
  close-out; the decisions documents do not list them, so the pull request's tables are the place
  to check: the history screen's first view commit; the stop paths of packages 4 and 6, written
  before their tests; several tests that passed at once as characterization tests; intermediate
  commits of package 4 that fail the lint check.
- **Code written under the standing exception** (approved 2026-12-04): the pixel painting of the
  history list, the strip, the File view body, the menu and the row icon; and the installation of
  the Windows title bar.

*8. Not verified.* Anything on Windows beyond CI (CI builds and tests x64 and ARM64). The history
and the blame on git 2.31.0 (see 3). Most of it by eye (see 1: only the File side with blame was seen, in a screenshot).

*9. Housekeeping left to the maintainer* (found by the main agent, not in the repository): old
iteration 4 worktrees and their build output (about 55 GB) under `.worktrees/`; old dataset cache
folders; about 70 temporary folders left by an older test fixture on 7 December in the system
temporary folder; the untracked `docs/.Rhistory`.

### Fix round 0.5.1

**Goal.** Fix and complete the file history, blame and graph work of iteration 5 as the maintainer
tried it: dividers that can be dragged, collapsible side panels, the snake head of a stash, and four
open points of iteration 5.

**Decisions of 2026-12-12.** The maintainer decided these in a question dialog. The full record is
in the [design decisions](design/decisions.md).

- Version: this round is 0.5.1. The version lives in the workspace `Cargo.toml` only. Nothing is
  released until the maintainer says so.
- Show blame: from the Diff side of the file history, one click on the box or the label switches to
  the File side with blame on.
- Dividers: the edge of the right details panel is draggable, as the left panel's already is. In the
  file history, the edge between the commit list and the Diff or File view is draggable. In the File
  view, the edge between the blame gutter and the code is draggable. In the graph there are three
  edges: after the branch labels, after the lanes, and the date column.
- Limits: each divider has a minimum and a maximum. A double-click puts it back to its default. In a
  narrow window the panels shrink to fit, and the saved widths are not overwritten.
- Saving: sizes and collapsed states are saved in the settings file, one set for all tabs, and kept
  across restarts.
- Collapsing: a collapsed side panel leaves a thin vertical strip with its name. The right panel's
  strip says "Details" as today. The left panel becomes collapsible too, and its strip says
  "Branches". The strip's arrow is replaced by our own drawing of a window with a side bar.
- Shortcuts: Cmd+B (Ctrl+B on Windows) toggles the left panel. Cmd+Alt+B (Ctrl+Alt+B) toggles the
  right panel. Both are also commands in the finder.
- Stash rows: a stash gets a smaller snake head, called "D2". It is the uncommitted head's shape in
  outline, with a dashed jaw, a forked tongue and two eyes. The uncommitted row keeps its filled head.
- Open points of iteration 5, taken: (a) "File blame" from an uncommitted file opens the history with
  the "Uncommitted changes" row selected, the File side, and blame on. (b) When a block's first line
  scrolls off the top of the blame gutter, the block's author, age and hash stay shown at the top.
  (c) The "Uncommitted changes" row looks like a real row, with a marker and a detail line. (d)
  Focusing the toolbar's search box while a file history is open closes the history.

**Branch and outcome.** The round runs on `iteration/5-fixes`, cut from main at `5065572`, the merge
of pull request 27 on 2026-12-12. Each package works on its own branch `it5f/<name>`. Its outcome is
in "Fix round 0.5.1 outcome" below.

### Fix round 0.5.1 outcome

Written on 2026-12-13. The round is built and waits for the maintainer's merge. It ran on the branch
`iteration/5-fixes`, cut from `main` at `5065572`; every package was built on its own branch
`it5f/<name>`, reviewed by a second subagent and merged into it. The tip before this close-out is
`07859676`. The merge commits below are the first-parent merges of the branch, checked against
`git log --first-parent origin/main..origin/iteration/5-fixes`. Version 0.5.1 is in the workspace
`Cargo.toml` (checked at this tip). It is released only on the maintainer's word, after the merge:
nothing is tagged or published. **Nothing of this round was seen on a screen**: everything was
checked from code and headless tests, and the checklist at the end of this outcome says what to look
at.

**What was built.** The merges, in order. The "as built" notes are in the
[design decisions](design/decisions.md) and the [architecture decisions](architecture/notes/index.md).

| Package | What it was | Merge |
|---|---|---|
| 2 | "Show blame" works from the Diff side of the file history: one click on the box or on the label switches to the File side with blame on | `e1a65c07` |
| 1 | Version 0.5.1 and the decisions of the round recorded | `67ef1552` |
| 8b | The blame entry stays pinned at the top of the gutter when a block's first line scrolls off; the "Uncommitted changes" row of the history list is a real row (a "WIP" marker and a detail line) | `d94f6abd` |
| 7 | Stash rows of the graph get the lesser snake head "D2": outline, solid crown, dashed jaw, forked tongue, two eyes | `28fe8b20` |
| 8a | "File blame" on an edited file opens on the "Uncommitted changes" row; focusing the toolbar's search box closes an open file history | `d1d08dce` |
| 3 | The shared divider (`shell/divider/`): limits, double-click reset, sizes saved at the end of a drag, shrinking to fit without overwriting; the left panel's edge uses it | `43bf659e` |
| follow-ups | Follow-ups from the reviews: tests of "Show blame", the pinned blame entry takes the mouse, a smoother stash head outline | `7bd3deee` |
| 5 | The history list's edge and the blame gutter's edge are draggable, with limits, reset and saved sizes | `77778bb2` |
| 4 | The right panel's edge on the shared divider; the left panel collapsible to a "Branches" strip; our own side-bar glyph; Cmd/Ctrl+B and Cmd+Alt+B / Ctrl+Alt+B, finder commands and View menu items | `c1a84306` |
| 6 | The graph's column edges show a line under the pointer, reset on a double-click and are saved when a drag ends | `721b0bf4` |
| allocation trim | Icon shapes are built once and reused, and a redraw of the window allocates less than in 0.5.0 | `07859676` |

Package 9 is this close-out (the benchmark result and these documents).

**What the user gets, in short.**

- Dividers can be found and moved. The 6 point strip is invisible at rest; under the pointer a 2
  point line shows in the accent colour at 60 %, and while dragged it is the accent colour at full
  opacity. This is a working choice of the orchestrator, not a decision of the maintainer. Each
  divider has a minimum and a maximum; a double-click puts it back to its default; the size is
  saved when a drag ends, not while it moves; a window too narrow for the saved sizes shows the
  panels narrower and keeps the saved sizes.
- The edges: the left panel's (as before, now on the shared divider), the right panel's, the
  history list's, the blame gutter's, and the graph's column edges (five in the wide layout, three
  in the compact one, which already existed in 0.5.0 but could not be found).
- The left panel collapses to a 28 point "Branches" strip, as the right one does to "Details", with
  our own side-bar glyph. Keys: Cmd+B / Ctrl+B for the left panel, Cmd+Alt+B / Ctrl+Alt+B for the
  right one; both are finder commands and View menu items. The left panel's collapsed state is saved.
- Stash rows have the D2 head. "File blame" on an uncommitted file opens on the "Uncommitted
  changes" row. The blame entry stays pinned at the top of the gutter. The "Uncommitted changes" row
  of the history list is a real row. The toolbar's search box closes an open file history.
- Allocations of one full-window redraw (500 commits, measured by tests in `tests/graph_alloc.rs`,
  wide layout / compact layout): 0.5.0 2641 / 1965; now 2459 / 1784 with the left panel open and
  2230 / 1555 with it collapsed.

**Benchmark: official attempt 1 passed all three gates.** The run is on commit `078596762d`,
working tree clean, on the maintainer's Mac, dataset `synthetic-100k`. Summary:
[iteration-5-fixes/attempt-1-20261213T000406Z](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/iteration-5-fixes/attempt-1-20261213T000406Z/summary.md).

| Gate | Limit | Fix round 0.5.1 | Iteration 5 (0.5.0) |
|---|---|---|---|
| First rows drawn, warm start | under 350 ms | median 217 ms, worst of 10 launches 242 ms: PASS | median 251, worst 263 |
| Idle memory | under 120 MB | median 78.4 MB, worst of 3 runs 79.2 MB: PASS | median 80.8, worst 81.4 |
| Memory growth after five minutes of scrolling | under 10% | 0.8 % (107.0 MB to 107.8 MB): PASS | -0.2 % |

The figures of the first and second columns are those of the two summaries; the gate rows are
"Gates" in each. From the table "Compared with the previous result" (previous: iteration 5, attempt
1): first rows (median of the ten gated launches) 250.9 ms to 217.5 ms (-13.3 %); the empty window
to first frame 225.0 ms to 200.4 ms (-10.9 %); idle footprint with the repository 80.8 MB to 78.4 MB
(-3.0 %); empty window idle footprint 63.8 MB to 61.3 MB (-3.9 %); the scroll launch's first rows
280.6 ms to 210.7 ms (-24.9 %); the scroll frame median 8.3 ms and 8.3 ms, p95 12.5 ms to 8.5 ms,
p99 16.6 ms to 10.8 ms. Of 35,849 scroll frames 52 (0.1 %) were over 16.67 ms.

Other recorded figures (not gated): search for a common word ("the") settled in a median of 161.2 ms
(0.5.0: 187.1 ms); first rows with restored tabs 229.9 ms (0.5.0: 256.5 ms); the history list
complete after a median of 388.2 ms (0.5.0: 382.5 ms), the first blame result after 322.9 ms and the
complete blame after 1,223.4 ms (0.5.0: 333.8 and 1,219.1); the file's text after 51.6 ms; change on
disk to the view 316.0 ms; idle processor use with the watcher on 0.00 % of one core.

**Conditions of the run, said plainly.** The load average at the start was 5.92 (5.26 and 3.72 over
the longer spans; at the end 2.82), which is higher than on a quiet machine. Three small leftover
waiting scripts of earlier subagents were alive during the run; they wake every 3 to 10 seconds to
look for a process. That is the orchestrator's observation (seen in the process list just before the
run, gone when checked after it), not recorded in the result files. The script's conditions held
(it waited 0 s) and the run is official. No cause is claimed for any figure. The run was not
repeated. The comparison is one run against one run, both taken under load (load average at the
start 5.76 in 0.5.0, 5.92 now); the faster figures are not shown to be improvements made by this
round.

**Window-buffer level (recorded, not gated).** The three-tab idle footprint is 120.5 MB (median of
three, 120.2 to 120.9) against 106.8 MB in 0.5.0, and the footprint with the history open is 100.5
MB (median; 100.3 to 103.7) against 103.3 MB. The IOSurface columns of the two summaries show:

| Run group | 0.5.0 footprint | 0.5.0 IOSurface, drawables | Now footprint | Now IOSurface, drawables |
|---|---|---|---|---|
| idle, empty window | 63.8 MB | 33.3 MB, 2 (low) | 61.3 MB | 33.3 MB, 2 (low) |
| idle with the repository | 80.8 MB | 33.3 MB, 2 (low) | 78.4 MB | 33.3 MB, 2 (low) |
| idle with three tabs | 106.8 MB | 33.3 MB, 2 (low) | 120.5 MB | 49.9 MB, 3 (high) |
| history open | 103.3 MB | 49.9 MB, 3 (high) | 100.5 MB | 49.9 MB, 3 (high) |

(Footprints are the medians of the group; the IOSurface and drawables are the same in the three runs
of each group in both summaries.) So in this run the three-tab runs, which were on the low level in
0.5.0, were on the high level: all three runs read 49.9 MB and three drawables. The footprint rose
by 13.7 MB (106.8 to 120.5) while the IOSurface rose by 16.6 MB (33.3 to 49.9), one drawable. The
part of the footprint that is not IOSurface was 73.5 MB in 0.5.0 and is 70.6 MB now (120.5 less 49.9
for the median run); the history runs the same way: 53.4 MB (103.3 less 49.9) in 0.5.0 and 50.6 MB
(100.5 less 49.9) now. That is arithmetic on three launches, not a measurement of what the program
uses; it shows that the rise of the three-tab figure is the window buffer level, not more memory
held by the program. The empty-window and with-repository groups were on the low level in both results, and the history runs were on the high level in both. The figures are
recorded, not gated, and the memory gate reads the idle run, which was on the low level. See [the
research note](research/gpui-third-drawable.md).

**Windows.** Nothing of this round has been tried on Windows beyond CI. (The maintainer saw the
dark Windows title bar of 0.5.0 on 2026-12-12 and said it looks good.) That includes the stash head
at 100 %, the dividers, the strips, the glyph and Ctrl+Alt+B with an AltGr keyboard.

**Release.** 0.5.1 is released by the maintainer's word after the merge, by pushing the tag (see
"How an iteration runs"). Nothing is tagged.

#### Open points for the maintainer (fix round 0.5.1)

**All of these are open. Nobody but the maintainer decides them.** Each was found or chosen during
the round; the round took the conservative choice named in each, and each can be changed.

1. *Should a details panel closed by hand stay closed, and one opened by hand stay open, across
   selection changes and restarts?* Today (rule of 2026-12-10) the manual choice ends at the next
   selection change, so the right panel's collapse is not saved, although decision 5 says collapsed
   states are saved. Yes: the right panel's collapse is saved and kept, and the automatic rule (open
   on a selection, close when nothing is selected) is given up or limited. No: the rule stays and
   the right panel's state is never saved.
2. *Should the one-column graph shown while a diff is open (`graph/view/narrow.rs`) get the D2 stash
   head too?* It keeps the old dashed stash marker. Yes: its marker is a smaller, separate drawing
   and would need its own D2 form. No: the two graphs differ for stashes.
3. *Should the blame gutter's default width (216) grow?* It still cuts author names. A wider default
   changes the saved-size default and the room left for the code in a narrow window.
4. *A double-click on a graph column edge resets both columns that edge moves (so resetting the
   labels edge also returns the lanes to automatic). Keep, or reset only the column on the left?*
   Keep: one action puts every column that edge moves back. Left only: a reset touches one column,
   and the SHA column, which has no edge of its own on its right, could not be reset by an edge.
5. *The compact graph layout has no column header, so its edges are found only by the hover line.*
   Should it get a header or a visible resting mark? Today it has neither.
6. *The divider look is a working choice of the orchestrator:* nothing at rest, a 2 px accent line
   at 60 % under the pointer, full accent while dragged. The alternative is an always-visible line.
   It would change every edge and cost a quad per divider at rest.
7. *With the left panel collapsed the graph stays in the compact layout however wide the centre is,*
   because the layout is chosen as if both panels were open. Should it choose from the room it
   really has? That would switch layout when a panel is collapsed.
8. *On Windows, Ctrl+Alt+B is bound only outside text boxes (AltGr), and it still works while a
   right-click menu is open* (source: the package 4 re-review, a reading of the key contexts, not a
   test). Keep both, or bind it in text boxes too (AltGr+B types a character on
   some keyboards, for example Czech and Slovak), or make it do nothing while a menu is open.
9. *The left panel's control sits at the right end of the filter row and takes 36 px from the filter
   box (134 px left at the panel's minimum width).* Keep, or move it to a row of its own (which costs
   a row of height).
10. *The icon cache holds up to 256 shapes (about 590 KB at worst, 50 to 150 KB in a normal session)
    and nothing frees it when scrolling stops; a frame with more than about 130 icons rebuilds some
    each frame.* Keep, or free it after idle (a timer, against the rule of nothing running at rest),
    or raise the bound.
11. *The stacked letters of the collapsed strips are one element per letter.* About 30 allocations
    per redraw (an estimate, not measured) could be saved by a change that alters what the tests
    read. Do it or not.
12. *A flaky test:* `pause_remembers_a_real_change_for_resume` in
    `gitmedussa-core/tests/watch_real.rs` failed once in a reviewer's full run under load and passed
    alone (25 of 25). Not investigated further.
13. *A stand-in `git --version` test process was once left running for 17 minutes after a test run
    (parent gone).* Not reproduced. A cheap safeguard would be to make the pass-through stand-in
    exit when its parent changes (`examples/history-stand-in-git.rs`). Not done.
14. *The restart test of the history dividers checks the restored sizes through the settings, not by
    drawing the history screen in the second window.* Should it draw the screen? A stronger test
    that costs more to write.

#### Where the method was not kept

Plain facts, as reported by the round's packages and the orchestrator:

- The allocation bounds in `tests/graph_alloc.rs` were set from measurement after the code, not as
  a failing test first. (The cache and the icon equality test were written test first; the tests of
  the cache's generations were added after review.)
- Commit `7c40a6fb` is labelled `Test:` and carries a small production change (the boxed click
  listeners are trimmed).
- The finder key-hint test was fixed after a Windows CI failure, not before it (the repository's
  fix is `eebf00a4`: the test reads the keymap so that the Windows context rule is tried on any
  host). The Windows CI then found a real defect: the right-panel key did nothing on the welcome
  screen. It was fixed test first (`2c3c3179` Red, `d077b35a` Green).
- The orchestrator told the maintainer at the start of the round that only the left panel's edge
  was draggable. That was wrong: 0.5.0 already had a draggable right edge and draggable graph column
  edges, hard to find.

#### Code written under the standing exception

The exception of 2026-12-04 (code the test platform cannot observe: pixel painting). Taken from the
"as built" notes of this round; where a note does not use the words "standing exception" it says
the look was not seen or not observable, and that is what is listed. Geometry that feeds the
painting (sizes, positions, colours, which quad is painted) was tested.

- The stash head's painting (outline, crown, dashed jaw, tongue, eyes): "Painting is not observable
  on the test platform" ([design decisions](design/decisions.md), the stash rows row).
- The divider line (hover and held) of the shared divider and the side panels' strips: not seen by
  eye (package 4 note; its look is tested headless only).
- The graph's column edges' line (package 6 note: "Not observable on the test platform (the
  standing exception): how the line looks on a screen").
- The side-bar glyph and the strips' stacked letters (package 4 note: not seen by eye).
- The pinned blame entry's look, its 1 px line under it (package 8b note: "not seen on a screen").
- The "Uncommitted changes" row's WIP marker (package 8b note; its look was not seen).
- `paint_path` of the cached path in `shell/left_panel/icons.rs` (allocation trim note, which names
  it as painted under the standing exception).

#### Visual checklist for the maintainer

Nothing in this round was seen on a screen. To look at:

- The stash head at the Mac's 2x and on Windows at 100 % (and 125 %): the outline is crisp, three
  separate dashes show in the jaw, the tongue is not cut by the row above, the lane line leaves the
  chin without a gap.
- The divider line on every edge: the left panel, the right panel, the history list, the blame
  gutter, and the graph's columns in the wide and in the compact layout. It is centred on the edge,
  follows it while dragging and is visible against the rows.
- A double-click on each edge puts it back to its default.
- The side-bar glyph (left panel: bar near the left; right panel: bar near the right) and the two
  strips with their stacked letters ("Branches", "Details").
- The left control in the filter row, and how much of the filter box is left at the minimum width.
- The pinned blame entry over a long block, and how it slides out at the next block.
- The WIP marker of the "Uncommitted changes" row in the history list.
- "Show blame" from the Diff side of a file history.
- The shortcuts on both systems, including Ctrl+Alt+B with an AltGr keyboard on Windows.
- Sizes and the collapsed left panel kept across a restart.
- The icons look as before (they are now cached).

**Not verified.** Anything on Windows beyond CI; everything above by eye; "File blame" on an
uncommitted file and the search box closing the history were tested headless only.

### After iteration 5: code review and documentation

Decided 2026-12-06 by the maintainer: at the end of milestone 1 there will be one or more
iterations of code review and documentation, and milestone 1 cannot be called complete before
them. Their number and content are decided when iteration 5 is done, in an interview. Only after
them is milestone 1 complete. The maintainer then tries it on the Mac and in the Windows virtual
machine before milestone 2 is planned.

Decided 2026-12-08: one task of this iteration is a security pass. It decides the threat model
for reading a repository, which stays a proposal until then.

Decided 2026-12-08: this documentation work includes a list of known issues and limitations, from
the decisions of 2026-12-08 in the [architecture decisions](decisions/adr/source-map.md#decisions-of-2026-12-08-iteration-3):

- A branch or tag pointing at a stash's own commit draws that stash as an ordinary commit with its
  helper commits visible (item 12).
- An unusual stash record (a link, a FIFO, oversize, malformed) shows no stash rows, until fixed
  (item 13).
- A hand-edited or crafted stash record line can show a commit no branch reaches; it shows more,
  never hides (item 14, a threat model residual).
- Windows 8.3 short names of `.git` are misclassified as working files (item 19).
- Network volumes are refused by the watcher (item 21).
- A needless rescan when the repository was written about 100 ms before opening (item 23).
- On Windows a repository folder cannot be deleted while gitMedussa has it open (item 24).
- A Git process that cannot be killed is given up after 30 s and stays a zombie until exit on macOS
  (item 27).

### Documentation push (version 0.5.1, no new version)

Decided 2026-12-13 by the maintainer, in the nine decisions recorded in the
[architecture decisions](decisions/adr/source-map.md#decisions-of-2026-12-13-the-documentation-push) under "Decisions of 2026-12-13: the
documentation push". It is documentation only: a new README, a documentation site built with
MkDocs and published on GitHub Pages, and numbered decision records. It changes no behaviour of
the application and no version: the product stays at 0.5.1. It changes documents only; the application
and its version stay as they are. It reaches main through one pull request from the branch `docs/documentation-push`.
How the site is built and published: [documentation-site.md](development/documentation-site.md).

## Milestones 2 to 4

These are in outline only and are detailed after milestone 1, when its lessons are known.

Optimisation round, to be considered for milestone 2 or 3 (decided 2026-12-08): the faster path
for a labels-only change (labels at once, verify afterwards; about 0.6 s on 100,000 commits today)
and the signal-to-view times (edit about 350 ms, new branch about 960 ms, commit about 935 ms,
manual refresh about 605 ms), which are left as they are for now.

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
| Adopt the component library or build our own parts | Built by us on Zed's GPUI; `gpui-component` is not adopted | [architecture decisions](decisions/adr/0039-build-the-ui-parts-ourselves-on-gpui.md) |
| The GPUI pin | Stays on Zed commit `7ac54b354902618be46dccf90c06edffdf0b87dd`; moved on 2026-12-10 to `0b8d056a5f11bb26f25ab3370523102612b20d84` (fix round after iteration 3) | [architecture decisions](decisions/adr/0040-pin-gpui-to-one-zed-commit.md) |
| Writing to a repository in milestone 1 | Never. A missing commit-graph file means a slower load and, for a history of 10,000 commits or more (the maintainer's decision of 2026-12-05), a hint with the Git command | [architecture decisions](decisions/adr/0041-never-write-into-a-repository-in-milestone-1.md) |
| When the long-lived `git` process is built | Iteration 2, with its first user | [architecture decisions](decisions/adr/0042-build-the-long-lived-git-process-in-iteration-2.md) |
| Exceptions to test-first | Code that GPUI's test platform cannot observe, listed in each end-of-iteration report | [CLAUDE.md](https://github.com/davidbejar/gitmedussa/blob/main/CLAUDE.md) |
| Commit order, avatars, how a repository is opened, what the iteration 1 window draws | See the design decisions | [design decisions](design/decisions.md) |

Settled in the interview of 2026-12-08:

| Point | Settled as | Where |
|---|---|---|
| Minimum Git version | Stays 2.31.0, confirmed (the engine's use of `GIT_CONFIG_COUNT` means it cannot go lower) | [architecture decisions](decisions/adr/0089-require-git-2-31-0.md) |
| Git engine environment rule | Git inherits the environment except every `GIT_*` variable and the pager and editor variables, which are removed; gitMedussa then sets its own fixed ones | [architecture decisions](decisions/adr/0088-strip-git-variables-from-gits-environment.md) |
| Git time-out for the user's command | Loading a large history is not cut off while rows keep arriving; only 30 seconds without any output asks the question | [architecture decisions](decisions/adr/0068-ask-the-user-after-30-seconds-of-git-silence.md) |
| Git time-out for an automatic refresh | Stopped after 45 seconds without output; retried once after a pause of 3 minutes; then nothing until the next change on disk or a manual Refresh | [architecture decisions](decisions/adr/0069-stop-a-silent-refresh-after-45-seconds.md) |

Still open, for the maintainer:

| Point | Where it gets settled |
|---|---|
| Syntax colouring in diffs: which later milestone, and whether it fits the memory budget | After milestone 1 |
| PROPOSAL, in use: crate layout (`gitmedussa-core`, `gitmedussa`) | The maintainer confirms |
| PROPOSAL, in use: macOS bundle identifier `io.github.davidbejar.gitmedussa` (minimum macOS is decided: 27.0, 2026-12-05) | The maintainer confirms |
| PROPOSAL, in use: Windows installer technology, Inno Setup 6, chosen by package d | The maintainer confirms |
| PROPOSAL, in use: graph layout switch and benchmark window rules (see the [architecture decisions](decisions/adr/source-map.md#proposal-in-use-graph-layout-and-benchmark-window-rules)) | The maintainer confirms |
| The app icon's tile | The maintainer |
| PROPOSAL: the model, effort and reviewer for each package | Each iteration's explanation |
| Command palette in iteration 4: commands the app can do, plus the mockup's write commands greyed out | DECIDED 2026-12-10 ("Same, plus writes greyed out"); see Iteration 4 |

Raised by the maintainer after trying iteration 1 (2026-12-04):

| Point | State | Where |
|---|---|---|
| Copy button on the commit-graph hint | In iteration 2 (decided 2026-12-04) | Iteration 2 above |
| Letting gitMedussa run `git commit-graph write --reachable` itself, from a button on the hint | DECIDED 2026-12-04: no. Copy button only; milestone 1 stays read-only. | [architecture decisions](decisions/adr/0041-never-write-into-a-repository-in-milestone-1.md) |
| The Windows program has no embedded icon: the Start menu, the taskbar and the title bar show a generic icon. The installer file has the icon, the executable does not (there is no Windows resource build step), and the CI smoke test only checks that the shortcut exists. Wrong since iteration 0. | DECIDED 2026-12-04: fix in iteration 2 (embed `packaging/icons/gitmedussa.ico` in the executable; add a check to the Windows smoke test). | Iteration 2 above |
| A repository that is open cannot be swapped for another: the folder picker is reachable only from the welcome screen and from the error messages, so the maintainer had to quit and start again. | DECIDED 2026-12-04: iteration 2, with File > Open Repository, Cmd+O / Ctrl+O, the "+" beside the tab and Close repository. Tabs come in iteration 4. | Iterations 2 and 4 above |
| The WIP row is always drawn, on a clean repository too, because iteration 1 runs no Git command for it. It is not joined to the `HEAD` commit by a line, and its dashed node can pass for a loading spinner. | DECIDED 2026-12-06: iteration 3. The row is drawn only when the repository has uncommitted changes, is joined to `HEAD` by a dashed line, and its node is a hollow ring (a solid outlined circle with an empty centre in the lane colour). BUILT in iteration 3 (packages 7 and 7b). | Iteration 3 outcome |
| The left panel counts (local, remote, stashes, tags) show 0. | BUILT in iteration 3 (packages 4, 5 and 5b), with real counts | Iteration 3 outcome |
| Commit messages are cut short beside empty space, in the compact and in the six-column layout: the graph column is sized for the widest point of the whole history, and the branch and tag column keeps its width when mostly empty. | DECIDED 2026-12-04: after milestone 1, not iteration 2. | After milestone 1 |
| Lanes are wider than needed: a side branch takes a new lane when another lane ends on that same row (no lane compaction). | DECIDED 2026-12-04: after milestone 1, not iteration 2 (reuse a lane that ends on the same row). | After milestone 1 |

Raised by the maintainer after trying the iteration 2 fix round (2026-12-06):

| Point | State | Where |
|---|---|---|
| In the hash column, at the default width the seventh character wraps onto a second line | In iteration 3 (decided 2026-12-06): the cell never wraps and the default width fits seven characters. BUILT (package 6) | Iteration 3 outcome |
| The work-in-progress row always shows | Settled and BUILT in iteration 3: it shows only when there are uncommitted changes | Iteration 3 outcome |
| TO VERIFY: whether `git status` itself runs a repository's filters for some files | SETTLED by package 2: yes, for some files; the safe runs prevent it | Iteration 3 outcome; [architecture decisions](decisions/adr/0076-switch-off-every-filter-driver-for-working-file-reads.md) |
| TO VERIFY: how older stashes are listed safely, since the safe command builder refuses `stash` and `reflog` today | SETTLED by package 2 (a safe `log -g`); reftable repositories and the record rule by package F | Iteration 3 outcome; [architecture decisions](decisions/adr/0077-read-stashes-with-a-typed-log-run.md) |

Raised during iteration 2 (2026-12-05), carried forward. None needs a decision before iteration 3,
except the proposals, which the maintainer confirms or changes.

| Point | State | Where |
|---|---|---|
| PROPOSAL, in use: the diff library, limits, Myers switch and forced-load refusal, two `diff-tree` runs, the 100 ms stall rule, and the other assumptions listed in the iteration 2 outcome | The maintainer confirms | Iteration 2 outcome; [architecture decisions](decisions/adr/source-map.md#proposal-in-use-iteration-2-diff-and-details-choices) |
| PROPOSAL, in use: horizontal scrolling in the diff view, where the mockup wraps lines; fonts Menlo and Consolas | The maintainer decides. The scrolling came from a brief error | Iteration 2 outcome; [design decisions](design/decisions.md) |
| The one-column graph beside the diff is not built | BUILT in iteration 3 (package 9); the diff follows the selection (accepted 2026-12-08) | Iteration 3 outcome |
| The whole-file toggle converts in the background for large files; the reviewer recommends a synchronous conversion (about 1 ms at 1,000,000 lines) | Open | Iteration 2 outcome |
| After a large diff closes, the process footprint on macOS stays above its starting level: 27.1 MB before any diff and about 15, 22, then 26.5 MB above that after cycles, then flat (a review, 200,000-line file); 95.4 MB before and 97.5 to 122.8 MB closed (official benchmark, a different run) | DECIDED 2026-12-09: a known issue, nothing built; about 48 MB kept on macOS after a 200,000-line diff; Windows not measured, assumed smaller | [architecture decisions](decisions/adr/0093-leave-memory-kept-after-a-large-diff-as-a-known-issue.md) |
| A hung `git --version` or `git rev-parse` in the open step cannot be cancelled, and there is no timeout for a silent long-lived `git` | BUILT in iteration 3 (package 12) | Iteration 3 outcome; [architecture decisions](decisions/adr/0068-ask-the-user-after-30-seconds-of-git-silence.md) |
| `DRAIN_LIMIT` (1 MiB) is an estimate | Open | `git/object_reader.rs` |
| The tests that check an old `git` process is gone run on Unix only | Open | Tests of the core |
| Working-tree diffs need protection against clean filters; showing signatures would start `gpg.program`; `stash` and `reflog` have no safe builder; the work-tree check and replacing `GIT_IMPLICIT_WORK_TREE` | BUILT in iteration 3 (packages 2 and 2b) | Iteration 3 outcome |
| The parent lookup scans the store (about 1.1 to 1.5 ms at 100,000 commits when the parent is not loaded) | Open | Iteration 2 outcome |
| Three small test gaps in the core worker: the tests cannot tell "cancel at once" from "cancel when stalled" for large reads and MD5 streams, and `release_file` cancelling a small read at once is untested | Open | `crates/gitmedussa-core/src/details/` |
| One test counts frees of a 1,009-byte block process-wide; timing tests in `diff_words.rs` now run in parallel | Iteration 4 (package 3): the count is per thread now (hardening; no failure was ever seen); the `diff_words.rs` bounds are 100 times or more above the measured times and stay | Tests |
| Many doc-comment lines are over 100 columns (about 50 in `crates`, among them `git/mod.rs:23` and `git/repo.rs:120`) | Comment lines in `.rs` files rewrapped in the iteration 3 close-out; some prose lines in `crates/README.md` and in other documents are still longer | `crates/` |
| The local toolchain lacks `libLLVM.dylib` (`rust-objcopy` warns on release builds) | Open; listed as a known issue in iteration 3, not fixed | Local setup |
| The orphan-check script (`tools/check-test-orphans.sh`) fails falsely when another test run is going on the same machine | Fixed in iteration 4 (package 3): it counts only fixtures whose test binary is gone | `tools/` |
| After reopening a repository, focus was seen not on the graph in a test rig. Not caused by this iteration; unresolved | Open | Iteration 2 outcome |
| Start-up and first rows were 4.9 to 12.8 % slower than in iteration 1 in the official run, inside the gates. The run started under a load average of 24.38. The cause is not investigated. The official attempt is not re-run | The maintainer chooses: accept, an unofficial re-check on a quiet machine, or investigate in iteration 3 | Iteration 2 outcome |
| Test-first slips of iteration 2 (packages 2, 4, 7, 8, 9, 10 and 12) | The maintainer decides whether they stand | Iteration 2 outcome |

Raised during iteration 3 (2026-12-09). The full wording, with the working choice of each, is in
the open questions of the iteration 3 outcome. None is a decision.

| Point | State | Where |
|---|---|---|
| The official benchmark | Done: attempt 1 passed all three gates; the refs data set run is recorded, not gated. The idle memory risk (98.3 to 102.9 MB after refreshes) did not show; the maintainer on 2026-12-09: "I am currently ok with this, let's see if this becomes a problem later." | Iteration 3 outcome |
| The recorded measurements of package 14b | Done: two recorded-only runs, recorded and not gated | Iteration 3 outcome |
| Package I: the third window drawing buffer (about 16 MB) | DECIDED 2026-12-10: moved to iteration 5. "Postpone it to iteration 5, hopefully by then there's something in the discussion, otherwise we reconsider between options 1, 2 and 3, or others" (1: measure only; 2: measure, then patch our GPUI pin if clean; 3: drop it). Before this it was owed to iteration 4 (decided 2026-12-09: "Iteration 4."). The idle memory gate no longer waits for it: lifted to 120 MB ("Lift to 120 MB now") | [GPUI third drawable](research/gpui-third-drawable.md); iteration 5 |
| The open questions of iteration 3 | Answered 2026-12-09, all but the items listed as not asked and as still open. The fix round after iteration 3 was explained and run on 2026-12-10 | Iteration 3 outcome; Iteration 3 fix round outcome |
| The snake-head idea for the work-in-progress marker | BUILT in the fix round after iteration 3 (the maintainer moved it forward on 2026-12-10); placement, size and look are in the design decisions. Open: how it looks by eye on both platforms | Iteration 3 fix round outcome |
| The watcher pick rule ("lower idle memory wins; within 1 MB, fewer dependencies"), native calls picked; Windows not measured | Confirmed 2026-12-09: "Rule and pick stand" | Iteration 3 outcome; [watcher comparison](architecture/watcher-comparison.md) |
| The pinned GPUI sits before an upstream fix for a window that can stop drawing after an external display sleeps and wakes | Decided 2026-12-09: move the pin in the fix round, with the full tests, without an extra benchmark run. (Note: superseded on 2026-12-10: the pin move is now a larger package with a benchmark before and after.) | Iteration 3 outcome |
| Watcher and refresh working choices of packages B, C, D, 11, E and H, and the stash choices of package F | Answered 2026-12-09, item by item (see the answers table); some changes are candidates for the fix round | Iteration 3 outcome |
| Four commits of package C's branch hold a stray file that Windows cannot check out | Answered 2026-12-09: "Merge as usual". A known oddity of the history, nothing rewritten | Iteration 3 outcome |
| `MainView::set_scope` does not notify | Open, not fixed | Iteration 3 outcome |
| Windows: nothing in iteration 3 was measured or tried by hand on a real Windows machine | The maintainer tried it on 2026-12-10 (see Iteration 4); the rest stays open: "will try after we merge iteration 3, we may add a bug fixing round before iteration 4." | Iteration 3 outcome |
| Three flaky test candidates with no owner | Investigated in iteration 4 (package 3): two fixed with a confirmed cause, one changed on a probable cause, the Windows ARM64 fault unexplained; see the flaky test list above | Iteration 3 outcome |
| The fix round after iteration 3: points for the maintainer (snake lanes, panel layout and edge cases, working choices) | Open; listed once in the fix round outcome, as is the list of leftovers carried forward | Iteration 3 fix round outcome |
| Recents counting the open tabs | Open; not in iteration 5 (decided 2026-12-11) | Iteration 5 interview |
| The third window buffer (package I) | Postponed again on 2026-12-11; the upstream discussion (zed-industries/zed, discussion 68093) had no reply that day. To be looked at again when the review iterations are planned (from the text of the chosen option, "Postpone again, not in iteration 5"). The benchmark reports the window-buffer memory in iteration 5 | [GPUI third drawable](research/gpui-third-drawable.md); iteration 5 |
| Windows hand tests of the fix round (close and quit, glyph edges, right-to-left text, emoji, layout, tooltips on scroll, menu items, display sleep and wake, the strip, the snake) | Partly tried on 2026-12-11 (with 0.4.1): search, the tab name, and a look at two display scales from two screenshots. Still open: close and quit leaving no process, right-to-left and emoji text, display sleep and wake, and Stop killing `git.exe`; the rest of the list was not reported | Iteration 3 fix round outcome; Iteration 4 fix round outcome |
