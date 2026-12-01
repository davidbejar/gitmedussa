# probe-core

The shared data core for the two UI toolkit probes (GPUI and Slint). It is throwaway spike code
under `spikes/`, like the probes themselves.

The toolkit comparison is only fair if both probes draw **identical data obtained through an
identical API**, with the cost of Git kept out of the measurement. This crate provides that:

- `probe-fixture`, a command-line tool that generates a synthetic 100,000-commit repository and a
  20,000-line diff, reads the repository with the installed `git`, lays out the commit graph and
  writes one **snapshot file**;
- `probe_core`, a small library both probes link: it loads the snapshot in a few milliseconds and
  hands out plain row data through a pull-based **row API**.

No UI dependency, no async runtime, no third-party crates.

## The API both probes use

Everything a probe needs is in `probe_core::snapshot`, `probe_core::rows`, `probe_core::layout` and
`probe_core::diff`.

```rust
use probe_core::layout::EdgeKind;
use probe_core::rows::{RowOptions, Rows, GEOMETRY, LANE_PALETTE, AVATAR_PALETTE};
use probe_core::snapshot::Snapshot;

// Once, about 2 ms at 100,000 commits. into_static() keeps the snapshot for the life of the
// process, so a Rows<'static> can live next to it in the probe's view struct.
let snap: &'static Snapshot = Snapshot::load("probe-100k-topo.snap")?.into_static();
let total_rows = snap.row_count();                    // size the virtual list
let graph_lanes = snap.lane_width();                  // widest row, in lanes

let mut rows: Rows<'static> = Rows::new(snap);        // once; its buffers are reused
// every frame, for the visible rows:
rows.fill(first..first + visible, &RowOptions::default());
for row in rows.iter() {
    // row.index, row.short_sha, row.subject, row.author_name, row.author_email,
    // row.author_initials, row.avatar_color, row.date, row.refs (chips),
    // row.node_lane, row.node_color, row.is_merge, row.width, row.edges
}
let widest_here = rows.max_width();                   // lanes needed by this window only
let jump_to = snap.find_by_sha_prefix("a73a880");     // Option<u32>, the topmost match
```

| Item | What it is |
|---|---|
| `Snapshot::load(path)` / `Snapshot::from_bytes(&[u8])` | Load and fully validate a snapshot file. |
| `Snapshot::into_static(self) -> &'static Snapshot` | Keep the snapshot for the life of the process (the prescribed way to hold it). |
| `Snapshot::row_count() -> u32` | Number of rows (commits). Row 0 is the top. |
| `Snapshot::lane_width() -> u16` | Lanes the whole graph needs. |
| `Snapshot::rows(range, &RowOptions) -> Rows` | Convenience: a fresh window. |
| `Rows::new(&snap)`, `Rows::fill(range, &RowOptions)` | Reusable window; no allocation once warm. Ranges are clamped; an inverted range is empty. |
| `Rows::len()`, `get(i)`, `iter()`, `range()`, `max_width()` | Read the window. `get(i)` is window-relative; `Row::index` is absolute. |
| `Snapshot::find_by_sha_prefix(&str) -> Option<u32>` | Hex prefix, any case; `None` for empty, non-hex or too long. |
| `Snapshot::sha_hex(row)`, `parents(row)`, `author_time(row)`, `chips(row)` | Extras for detail panes. |
| `RowOptions { date_style, now }` | `DateStyle::Relative` (default, "3 days ago") or `Absolute` ("2026-01-23 16:29" in the author's own UTC offset). `now: None` measures relative dates from the newest commit in the snapshot, so both probes print the same text on any day. |
| `LANE_PALETTE`, `AVATAR_PALETTE` | `0xRRGGBB` colours indexed by `node_color`/`Edge::color` and `avatar_color`, from the approved mockup. |
| `GEOMETRY`, `GEOMETRY_COMPACT` | The mockup's row height, lane width, node and merge-dot size, elbow radius, padding and stroke. |
| `Diff::parse(String)`, `generate_diff(seed, lines)` | Diff view fixture: `Diff::lines()` gives `DiffLine { kind, old_line, new_line, start, end }`; `line_text(i)` and `content(i)` give the text. |

A `Row` borrows its strings from the snapshot and from the `Rows` buffer, so it costs nothing to
read. A probe whose toolkit wants owned model data (Slint's `VecModel`) copies what it shows.

**Holding the snapshot.** `Rows<'s>` borrows the snapshot, so it cannot sit in the same struct as
an owned `Snapshot`. Both probes should do the same thing: call `into_static()` once after loading
and store `&'static Snapshot` and `Rows<'static>` side by side (see the doc test on `into_static`).
Where that does not fit, calling `snap.rows(range, &options)` each frame is the fallback; it
allocates a fresh window and measured about the same (38 to 43 µs against 36 to 37 µs for 60
rows).

### Drawing a row

A row needs nothing from its neighbours. Coordinates are row-local: `x(l) = pad + l * lane_width +
lane_width / 2`, centre line `c = row_height / 2`, elbow radius `r`. This is exactly the path
logic of `layout()` in `docs/design/mockup/Main.dc.html`.

| `EdgeKind` | Path in this row | Colour |
|---|---|---|
| `Vertical` | `x(lane)`, top to bottom | `lane` |
| `TopToNode` | `x(node)`, top to `c` | `node` |
| `NodeToBottom` | `x(node)`, `c` to bottom | `node` |
| `CurveIn` | down `x(lane)` from the top to `c - r`, quarter curve, then horizontal at `c` to `x(node)` | `lane` (the child's line) |
| `CurveOut` | horizontal at `c` from `x(node)` to `x(lane) ∓ r`, quarter curve, then down `x(lane)` to the bottom | `lane` (the parent's line) |

Draw edges first, then the node: the avatar circle (`node_diameter`, `AVATAR_PALETTE[avatar_color]`,
`author_initials`) for an ordinary commit, the small merge dot (`merge_dot_diameter`, lane colour)
when `is_merge`. `Edge::color` is always `lane % 8`.

Ref chips (`row.refs`) come in display order: detached `HEAD`, the checked-out branch
(`is_head`), other local branches, remote branches, tags. A local branch that has a remote branch
of the same name on the same commit carries `on_remote = true` and the remote chip is omitted,
as in the mockup. `origin/HEAD` is never a chip.

## Lane layout

One greedy pass over the rows in walk order (children before parents). The state between two rows
is a vector of slots; each occupied slot holds the row of the parent its line is travelling to.

1. The node takes the leftmost slot awaiting it; a branch tip with none takes the leftmost free slot.
2. Every other slot awaiting this node ends here with a `CurveIn` (an elbow at the parent row).
3. The first parent continues straight down in the node's lane.
4. Each further parent joins the slot already awaiting it, or else takes the leftmost slot that was
   free before this row, with a `CurveOut` (an elbow at the child row). Slots freed in this row
   are not reused by it, so a line that ends and a line that starts never meet at one node.
5. Freed slots are reused by later rows; trailing free slots are dropped.

Lines never move sideways between their two elbows, so a lane's colour, `lane % 8`, is constant
along a line from where it starts to where it bends into another lane. The single `step` function
that applies these rules is shared by the full pass and by window replay.

**Resumable.** The slot vector is copied every 1,024 rows (a checkpoint; 46,680 bytes of
checkpoints for the 100,000-commit fixture in topological order); `rows(range)` replays at most 1,023 rows from the
nearest checkpoint without producing output, then lays out the window. A property test over random
graphs checks that every window equals the full pass exactly.

### Known limits of the layout

- **Wide graphs in topological order.** A line occupies its lane from its first row to its fork
  point. In `--topo-order` Git prints each line of history as a block, so a branch whose tip is
  printed high up but forked far below holds a lane across everything in between. On the
  100,000-commit fixture that gives a widest row of 157 lanes and a mean of 119 (the research
  measured 111 to 116 on git/git). `--date-order` gives 42 and 37 on the same fixture. There is no
  compaction, no maximum width with line-jumping, and no collapsing of merged branches, all of
  which GitKraken-style views use to stay narrow.
- **No crossing minimisation.** Merge parents take the leftmost free slot even when that is left
  of the node and the line must cross every lane in between; a slot to the right would often
  cross fewer.
- **The first parent always keeps the node's lane.** When two branches fork from the same commit,
  each keeps its own lane down to the fork. GitKraken does the same (an elbow at the parent), but
  joining an already open lane earlier would be narrower.
- **Leftmost wins.** When several lines end at one node, the node takes the leftmost of them, not
  the one of its first-parent child, so a mainline can step sideways where a branch to its left
  ends at the same commit.
- **Colour by column.** Two unrelated lines that use the same column at different times share a
  colour; a line that bends into another lane takes that lane's colour.
- **Overlaps on the centre line.** Several curves in one row (a merge with lines ending at it and
  lines leaving it) all run horizontally at the node's centre line, so their horizontal parts lie
  on top of each other. A `CurveOut` that joins a lane already holding a line is drawn over that
  lane's `Vertical` in the lower half of the row.
- **Long horizontal runs.** In topological order a curve can cross more than 100 lanes in one row.
- Lane numbers are `u16`; a graph wider than 65,535 lanes is not supported (the widest measured is
  157).
- Row widths are computed when a window is laid out and are not stored, so finding the widest row
  costs a full pass.

## Loading from Git

`probe_core::loader` runs one `git log` and streams it (`Walk` is an iterator that yields each
commit as it is parsed; `load_snapshot` builds a snapshot and reports time to first record):

```text
git --no-pager -C <repo> -c i18n.logOutputEncoding=UTF-8 log
    --ignore-missing --branches --remotes --tags HEAD --topo-order | --date-order
    -z --no-color --no-show-signature --date=raw
    --decorate=full --decorate-refs=refs/heads/ --decorate-refs=refs/remotes/
    --decorate-refs=refs/tags/ --decorate-refs=HEAD
    --format=%H%x00%P%x00%an%x00%ae%x00%ad%x00%s%x00%D
```

- One ordered walk: `--topo-order`/`--date-order` guarantee children before parents. With a
  commit-graph file Git streams such a walk; without one it walks everything first. Measured on the
  fixture: first row at about 60 to 75 ms with the commit-graph and about 490 to 640 ms without.
- Refs come in the same stream through `%D`, as full names, with the decorated namespaces named
  explicitly (this overrides a user's `log.excludeDecoration`). Annotated tags decorate the commit
  they point at.
- `--branches --remotes --tags HEAD` instead of `--all`, so notes, stash and other private refs do
  not add commits without a chip. `--ignore-missing` tolerates an unborn `HEAD`.
- Author and subject are read in the same walk. They cost about 6.5 µs per commit here (the
  research measured 8 µs), which is most of the 0.65 to 0.69 s total walk and the reason the
  commit-graph does not shorten the total. The probes load a prepared snapshot, so this stays out
  of the UI comparison; a product would fetch these fields lazily.
- Fields are separated by NUL (`%x00`) and records by NUL (`-z`); every record has exactly seven
  fields and must start with a hex id, so a desynchronised stream is an error, not shifted data.
- **Text is converted lossily**: bytes in names, emails and subjects that are not UTF-8 become
  U+FFFD.
- `GIT_FLUSH=0` lets Git fill its stdio buffer instead of flushing per record on a pipe; the
  loader reads through a 64 KiB buffer. `GIT_OPTIONAL_LOCKS=0` keeps the read from taking locks.
- Parents that are not part of the walk (a shallow clone) are dropped and counted.

## Snapshot file format (version 1)

All integers little-endian. One `fs::read` of the whole file, then every section is decoded into
owned arrays and validated. A memory map would avoid the copy but needs `unsafe` or a dependency,
and the measured load is already about 2 ms for 9.6 MB.

| Offset | Size | Field |
|---|---|---|
| 0 | 8 | magic `GMPROBE\0` |
| 8 | 4 | format version, `1`; any other value is rejected |
| 12 | 1 | object id length (20 for SHA-1, 32 for SHA-256), then 3 zero bytes |
| 16 | 4 × 9 | commits `n`, parent links `p`, authors `a`, chips `c`, subject bytes, author text bytes, chip name bytes, checkpoint interval, checkpoint slot count |
| 52 | 2 + 2 | lane width (widest row), reserved |
| 56 | 8 | sum of row widths (for the mean) |
| 64 | 8 | reference time (newest author time), seconds since the epoch |
| 72 | 4 + 4 | parent links dropped while building, reserved |

Then, in this order: ids (`n × idlen`), parent offsets (`n + 1` × u32) and parent rows (`p` × u32)
in compressed sparse row form, author index per row (`n` × u32), author time (`n` × i64), author
UTC offset in minutes (`n` × i16), node lane (`n` × u16), subject offsets (`n + 1` × u32) and
subject text (UTF-8), author offsets (`2a + 1` × u32, name then email) and author text, chip rows
(`c` × u32, sorted), chip kinds (`c` × u8: 0 HEAD, 1 branch, 2 remote, 3 tag), chip flags (`c` ×
u8: 1 checked out, 2 also on a remote), chip name offsets (`c + 1` × u32) and names, checkpoint
offsets (`ceil(n / interval) + 1` × u32) and checkpoint slots (u32, `0xFFFFFFFF` = free).

The exact file length follows from the header, so truncation and trailing bytes are detected first.
Loading then checks parents lie below their children, offsets are monotonic and on character
boundaries, text is UTF-8, author and chip indices are in range and node lanes are inside the stored
width. Initials and avatar colours are derived on load, not stored. In memory a snapshot takes
about 49 bytes per commit without text and 96 with it.

## Fixtures

```sh
cd spikes/probe-core
cargo build --release
W=$(mktemp -d)                                   # outside the repository
target/release/probe-fixture gen-repo "$W/repo"  # 100,000 commits, 400 branches, 36 tags, seed 1
target/release/probe-fixture snapshot "$W/repo" -o "$W/probe-100k-topo.snap"
target/release/probe-fixture snapshot "$W/repo" -o "$W/probe-100k-date.snap" --date-order
target/release/probe-fixture gen-diff -o "$W/probe-20k.diff"
target/release/probe-fixture inspect "$W/probe-100k-topo.snap" --rows 0..40
target/release/probe-fixture bench "$W/repo"     # one JSON object
```

`gen-repo` options: `--commits N`, `--branches N` (design range 300 to 500; smaller values are
allowed for tests), `--tags N`, `--seed S`, `--no-commit-graph`. `snapshot` and `bench` take
`--date-order`, `--interval N` and `--config name=value` (passed to Git as `-c`, for example
`core.commitGraph=false`). The CI workflow `spike-core.yml` uploads the snapshots, the diff and
the bench output for each platform as the artifacts `probe-fixtures-macos-arm64`,
`probe-fixtures-windows-x64` and `probe-fixtures-windows-arm64`. The generator is deterministic, so
the files should be byte-identical on all three; the log prints their SHA-256.

### Synthetic repository

A seeded simulation of a team workflow written straight into `git fast-import`: `main` and
`develop`; feature, bugfix, chore, experiment and per-user branches off `develop` (some nested in
other features, a few long-running ones that merge `develop` back in); releases merged into `main`,
tagged and merged back into `develop`; hotfixes off `main`; an orphan `gh-pages` root; abandoned
branches that are never merged; octopus merges paced to about one per 2,500 commits. At the end it
keeps exactly the requested number of local branches (every never-merged branch, then merged ones
chosen at random), sets remote-tracking branches for about half of them (some behind) plus
remote-only ones, and the requested number of tags. Then it packs refs and, unless told not to,
writes the commit-graph.

40 fictional authors on reserved example domains (Latin with diacritics, Cyrillic, Chinese and
Japanese names, a one-word name, a bot), subjects from templates of varying length, timestamps
increasing by 20 s to 74 min per commit from 2019-01-07. Every commit changes one small file. No
floating-point library function is used, so the stream is identical on every platform. Default:
100,000 commits, 10,795 merges (40 octopus), 2 roots, 400 local branches (84 never merged), 247
remote branches, 36 tags, in about 8 s on an M1 Pro.

### Diff fixture

`generate_diff(seed, 20_000)`: twelve files (Rust, TypeScript, C and Markdown changes, a new file,
a deleted file, a binary file, and a minified JSON file whose changed lines are 2,000 to 12,000
characters long), 20,099 lines with seed 1. The parser delimits hunks by their `@@` counts, so a
removed line that starts with `--` is not mistaken for a file header, and accepts CRLF.

## Tests

Written first, then the code (the commit history shows the order). `cargo test` runs:

- layout on hand-built graphs (linear, branch and merge, octopus, criss-cross, several roots, lane
  reuse, no same-row reuse, joining an awaited lane, colours), line continuity between rows and
  checkpoint-resume identity as property tests over random graphs with fixed seeds;
- snapshot build (parent rows, missing parents, author interning, chips), save/load round trip
  (SHA-1, SHA-256, empty), and rejection of bad magic, old and newer versions, truncation, trailing
  bytes and corrupt sections;
- the row API (contents, dates, clamped and inverted ranges, refill without buffer growth, SHA
  prefix lookup) and date formatting;
- the loader against small repositories built in the test with `git fast-import` (invalid UTF-8 and
  a tab in a subject, a UTF-8 author, odd UTC offsets, annotated and lightweight tags, a remote
  branch, a symbolic `origin/HEAD`, detached `HEAD`, both orders, an empty repository, a
  non-repository, an early drop);
- the generator (same seed gives the same stream and the same commit ids; counts, merges, octopus
  merges, roots, authors, monotonic times), the diff generator and parser, and the CLI end to end.

Every `git` started by a test ignores system and global configuration and has a fixed identity
and dates, so the tests behave the same on macOS, Windows and CI.

## Dependencies

None. The pseudo-random generator (SplitMix64), date formatting (Hinnant's civil-from-days),
argument parsing and JSON output are a few dozen lines each, which is less to review than any
crate that would replace them. The `bench` command reads peak memory through `getrusage` on macOS
and `K32GetProcessMemoryInfo` on Windows, declared directly.
