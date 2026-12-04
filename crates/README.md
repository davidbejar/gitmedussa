# Crates

gitMedussa is a Cargo workspace. The member crates live in this folder. The `spikes/` folder is
frozen reference code outside the workspace.

## What each crate is for

- `gitmedussa-core` is the library with no UI dependency. It will hold the Git engine and the
  commit graph. For now it holds the product identity (the display name `gitMedussa` and the
  version) and the small shared types the iteration 1 packages pass between each other (see
  "Shared types" below).
- `gitmedussa` is the application. It builds the `gitmedussa` program with GPUI and depends on the
  core crate. For now it opens one window, with the native title bar, that shows the product name.
  Closing the last window quits the application on both systems.

## Shared types

The packages of iteration 1 pass these types between each other; they live in `gitmedussa-core`
(no UI dependency, no third-party crate) and each has rustdoc saying who produces and who reads
it. Names are re-exported at the crate root.

| Type | What it is | Size |
|---|---|---|
| `ObjectId` | 20-byte SHA-1 object id, `Copy`. `from_hex` / `from_hex_bytes` (any case), `to_hex()` and `short_hex(len)` into a stack `Hex` (no allocation; short length clamped to 7..=40). A 64-digit SHA-256 id fails with `ParseObjectIdError::Sha256Unsupported`: SHA-256 repositories are a documented limit. | 20 bytes |
| `CommitView<'a>` | One commit as the loader parses it, **borrowed**: id, `parents: &[ObjectId]`, author name and email, author time (seconds) and UTC offset (minutes), subject. Never stored: the loader's string arena holds the compact form. | 96 bytes, on the stack only |
| `GitRef`, `RefKind` | A label: kind (`Head` for a detached HEAD, `LocalBranch`, `RemoteBranch`, `Tag`, `Stash`), short name, target commit (a tag's peeled commit), `is_checked_out` for the branch HEAD is on. `RefKind` sorts in display order. | owned, a few hundred per repository |
| `Edge`, `EdgeKind`, `GraphRow<'a>`, `RowWindow` | The row geometry the layout emits and the view paints: node lane, colour index, merge flag and edges `Through` / `ToNode` / `FromNode`, each with explicit from and to lanes (`u16`, at most `MAX_LANE`) and a colour index the view reduces modulo its palette. `RowWindow` is the reusable buffer for the visible rows. | `Edge` 6 bytes; `RowWindow` 8 bytes per row plus 6 per edge |
| `GraphLayout` | The incremental layout trait: `push_commit(id, parents)` in display order (children before parents, while commits still stream in), `fill_window(range, &mut RowWindow)` (both `&mut self`). Rows never change once emitted. | none |
| `LoadEvent` | Loader to view, `Send`: `CommitsAppended { first_row, count }` (a notification; the commits are read from the loader's store), `RefsKnown`, `Finished { total }`, `Failed(Error)`. | small |
| `Error`, `UnsupportedReason` | What the user must be told: Git not found, Git too old, not a repository, Git failed, unsupported repository. `Display` is plain English. | |
| `GitVersion` | Parsed `git --version` (Apple and Windows suffixes dropped), ordered by major, minor, patch. | 12 bytes |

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

Tests are written first: a commit that adds a failing test comes before the commit that makes it
pass.
