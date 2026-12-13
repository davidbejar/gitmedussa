# Diffs

This page follows a diff from a click on a changed file to the painted rows: the worker that reads
both versions from Git, the Rust diff engine and its limits, and the Diff view. It is for an
engineer working on any of them.

## The split of work

Git does not compute the diffs. Git lists which files changed in a commit and hands over the bytes
of each version; Rust computes the line diff, the word marks and the layouts. This keeps every diff
under the program's own control (limits, cancellation, no external diff program can run) and lets
the view ask for exactly the rows it shows.

Both choices are recorded decisions: [ADR-0044](../decisions/adr/0044-compute-line-diffs-in-rust.md) (Rust computes the diff) and [ADR-0045](../decisions/adr/0045-never-run-external-diff-programs-or-textconv.md) (no external diff program or `textconv` runs).

| Stage | Where | Runs on |
|---|---|---|
| Commit object and changed-file list | `DetailsWorker`, [`details/mod.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/details/mod.rs); [`changes.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/changes.rs) | `commit-details` thread, `cat-file --batch` and two `diff-tree` runs |
| Both versions of one file | [`details/file.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa-core/src/details/file.rs) | `file-content` thread, its own `cat-file --batch-check` and `--batch` |
| The line diff | `FileDiff::compute`, [`diff/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/diff) | `file-diff-compute` thread |
| Moving the reply into a document | [`graph/file_diff.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/file_diff.rs) | main thread, constant work |
| Split and inline layouts of a large file | [`diff/body.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/body.rs) | background executor above 40,000 lines or 2,000 hunks |
| Rows in view, word marks, painting | `DiffView`, [`diff/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/diff) | main thread, rows in view only |

<figure markdown="span">
  ![The Diff view in split layout beside the one-column graph, with changed words highlighted](../assets/screens/diff-split.png)
  <figcaption>A file's diff in split layout, with word marks; the graph shrinks to one column beside it</figcaption>
</figure>

## From a click to painted rows

```mermaid
sequenceDiagram
    participant P as Main thread (details panel and Diff view)
    participant D as commit-details
    participant F as file-content
    participant C as file-diff-compute
    participant G as git
    P->>D: request(commit), generation n
    D->>G: cat-file --batch (commit object)
    D-->>P: Commit
    D->>G: diff-tree --raw and diff-tree --numstat
    D-->>P: Files, then FilesFinal with line counts
    P->>F: request_file(file), file generation m
    F->>G: cat-file --batch-check (sizes of both sides)
    Note over F: binary or over 5 MiB answers at once
    F->>G: cat-file --batch (both blobs)
    Note over F: binary sniff, then the 20,000-line check
    F->>C: compute job (both texts)
    C-->>P: Diff(TextDiff), file generation m
    P->>P: build the DiffDocument (constant work)
    Note over P: paint the rows in view
```

1. **Selecting a commit.** The details panel calls `DetailsWorker::request`. The worker reads the
   commit object through its long-lived `cat-file --batch` and sends it first. Then it starts two
   `git diff-tree` runs at once: `--raw` for the file list, with rename detection at 50 %
   similarity and a rename limit of 1,000, and `--numstat` for the line counts. It sends the list as
   `Files` as soon as it is parsed, and again as `FilesFinal` with the counts. A merge commit is
   compared with its first parent.
2. **Clicking a file.** The panel emits `FileSelected`;
   [`graph/file_diff.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/file_diff.rs)
   calls `request_file`. That supersedes only the previous file request; a line-count run still
   going for the commit is not touched.
3. **Reading the versions, cheapest check first.** A submodule entry, or the same blob on both
   sides, is answered without Git. The absent side of an added or deleted file is empty and never
   read. Then the sizes come from the object headers (`--batch-check`): a file Git already counted
   as binary is answered `Binary`, and a file over the byte limit is answered `TooLarge`. Only then
   are the contents read. The first 8,000 bytes decide binary before the rest is read, and then the
   line limit is checked.
4. **Computing.** The two texts go to the `file-diff-compute` thread, which runs
   `FileDiff::compute`. One computation runs and at most one waits; a newer request replaces the
   waiting one. A computation cannot be interrupted. If its file has been superseded by the time it
   ends, the worker drops and frees the result and never sends it.
5. **Showing.** The reply comes back on the file channel. The main thread moves it into a
   `DiffDocument` without copying the text, and the Diff view draws it.

Each step is cancelled by a newer request, as described in [Threads and tasks](threads-and-tasks.md).
The file reader and its two `cat-file` processes exist only while a diff is open: `release_file`
closes them when the diff closes.

## The diff engine

The engine ([`crates/gitmedussa-core/src/diff/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/diff))
takes bytes and returns a diff. It runs no `git`, reads no file and knows nothing of the window.

- **`FileDiff`** is the line diff of one file: hunks, change blocks and addressable display rows.
  It uses the histogram algorithm (as `git diff --histogram`) from `gix-imara-diff`, and switches to
  Myers above 100,000 lines of both sides together. It holds no text: it refers into the two
  buffers, which travel beside it in a `TextDiff`. Options: three lines of context or the whole
  file, and ignoring whitespace with the meaning of `git diff -w`.
- **Binary detection** follows Git's rule: a NUL byte in the first 8,000 bytes.
- **Word marks** (`word_diff`) compare one removed line with one added line and return byte ranges
  to highlight. `FileDiff::pair_block` decides which removed line is compared with which added line
  inside a change block. It pairs lines only in small blocks, only when they are near each other and
  similar enough, and skips very long lines; the bounds are in the
  [reference](reference.md#commit-details-and-diffs).
- **The three layouts.** Unified rows come straight from `FileDiff`. `AlignedSplitLayout` (split)
  and `InlineLayout` (inline) put a removed line and the line it was compared with on one row, so
  building them pairs every block of the file once.
- **MD5** of a binary file is computed only when the user clicks "Compute MD5", streamed in 64 KiB
  chunks (`md5_of_reader`) so a large blob never sits in memory whole.

## Limits

The limits keep one click from freezing the window or filling memory. A diff over 20,000 lines or
5 MiB, counted over both sides together, shows a "too large" panel with "Load anyway". Even when
forced, a diff over 500,000 lines is refused, and so is any side over 1 GiB (line starts are stored
as `u32`). The size check runs on the object headers before any content is read, so a 2 GB blob
costs one `--batch-check` request, not a read. The constants are in the
[reference](reference.md#commit-details-and-diffs).

Not loading large diffs until asked and hashing binaries only on request are recorded decisions: [ADR-0048](../decisions/adr/0048-do-not-load-very-large-diffs-until-asked.md), with its limits in [ADR-0054](../decisions/adr/0054-limit-large-diffs-and-refuse-load-anyway-above-a-ceiling.md) (a working choice, not confirmed), and [ADR-0049](../decisions/adr/0049-compute-a-binary-files-md5-only-on-request.md).

## The Diff view

The view ([`crates/gitmedussa/src/diff/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa/src/diff))
is a pure view over the `DiffDocument` it is given: it runs no `git`, reads no file and computes no
diff. A choice that needs a new document (ignore whitespace, whole file, "Load anyway", an MD5)
leaves as a `DiffEvent`, and the owner answers with a new document. The choices that need none
(unified, split or inline layout, word diff on or off, scrolling) happen in the view.

**Rows to pixels.** [`diff/rows.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/rows.rs)
puts the three layouts behind one `RowMap`. Lines and hunk headers have different heights, with a
gap above every header after the first, so a row's position is not a simple multiplication. One
small table per layout, one entry per hunk, turns rows into pixels and back in logarithmic time.
The reading position survives a change of layout, context or document. The scroll position is kept
in `f64` pixels ([`diff/scroll.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/scroll.rs)),
so a diff two million pixels tall loses no lines to `f32` rounding.

**Painting.** The body ([`diff/body.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/diff/body.rs))
is one GPUI `canvas` that paints quads and shaped text for the rows in view only. Nothing a frame
does is proportional to the number of rows or the length of a line: a displayed line is cut at
4,096 bytes with a marker, and tabs expand to four columns. Word marks are computed lazily, when a
pair of lines is first painted with word diff on, and drawn as quads behind the text, so switching
word diff on and off reshapes nothing. The text has no syntax colours, by a design decision
([DES-0104](../decisions/design/0104-no-syntax-colours.md)).

**Bounded caches.** The body keeps four caches (`shape`, `blocks`, `words`, `inline`). After each
frame, each keeps at most twice the entries the frame used plus 64, so memory follows the rows in
view, not the size of the file.

**Large layouts off the main thread.** The split and inline layouts pair every block of the file
when they are built. Up to 40,000 lines and 2,000 hunks this happens on the main thread; above
either, the build runs on the background executor. The previous layout stays on screen until the
new one arrives, and the reading position is carried over. When a diff of 1 MiB or more is
replaced, its text is freed on the background executor.

**Write controls.** Stage, Discard and the hunk and line controls are drawn dimmed and built
without an id, a handler, a hover or a cursor, so they cannot react: 0.5.1 is read-only
([DES-0023](../decisions/design/0023-write-controls-drawn-disabled.md)).

## Uncommitted changes

The diff of a working file, in the "Uncommitted changes" view, goes another way. A repository's
`WorkTreePort` reads the index side through a short-lived `ObjectReader` of its own and the working
side from disk. It applies the line-ending conversion and filters Git would apply, then hands the
same diff engine both texts. That read runs on GPUI's background executor
([`graph/wip_diff.rs`](https://github.com/davidbejar/gitmedussa/blob/main/crates/gitmedussa/src/graph/wip_diff.rs)).
Working files are opened read-only and not followed through a link.

A file that a filter driver rewrites (its `filter` attribute names a driver with a clean or process
command; Git LFS, for example) cannot be compared exactly without
running that driver, and gitMedussa never runs it. Such a file is listed only when Git can see a
change without the filter: its size, mode or type changed, or it was deleted. Its diff is a
`UsesFilter` panel, not lines. The details are in
[`work_tree/`](https://github.com/davidbejar/gitmedussa/tree/main/crates/gitmedussa-core/src/work_tree)
and in the [threat model](../security/threat-model.md).

## Measured

From the official 0.5.1 benchmark on the reference machine (diff measurements, recorded, not
gated; the 100,000-commit synthetic repository with two commits of large files on top; medians of
5 runs, except the ordinary commit, a median of 50):

| Figure | Median |
|---|---|
| Selection to the changed-file list, ordinary commit, from Git | 14.6 ms |
| Selection to the changed-file list, the fixture commit, from the worker's cache | 2.1 ms |
| File click to first painted rows, typical file (about 300 lines) | 31.3 ms |
| File click to first painted rows, file at the limit (20,000 lines, both sides) | 43.2 ms |
| "Load anyway" to first painted rows, 200,000 lines a side | 73.5 ms |

What a diff costs in memory, and why the footprint stays up after a diff closes, is on the
[Memory](memory.md) page.

## Limits and open questions

- **Two sources of line counts.** The file list's counts come from `git diff-tree --numstat`, the
  shown diff from the Rust engine. Whether the two can differ for one file was not examined for
  this page.
- **Encodings.** How the view shows UTF-16 text, a byte order mark or CRLF line endings was not
  examined for this page.
- **Equivalence with Git.** The engine uses the histogram algorithm, as `git diff --histogram`
  does. This page does not record a test that compares the two outputs.
- **Memory after a large diff** stays high on macOS; see the known issue on [Memory](memory.md).
- **Windows.** See the [overview's limits](overview.md#limits-and-open-questions) for what has been tried on Windows.