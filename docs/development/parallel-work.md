# Parallel work in git worktrees

How several coding agents work on this repository at the same time without getting in each other's way. It is for anyone who runs or reads that kind of work; [how the project is built](../method/overview.md) says why it works this way. A **git worktree** is an extra folder with its own checkout of the same repository, on its own branch. A **subagent** is an AI agent that the main agent starts to do one job, in its own worktree.

Several coding subagents can work at the same time on this one machine, each in its own git
worktree. This page is the convention. A subagent brief points here.

## Why

On 2026-12-01 two actors shared the one checkout and a commit landed on the wrong branch. A branch
is a property of a checkout, so two actors in one checkout cannot both be on the branch they think
they are on. One worktree per actor removes the problem.

## Where worktrees live and how they are named

- Worktrees live inside the repository folder, under `.worktrees/<short-name>/`, so tools that are
  limited to the project folder can still write there. The folder is ignored through `.gitignore`.
- `<short-name>` is the work branch name without its `it<n>/` prefix, for example
  `.worktrees/b-parallel-work` for the branch `it0/b-parallel-work`.
- Work branches are named `it<n>/<short-name>` and are cut from the iteration branch, for example
  `iteration/0-foundations`.

## Create and remove a worktree

Run these from the main checkout, which stays on the iteration branch:

```sh
git worktree add .worktrees/<short-name> -b it<n>/<short-name> iteration/<n>-<name>
```

Example: `git worktree add .worktrees/b-parallel-work -b it0/b-parallel-work iteration/0-foundations`.

When the work is merged and no one needs the worktree any more:

```sh
git worktree remove .worktrees/<short-name>
git branch -d it<n>/<short-name>
```

Use `git worktree remove`, never `rm -rf` on a worktree. A worktree with uncommitted changes is
refused; commit or discard deliberately. `git worktree list` shows what exists.

## Rules for a subagent

- Work only inside your own worktree. Never edit, build or run git commands that change state in
  the main checkout or in another worktree.
- Before every commit and every push, run `git branch --show-current` and check that it prints your
  work branch. If it does not, stop and report.
- Push your work branch with `git push -u origin it<n>/<short-name>`. Do not push to the iteration
  branch or to main.
- The main checkout stays on the iteration branch and stays clean. Nobody edits there. Its only
  uses are creating and removing worktrees and merging into the iteration branch.

## Build cache

Each worktree keeps its own cargo `target/` folder, which is cargo's default. No environment
variable and no `.cargo/config.toml` entry is needed, and none should be set. In particular, do
not set `CARGO_TARGET_DIR` to a folder shared between worktrees (see the measurements).

Dependencies downloaded by cargo (`~/.cargo/registry`, `~/.cargo/git`) are already shared between
all worktrees, and cargo serialises access to them with a lock. Only the compiled output is per
worktree.

`sccache` is not installed here. It would share compiled dependencies across separate target
folders and is an untested option; do not install it as part of ordinary work.

## Merging into the iteration branch

A subagent merges reviewed work, from the main checkout, with a merge commit:

```sh
git branch --show-current          # must print iteration/<n>-<name>
git merge --no-ff it<n>/<short-name>
```

Only after an independent review has passed, and never into main. After the merge the main
checkout must be on the iteration branch and clean again.

## Benchmarks

A benchmark needs the machine to itself. Before measuring, stop every other build and test run on
the machine, and do not start one until the measurement is done. Two builds at once also change
the timings of anything else running. The agent that benchmarks says so in its brief and checks
`ps` for running `cargo` and `rustc` processes first.

## Cleanup

- Remove a worktree with `git worktree remove` once its branch is merged, then delete the branch.
- The `target/` folder goes with the worktree. For a worktree you keep but do not need to build,
  `cargo clean` in its crate folder frees the space.
- `git worktree prune` removes records of worktrees whose folders are gone.

## Measurements

Test load: `spikes/smoke-gpui`, a small crate with the heavy GPUI dependency, 296 compile units in
a release build. Machine: Apple M1 Pro, 10 cores, 16 GB, 2026-12-03. Peak memory is the largest
resident size of one process, as reported by `/usr/bin/time -l`.

| Set-up | Wall time | Peak memory per build | Disk |
| --- | --- | --- | --- |
| One clean release build alone | 52 s | 1.3 GB | 881 MB |
| Two clean builds at once, separate `target/` | 99 s each | 1.3 GB each (2.6 GB total) | 889 MB each |
| Two clean builds at once, one shared target | 54 s and 53 s | 1.3 GB, and 0.14 GB for the waiting one | 881 MB in total |
| Rebuild after touching one file, separate | 2 s each | 0.26 GB | no change |
| Rebuild after touching one file, shared | 1 s | 0.26 GB | no change |

What happened in the shared run: the second cargo printed "Blocking waiting for file lock on build
directory", waited for the first, then finished in about a second with nothing to compile. That is
the same total time as one build alone, so a shared target saves about 45 s and 880 MB per extra
worktree on a clean start.

The shared target has a correctness problem. Cargo treats the crate of the same package in two
worktrees as one unit, because the unit identity does not include the worktree path. Its freshness
check compares file times, not contents. In the test, the two worktrees were given different
source and built in turn: the second and later builds compiled nothing and reported a finished build, so a
worktree can be handed a binary built from another worktree's source. A build that looks fine but
runs the wrong code is the worst outcome for parallel work, so a shared target is not used.

Not measured: `sccache`, and a build with `cargo test` or debug profiles. A debug build of the
product will differ in size from the figures above.

## Capacity on this machine

Each clean GPUI release build uses about 1.3 GB at its peak and keeps all 10 cores busy. Two at
once took 99 s instead of 52 s, so running two clean builds at once gains nothing over running
them one after the other (104 s) and uses 2.6 GB. The first build in a new worktree is the costly
one; later incremental builds take a few seconds and 0.3 GB.

- Two builds or test runs at once is the rule, and a third waits. Three are allowed only when the
  main agent is certain that the packages share no code, by the maintainer's decision of 2027-01-01
  ([ADR-0034](../decisions/adr/0034-work-in-parallel-in-separate-worktrees.md#later-decision-2027-01-01)).
- Any number of subagents can edit, read and run git at once; only builds and test runs count.
- Each worktree costs about 0.9 GB of disk once built (for this load), plus the source, which is
  small. Remove worktrees when their work is merged.

## Checking a change before a merge

`tools/ci-local.sh` runs the macOS steps of CI on this Mac, so a branch can be checked without
waiting for a hosted runner. Pass the build-slot wrapper with `GITMEDUSSA_BUILD_SLOT`. See
[local CI](local-ci.md).
