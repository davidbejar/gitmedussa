# Architecture and technology decisions

Decisions agreed with the maintainer after the stack research
([docs/research/desktop-git-client-stack-options.md](../research/desktop-git-client-stack-options.md)).
Design decisions are in [docs/design/decisions.md](../design/decisions.md).

## Decided

| Topic | Decision | Date |
|---|---|---|
| Core language | Rust, for the core (Git access, commit graph, data). No garbage collector, the lowest memory floor of the options researched. | 2026-11-30 |
| Git engine | The `git` program does the Git work, as in GitHub Desktop, VS Code, Zed and GitKraken. Reads go through a long-lived `git` process (see "Git read path" below). | 2026-11-30 |
| Which Git | The Git already installed on the machine. gitMedussa bundles none; it checks the version at start-up and says clearly when Git is missing or too old. | 2026-11-30 |
| Platforms | macOS on Apple Silicon; Windows on x64 and ARM64. Intel Macs are not supported; a fork can add them. Linux is out of scope. | 2026-11-30 |
| Releases | Unsigned builds published on GitHub. Code signing and notarisation can be added later without changing the application. | 2026-11-30 |
| Accessibility | Screen-reader support is not a goal of the application. | 2026-11-30 |
| How the UI toolkit is chosen | By measurement: the same small throwaway probe is built in GPUI and in Slint and measured on a Mac and in a Windows 11 ARM virtual machine. Numbers from the virtual machine are indicative only. | 2026-11-30 |
| Probe pass marks (on the Mac, 100,000-commit data) | First drawn rows in under 300 ms warm and under 1 s cold. Under 100 MB of memory idle, and under 10% growth after five minutes of scrolling. 95% of scroll frames within one screen refresh and none over 33 ms. Drag onto a row and the right-click menu work on both systems. | 2026-11-30 |
| Probe decision rule | A candidate that misses a pass mark on the Mac drops out. If both pass, the maintainer chooses on look and feel, how the test-first behaviour went, and how well Claude worked with each toolkit. If both fail, work stops and Tauri or two native front ends are reconsidered. | 2026-11-30 |
| Probe code | Lives under `spikes/` in this repository. Kept as frozen reference only: it may be read, not copied into the product, and is not maintained. The product starts clean and test-first. | 2026-11-30, kept as reference 2026-12-03 |
| Testing in probes | Shared core code is test-driven as usual. Each probe has one interface behaviour written test-first (drag a row onto a row); the rest of the probe UI is untested throwaway code. This exception covers probes and spikes only. | 2026-11-30 |
| UI toolkit | GPUI. The maintainer is happy with how it runs, judged further measuring to be effort spent on edge cases of very large repositories that most people will not notice, and prefers how GPUI draws the commit graph: in the Slint probe the branch lines look stepped, on Windows and on the Mac. Read strictly, the probe decision rule said "both fail: stop and reconsider" (GPUI missed the two frame-timing marks, Slint missed start-up and idle memory). The maintainer set the frame-timing marks aside for GPUI after watching it scroll, judging them stricter than the goal needs. This is a maintainer decision that overrides the rule, not a clean pass. Numbers and caveats: [UI toolkit probe results](../research/ui-toolkit-probe-results.md). | 2026-12-02 |
| Git read path | One or a few long-lived `git` processes are kept open for reads (objects, diffs, blame input). Writes such as commit or push start `git` each time. No in-process Git library. Starting `git` costs about 9 ms on macOS, 34 ms on Windows x64 and 46 ms on Windows ARM64 (GitHub-hosted machines); an open process answers in about 0.05 ms. | 2026-12-03 |
| Milestones and milestone 1 scope | Four milestones. 1: a read-only viewer (graph, commit details, diff views, left panel, uncommitted changes read-only, automatic refresh, search, fuzzy finder, repository tabs, file history and blame). 2: stage, commit, branches, fetch, pull, push. 3: right-click and drag-and-drop actions. 4: merge conflict tool and interactive rebase. File history and blame moved from 4 into 1. Milestone 1 is built in iterations 0 to 5. See the [roadmap](../roadmap.md). | 2026-12-03 |
| Iteration branch flow | One go covers one whole iteration. Subagents work in parallel on small branches, each in its own worktree; reviewed work is merged into `iteration/<n>-<name>`, never into main. The maintainer gets one pull request into main, with a summary and builds to try. | 2026-12-03 |
| Independent review | Every piece of work is reviewed by a second subagent that did not write it before it is merged into the iteration branch. Sensitive code keeps the stricter rule: Opus writes it, a separate reviewer checks it. | 2026-12-03 |
| Park and continue | The main agent does not block on a question while other work can go on. It takes the conservative choice or leaves that piece, lists every open question and assumption in the end-of-iteration report, and stops only for something risky or irreversible, or when nothing else can move. | 2026-12-03 |
| Installers from the start | Every iteration ends with a runnable application on both systems, built by CI: a `.dmg` for macOS and a Windows installer for x64 and for ARM64, unsigned. | 2026-12-03 |
| Speed gates and who benchmarks | Gates per iteration: first rows under 300 ms warm, idle memory under 100 MB, memory growth under 10% after five minutes of scrolling. Frame timing is recorded and a clear drop is flagged, but it does not fail an iteration. No timing checks in CI. At the end of each iteration the main agent runs one benchmark script on the maintainer's Mac (100,000-commit data) and records the figures in the repository. A missed gate means a retry; after three failed attempts the figures become recorded, not gated, and the maintainer decides. Conditions are in the [roadmap](../roadmap.md). | 2026-12-03 |
| Component library trial before adoption | `gpui-component` (Longbridge) gets a time-boxed trial first, at the start of iteration 0, in `spikes/trial-gpui-component/` as one last probe. It is adopted only if the cost is small. | 2026-12-03 |
| Syntax colouring in diffs | Not in milestone 1. A later milestone, measured against the memory budget before adoption. | 2026-12-03 |
| Agent tooling | Anthropic's rust-analyzer plugin; a copy of the Zed team's GPUI test skill in this repository's skills folder, if its licence allows; a project GPUI rules skill of our own, each rule checked against GPUI's source. Rust workflow commands are not added to CLAUDE.md: they belong in subagent briefs and CI. | 2026-12-03 |
| Benchmark results | Results are recorded in the repository under `docs/benchmarks/`, one folder per iteration attempt, with an index in its README. See [docs/benchmarks/README.md](../benchmarks/README.md). | 2026-12-03 |
| Parallel work | Parallel subagents work in separate git worktrees under `.worktrees/`, each with its own build folder, at most two builds at once. See [parallel-work.md](../development/parallel-work.md). | 2026-12-03 |
| UI parts | UI parts are built by us on Zed's GPUI. `gpui-component` is not adopted: the trial put it outside all three limits (start-up, idle memory, binary size), see `spikes/trial-gpui-component/NOTES.md`. | 2026-12-04 |
| GPUI pin | The GPUI pin stays on the Zed commit in use, `7ac54b354902618be46dccf90c06edffdf0b87dd`, the same as the probe. | 2026-12-04 |
| Milestone 1 never writes into a repository | When the commit-graph file is missing, the history loads slower and the application shows a hint with the Git command that creates it. It does not create the file itself. Measured on the Mac, first commit after about 65 to 95 ms with the file and 520 to 630 ms without it (`spikes/git-cost/README.md`). | 2026-12-04 |
| When the long-lived `git` process is built | The long-lived `git` process for single-object reads is built in iteration 2, together with its first user (commit details and diffs). Iteration 1 reads the history with one streaming `git` run per load. This refines the "Git read path" row above, which stays as decided. | 2026-12-04 |
| Test-first exception | Code that GPUI's test platform cannot observe (pixel painting, window size and placement, the program entry point, quit behaviour) may be written without a test. Everything else stays test-first, and each end-of-iteration report lists exactly which code used this exception. This is a standing exception to test-driven development, approved by the maintainer; it is also in `CLAUDE.md`. | 2026-12-04 |

## Open

Waiting for the maintainer's confirmation:

- The crate layout (`gitmedussa-core`, `gitmedussa`): proposed and in use.
- The macOS bundle identifier `io.github.davidbejar.gitmedussa` and the minimum macOS 12.0:
  proposed and in use.
- Windows installer technology: Inno Setup 6, chosen by package d and in use, awaiting the
  maintainer's confirmation.
- `panic = "abort"` in the release profile: in use, and a panic in our own background code ends
  the app.
- The minimum Git version, to be proposed in iteration 1.
