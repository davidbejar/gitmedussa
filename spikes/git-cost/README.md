# git-cost

Throwaway spike. It answers one architecture question for gitMedussa: can READ operations (history,
commit details, status) go through `git` child processes, or do they need an in-process library?
That depends on what starting a `git` process costs, above all on Windows with Microsoft Defender
active. `git-cost` measures it with the `git` found on `PATH`. Standard library only.

## What it measures

Each measurement reports count, min, p50, p95, p99 and max in milliseconds (percentile index =
`ceil(p*n)-1` on the sorted values). The JSON also records the git version, OS, architecture, CPU
count, the environment variables set and whether `CREATE_NO_WINDOW` was used (Windows only; on
macOS it is `false`).

| JSON key | What it is | What it tells you |
|---|---|---|
| `spawn_git_version` | `git --version`, 1,000 times, start to exit, output read | The floor: what starting any `git` costs. |
| `rev_parse_head` | `git rev-parse HEAD` in the repository, 1,000 times | Floor plus opening a repository. |
| `show_per_commit_spawn` | `git show -s --format=<fields>` for 200 commits spread across history, one process each | Cost of "details of one commit" when each is a spawn. |
| `cat_file_batch_per_request` | The same 200 commits through ONE `git cat-file --batch`; request written to reply fully read | Cost of the same details when the process is kept alive. |
| `cat_file_batch_startup` | Spawn until the reply to the first request is read, 20 samples | The one-off price of the persistent process. |
| `log_no_walk_stdin_60` | `git log --no-walk=unsorted --stdin --format=<fields>` fed 60 ids, 50 times | A screenful of rows in one call. |
| `status_porcelain_v2` | `git status --porcelain=v2 --branch`, 50 times | Status. The synthetic repository has a tiny working tree, so this is close to the floor; a real working tree costs more. |
| `walk_with_commit_graph_first_line` / `_total` | `git rev-list --topo-order --parents --branches --remotes --tags HEAD` streamed through a 64 KiB buffered pipe, 5 runs | Time until the first row can be drawn, and until the whole history is in. |
| `walk_without_commit_graph_*` | The same with `-c core.commitGraph=false` | What the commit-graph file is worth. |

Environment set: `GIT_OPTIONAL_LOCKS=0` and `GIT_TERMINAL_PROMPT=0` on every repository command,
`GIT_FLUSH=0` on the streamed walks. Note that `cat_file_batch_per_request` returns the raw commit
object; parsing it is not timed. `--iterations N` scales the 1,000-run measurements (the 200- and
50-run ones scale in proportion, minimum 1); the default is 1,000. A full run takes about a minute.

## Run it

Build it (and `probe-core`, which generates the test repository):

```sh
# macOS (Rust on PATH)
cargo build --release --manifest-path spikes/probe-core/Cargo.toml
cargo build --release --manifest-path spikes/git-cost/Cargo.toml
spikes/probe-core/target/release/probe-fixture gen-repo /tmp/probe-repo-100k
spikes/git-cost/target/release/git-cost /tmp/probe-repo-100k --out git-cost.json
```

```powershell
# Windows (PowerShell); the .exe files are also attached to the CI run as artifacts
spikes\probe-core\target\release\probe-fixture.exe gen-repo $env:TEMP\probe-repo-100k
spikes\git-cost\target\release\git-cost.exe $env:TEMP\probe-repo-100k --out git-cost.json
```

Windows builds link the C runtime statically (`.cargo/config.toml`), so the two `.exe` files run in
a VM without installing anything except Git for Windows. To see the Defender effect, run once with
real-time protection on and once with an exclusion for the git directory and the repository, and
compare `spawn_git_version`.

`probe-fixture gen-repo` takes a few seconds on a Mac, longer on Windows. Run on an otherwise idle
machine; close other builds, or note the load next to the numbers.

## Reading the result

- Compare `spawn_git_version` p50 and p99 with a frame budget (16 ms at 60 Hz). If the p50 spawn
  already eats it, per-interaction spawns are out and a persistent process or a library is needed.
- `show_per_commit_spawn` against `cat_file_batch_per_request` is the case for a persistent
  process: the first is about the spawn floor, the second the cost of a pipe round trip.
- `log_no_walk_stdin_60` is one spawn for a whole screenful: if it is near the floor, batching
  makes spawning acceptable.
- Look at p99 and max, not just p50: Defender scans show up as a long tail.
- `walk_*_first_line` is the time to the first row; `_total` is the full history load, which runs
  once off the UI thread.

## CI

`.github/workflows/spike-git-cost.yml` builds both crates and runs this on macOS arm64, Windows x64
and Windows ARM64, uploading `git-cost-<platform>` (JSON plus both executables). It only runs once
a pull request exists; its first run is recorded under "CI results, 2026-12-01" below. GitHub runners are shared virtual machines,
so treat their numbers as indicative.

## First results, Mac under load, 2026-12-01

Apple M1 Pro, 10 CPUs, macOS, Apple Git 2.54.0, synthetic 100,000-commit repository (93,236
commits reachable from HEAD) with commit-graph. Other builds were running on the machine at the
same time, so these are pessimistic. Milliseconds.

| Measurement | n | min | p50 | p95 | p99 | max |
|---|---|---|---|---|---|---|
| git --version (spawn floor) | 1000 | 10.73 | 15.95 | 26.31 | 34.43 | 46.57 |
| rev-parse HEAD | 1000 | 11.02 | 16.35 | 27.88 | 37.33 | 52.41 |
| show -s per commit (spawn each) | 200 | 12.11 | 18.36 | 29.13 | 38.85 | 46.32 |
| cat-file --batch, per request | 200 | 0.01 | 0.01 | 0.02 | 0.03 | 0.05 |
| cat-file --batch, start-up | 20 | 14.10 | 18.29 | 33.37 | 34.52 | 34.52 |
| log --no-walk --stdin, 60 ids | 50 | 13.32 | 18.37 | 25.91 | 32.43 | 32.43 |
| status --porcelain=v2 --branch | 50 | 14.51 | 21.38 | 35.52 | 50.54 | 50.54 |
| rev-list walk, commit-graph: first line | 5 | 65.22 | 68.99 | 94.23 | 94.23 | 94.23 |
| rev-list walk, commit-graph: total | 5 | 93.94 | 97.75 | 126.61 | 126.61 | 126.61 |
| rev-list walk, no commit-graph: first line | 5 | 520.94 | 531.00 | 631.33 | 631.33 | 631.33 |
| rev-list walk, no commit-graph: total | 5 | 549.78 | 561.13 | 670.86 | 670.86 | 670.86 |

Reading: on a loaded Mac a spawn costs about 16 ms, so one spawn per interaction is borderline; a
persistent `cat-file --batch` answers in microseconds (about 10 us), one `log --stdin` call gets a
screenful for the price of one spawn, and the whole 93k-commit ordered history streams in about
0.1 s with the commit-graph (0.55 s without). The Windows numbers are the open question.

## Windows and CI rounds

### 2026-12-01, round 1: pull request #12, run 46561600913

Failed: nothing. No fix was needed; `macos-arm64`, `windows-x64` and `windows-arm64` were green on the
first run, which was also the first time `git-cost` and `probe-core` were built for Windows. Build
(`--locked`, static C runtime), `probe-fixture gen-repo`, `git-cost`, printing the JSON and the artifact
upload all passed. Job times: 1.3 min (macOS), 2.4 min (Windows x64), 2.8 min (Windows ARM64).

## CI results, 2026-12-01

Run 46561600913, one run per platform, 100,000-commit synthetic repository (93,236 commits reachable
from HEAD), commit-graph written by `gen-repo`, `--iterations 1000`. GitHub-hosted shared runners:
indicative only; other workflows of the pull request were running on other runners at the same time,
and whether Microsoft Defender real-time protection was on for the Windows runners, and
whether the repository directory (`D:\a\_temp`) was excluded, was not checked. Not a measurement of a
physical PC. Git: 2.56.1 on macOS (3 CPUs), 2.56.1.windows.1 on both Windows runners (4 CPUs each).
`CREATE_NO_WINDOW` was set on Windows. Milliseconds, p50 / p95.

| Measure | macOS arm64 | Windows x64 | Windows ARM64 |
|---|---|---|---|
| `git --version` spawn, p50 / p95 | 9.3 / 15.4 | 34.2 / 38.0 | 45.9 / 52.3 |
| `git --version` spawn, p99 / max | 19.4 / 25.6 | 42.2 / 52.7 | 61.2 / 92.2 |
| `rev-parse HEAD` | 10.4 / 20.8 | 37.5 / 40.1 | 47.7 / 51.9 |
| `show -s` per commit (spawn each) | 12.6 / 22.1 | 35.9 / 39.2 | 52.3 / 55.3 |
| `cat-file --batch`, per request | 0.036 / 0.056 | 0.045 / 0.056 | 0.048 / 0.064 |
| `cat-file --batch`, start-up | 11.7 / 22.3 | 32.9 / 37.7 | 45.6 / 47.1 |
| `log --no-walk --stdin`, 60 ids | 15.0 / 22.1 | 37.0 / 41.6 | 50.5 / 54.0 |
| `status --porcelain=v2 --branch` | 13.3 / 20.1 | 36.4 / 38.1 | 50.2 / 52.0 |
| Walk with commit-graph, first line | 91.5 / 94.4 | 94.9 / 96.9 | 114.5 / 142.4 |
| Walk with commit-graph, total | 138.9 / 148.0 | 197.8 / 213.7 | 202.9 / 232.4 |
| Walk without commit-graph, first line | 761.9 / 830.5 | 591.5 / 598.5 | 534.1 / 538.1 |
| Walk without commit-graph, total | 800.3 / 883.2 | 741.1 / 756.5 | 627.6 / 630.6 |

(Walk rows are 5 runs, so p95 is the maximum. `git rev-list HEAD` alone took 312.8 ms on macOS,
286.0 ms on Windows x64 and 361.0 ms on Windows ARM64.)

What the numbers show, without a verdict: a `git` spawn costs about 34 ms on the Windows x64 runner and
about 46 ms on the Windows ARM64 runner, against about 9 ms on the macOS runner and about 16 ms on the
loaded Mac above; a spawn per interaction would exceed a 16.7 ms frame on both Windows runners, while a
persistent `cat-file --batch` costs under 0.07 ms per request everywhere, and one `log --no-walk --stdin`
call for 60 rows costs about one spawn plus 3 to 6 ms. The walk's first line is about 95 to 115 ms with
the commit-graph on all three; the macOS runner is slower than the Mac above (69 ms) there. The macOS
runner's no-commit-graph walk (762 ms) is slower than the Windows runners'. The tails are short on
Windows (p99 within 10 ms of p50 for the x64 spawn), so these runs show no Defender-like long tail;
that does not say what a physical PC with Defender active would show.
