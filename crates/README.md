# Crates

gitMedussa is a Cargo workspace. The member crates live in this folder. The `spikes/` folder is
frozen reference code outside the workspace.

## What each crate is for

- `gitmedussa-core` is the library with no UI dependency. It will hold the Git engine and the
  commit graph. For now it holds the product identity: the display name `gitMedussa` and the
  version, taken from the package version.
- `gitmedussa` is the application. It builds the `gitmedussa` program with GPUI and depends on the
  core crate. For now it opens one window, with the native title bar, that shows the product name.
  Closing the last window quits the application on both systems.
- `gitmedussa-testrepo` is not shipped. It writes a real Git repository with a deterministic
  synthetic history through `git fast-import`: the `synthetic-100k` dataset of the speed benchmark
  (100,000 commits, about 400 branches, remote-tracking branches, tags, merges, octopus merges,
  unmerged branches, non-ASCII authors, clock skew), and small repositories for tests. Other
  crates use the library as a dev-dependency
  (`gitmedussa-testrepo = { path = "../gitmedussa-testrepo" }`) and call
  `gitmedussa_testrepo::make_small_repo(&dir, commits, seed)`, which returns a `Summary` (counts,
  HEAD id) to assert on; `generate(&dir, &Options { .. })` gives full control, including
  `commit_graph: false` for the slow-path tests. The folder must be missing or empty; nothing is
  ever deleted. The same options and seed give the same commit ids on every system. It runs the
  `git` found on `PATH`, with the user's and the system's Git configuration switched off.

## Build, test and run

Run these from the repository root. You need the Rust toolchain pinned in
`.github/workflows/ci.yml` (the `RUST_TOOLCHAIN` variable).

```sh
cargo build --release     # the program lands in target/release/gitmedussa
cargo test --workspace    # headless: no window and no GPU are needed
cargo run --release
```

Set `GITMEDUSSA_DEBUG=1` to make the application print `gitmedussa: first frame presented` to the
error output when the platform has presented its first frame. GPUI only draws while the screen is
unlocked.

## Command line

The program takes these arguments; anything else is an error on stderr with exit code 2 and no
window. The bench modes are what `tools/bench/bench-mac.sh` runs; the definitions of the figures
are in [docs/benchmarks/README.md](../docs/benchmarks/README.md).

- `--version` prints `gitMedussa <version>` and exits 0 without a window.
- `--bench startup --out <file> [--launch-epoch-ms <n>]` opens the main window and, when the first
  frame has been presented, writes a JSON result to `<file>` and exits 0.
- `--bench idle --seconds <n> --out <file> [--launch-epoch-ms <n>]` does the same, then stays idle
  for `n` seconds before writing the result and exiting.

If no frame is presented within 30 s (screen locked), the result has status `timeout` and the exit
code is 3; exit code 4 means the result file could not be written. A release build on Windows has
no console, so these messages are not visible there. A new scenario is a module in
`gitmedussa/src/bench/` plus one line in its `SCENARIOS` table.

CI also runs `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings`
on macOS (Apple Silicon), Windows x64 and Windows ARM64. The tip of every branch must pass them.

### The benchmark dataset

```sh
cargo run --release -p gitmedussa-testrepo -- /path/to/new-empty-folder   # synthetic-100k, about 11 s
cargo run --release -p gitmedussa-testrepo -- /path/to/folder --commits 5000 --branches 60 --tags 8 --seed 3 --no-commit-graph
cargo test --release -p gitmedussa-testrepo -- --ignored --nocapture full_synthetic_100k
```

With no option the binary builds `synthetic-100k` (100000 commits, 400 branches, 40 tags, seed 1,
commit-graph written) and prints the summary as `key: value` lines, ending with `head` and
`disk_bytes`. Exit code 2 is a usage error, 1 is a failure (for example a folder that is not empty).

Tests are written first: a commit that adds a failing test comes before the commit that makes it
pass.
