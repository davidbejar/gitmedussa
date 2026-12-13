# Iteration 0: foundations

Iteration 0 (foundations, 2026-12-03, before the product carried a version) built a project that builds, tests and packages itself on both systems. This page holds its plan and its outcome report, whole, for anyone who wants the detail behind the summary in the [roadmap](../roadmap.md).

*Section names in this text, such as "Iteration 4" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*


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

## Iteration 0 outcome

Dated 2026-12-03. All six packages are reviewed and merged into `iteration/0-foundations`.

- **a. Component trial.** The trial is in `spikes/trial-gpui-component/`. Against an empty GPUI
  window, `gpui-component` is outside all three proposed limits: about +177 ms start-up, +11 to
  17 MB idle memory and +12.7 MB stripped binary. The skeleton was built without the library, on
  Zed's GPUI. Whether to adopt the library is still open for the maintainer. (Settled on 2026-12-04:
  not adopted, see the [architecture decisions](../../decisions/adr/0039-build-the-ui-parts-ourselves-on-gpui.md).)
- **b. Parallel work.** [parallel-work.md](../../development/parallel-work.md): one git worktree per
  actor, separate build folders, at most two builds at once.
- **c. Skeleton.** The Cargo workspace and its crates (see [crates/README.md](https://github.com/davidbejar/gitmedussa/blob/main/crates/README.md)),
  an empty window with the product name, and CI on macOS arm64, Windows x64 and Windows ARM64.
- **d. Installers.** A `.dmg` and Inno Setup installers for Windows x64 and ARM64, built by CI;
  see [packaging.md](../../development/packaging.md).
- **e. Agent tooling.** The two skills under `.claude/skills/` (`gpui-rules`, `gpui-test`);
  see [agent-tooling.md](../../development/agent-tooling.md).
- **f. Product benchmark.** Bench flags in the product, the script and analyser in `tools/bench/`,
  results and rules in [docs/benchmarks/](../../benchmarks/README.md).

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

