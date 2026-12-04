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

**Ownership and threads.** The loader thread only runs `git` and parses its output into owned,
compact batches (the loader's own batch type), which it sends to the main thread as
`LoadEvent::Commits(batch)`. The main thread owns everything painting reads: the graph view's model
holds the commit store (the loader's type, implementing `CommitStore` and `CommitRows`) and the
layout (a `GraphLayout`). A foreground task drains the channel; for each batch the model calls
`store.append(batch)` (by move) and `push_commit` once per row it returns, and passes `RefsKnown`
to `store.set_refs`, then notifies. Painting reads the store and calls `fill_window` on the same
thread: no lock and no waiting for the loader. Core reads allocate nothing; the graph view copies
the text it shows into its own small cache of the visible rows (GPUI text is a `SharedString`). The
first batch is small and sent at once so the first rows appear before the load ends; later batches
hold thousands of commits. Ref labels are resolved to rows by the store as batches arrive; there is
no map from every commit id to its row.

Rules that hold for every piece: row indices are stable (row `n` is the `n`th commit of the load
and never changes; only its labels can, when refs are set again); after the model has handled the
queued events the store and the layout have the same row count; an empty batch is allowed and adds
nothing; `Finished` or `Failed` is the last event of a load (refs never come after `Finished`), and
a sender dropped without either means failed; one load has one sender, one receiver, one store and
one layout, and a reload starts all four afresh. The channel is created by the model's owner, and
its type is not fixed in core: the briefs of the loader and the view must name it.

| Type | What it is | Size |
|---|---|---|
| `ObjectId` | 20-byte SHA-1 object id, `Copy`. `from_hex` / `from_hex_bytes` (any case), `to_hex()` and `short_hex(len)` into a stack `Hex` (no allocation; short length clamped to 7..=40). A 64-digit SHA-256 id fails with `ParseObjectIdError::Sha256Unsupported`: SHA-256 repositories are a documented limit. | 20 bytes |
| `CommitView<'a>` | One commit, **borrowed**: id, `parents: &[ObjectId]`, author name and email, author time (seconds) and UTC offset (minutes), subject. The loader builds it from its parse buffer; the store hands it out per row. Never stored. | 96 bytes, on the stack only |
| `CommitRows` | The store's read side, for the graph view: `row_count()`, `commit(row) -> Option<CommitView>`, `labels(row) -> &[GitRef]` (sorted by kind, then name). Reads allocate nothing. Implemented by the loader's store. | none |
| `CommitStore` | The store's write side, for the graph view's model: `type Batch`, `append(batch) -> Range<RowIndex>` (rows added, by move), `set_refs(refs)`. Implemented by the loader's store. | none |
| `GitRef`, `RefKind` | A label: kind (`Head` for a detached HEAD, `LocalBranch`, `RemoteBranch`, `Tag`, `Stash`), short name, target commit (a tag's peeled commit), `is_checked_out` for the branch HEAD is on. `RefKind` sorts in display order. | owned, a few hundred per repository |
| `Edge`, `EdgeKind`, `GraphRow<'a>`, `RowWindow` | The row geometry the layout emits and the view paints: node lane, colour index, merge flag and edges `Through` / `ToNode` / `FromNode`, each with explicit from and to lanes (`u16`, at most `MAX_LANE`) and a colour index the view reduces modulo its palette. Rows join up: the lanes leaving the bottom of a row are the lanes entering the top of the next, so each row paints in isolation. `RowWindow` is the reusable buffer for the visible rows. | `Edge` 6 bytes; `RowWindow` 8 bytes per row plus 6 per edge |
| `GraphLayout` | The incremental layout trait, on the main thread: `push_commit(id, parents)` in display order (children before parents, while commits still stream in), `fill_window(range, &mut RowWindow)` (both `&mut self`). Rows never change once emitted. Keeps a few bytes per row (no parent ids) plus checkpoints, and replays a window from the nearest checkpoint. | about 4 to 10 bytes per row |
| `LoadEvent<B>` | Loader to main thread, `Send` when the batch type `B` is: `Commits(B)`, `RefsKnown(Vec<GitRef>)` (any time; a later one replaces an earlier one), `Finished { total }`, `Failed(Error)`. | small, plus the batch |
| `Error`, `UnsupportedReason` | What the user must be told: Git not found, Git too old, not a repository, Git failed (exit code and stderr excerpt), Git could not be run (`git_io`), unreadable output (`malformed_output`), unsupported repository. `Error::object_id` maps a SHA-256 id to the unsupported repository and any other bad id to unreadable output. `Display` is plain English. | |
| `GitVersion` | Parsed `git --version` (Apple and Windows suffixes dropped), ordered by major, minor, patch. | 12 bytes |

## Graph layout

`gitmedussa-core::layout` holds `LaneLayout`, the `GraphLayout` the graph view uses, and
`check_window` / `check_layout`, which check any layout's rows against the contract (rows join
up, edges touch their node, nothing enters row 0, no lane above `MAX_LANE`). The module
documentation has the rules with pictures; in plain words:

- A commit's node sits where the lines waiting for it are, preferring the lane of its own branch
  (a line from a child's first parent); the other waiting lines bend into it.
- A new branch tip takes the leftmost free lane, so lanes freed by ended branches are reused.
- The first parent's line goes straight down in the node's lane: a branch keeps its lane, and its
  colour, while it lives.
- A merge line leaves the node sideways in one elbow. It joins a line that already waits for the
  same parent, or else opens the free lane it reaches by crossing the fewest lines (the left one
  on a tie). A lane freed at a node is not reused in that same row.
- Lines never shift sideways between their ends. Measured, the widest row is one lane wider than
  the most lines open in any row, and rows are 7 to 13 % wider than their open lines on average;
  where the history narrows going down, gaps can be large in some rows. Compaction would fill
  them at the price of wandering lines and diagonal rows; it is left out, an open question.
- New lines take the next of 8 colour indices (`LANE_COLORS`) that differs from both neighbours,
  from the lane's previous line and, for a merge line, from its node.
- Bad input (missing parents, a parent before its child, repeated parents or commits) is drawn,
  never refused; lines beyond the highest lane fold into it.

Measured in release on this Mac (`cargo test -p gitmedussa-core --release --test layout_bench --
--ignored --nocapture`), on a generated 100,000-commit history with about 400 branches alive at
once: all pushes 4.8 ms; a 60-row window anywhere 24 µs on average (the worst of 3,000 between 43
and 92 µs over runs), the next page when scrolling 21 µs (a one-row scroll costs the same as a
jump); 2.95 bytes per row plus a checkpoint every 256 rows, 0.7 MB persistent in all; widest row 418
lanes for 417 lines open, against 7,770 for a layout that never reuses a lane. No allocation per
commit in the steady state and none per window once warm (`tests/layout_alloc.rs`).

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
