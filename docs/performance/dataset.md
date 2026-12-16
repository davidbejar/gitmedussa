# The test repository

The 100,000-commit repository every gitMedussa benchmark runs on: how it is made, what it looks
like, its variants, why it is generated and what it cannot tell you. It is for a reader who wants
to judge whether the figures on [Results](results.md) would hold on a repository of their own.

## What it is

A real Git repository, written by a small program in this repository
(`crates/gitmedussa-testrepo`) through `git fast-import`, so 100,000 commits take seconds, not
hours. It is deterministic: the same options and seed (seed 1) give the same commit ids. The
benchmark script makes it once (about 40 s, about 140 MB on disk), keeps it in a cache folder
outside the repository, and reuses it after checking that its head commit and its commit-graph file
are the expected ones. The head commit of the current data set is
`55829ba2fe8ab1660d5a83b4fd5bb29541ba82ba`.

The name written into every result is `synthetic-100k`; the gates read only results with that name
and exactly 100,000 commits.

## Its shape

The first two columns are what the generator and its tests pin; the counts marked "counted" were
read from the cached data set itself with plain `git` commands on 2026-12-13.

| What | Value | Source |
|---|---|---|
| Commits | 100,000 | generator default; counted with `git rev-list --all --count` |
| Merge commits | 12,153, of which 526 have three or more parents ("octopus" merges) | generator test; counted (87,846 commits have one parent, 11,627 two, 358 three, 168 four, and one root) |
| Commits on the first-parent line of `main` | 20,509 | counted |
| Local branches | 400, including `main`; 150 of them are not merged into `main` | generator default; counted |
| Remote-tracking branches | 175, all under `origin` | counted |
| Tags | 40: 20 lightweight and 20 annotated (names `v2.0.0` and up) | generator default; counted |
| People | 34 distinct author and committer identities (33 distinct names), invented, with addresses on `example.*` domains | counted |
| Dates | from 2020-03-01 to 2024-05-08 | counted |
| Files in the latest tree | 10: nine one-line text files (`notes/n0.txt` to `notes/n8.txt`) and one long file | counted |
| Commit-graph file | present | checked by the script before every run |
| Size on disk | about 136 MB (`.git`, of which the pack is 127 MiB) | counted |

How the history is built: a trunk (`main`) and short-lived topic branches. Each step opens a topic,
adds a commit to the trunk, or adds a commit to one of up to 24 open topics, chosen at random, so
commit dates interleave across branches. A finished topic is merged into the trunk, alone or
together with one to three other open topics in an octopus merge, or abandoned. Some topics are
still open when the commit budget runs out, which is why 150 local branches are unmerged. About one
commit in twenty has a committer other than its author, and about one in forty carries a clock that
is badly behind, so dates are not strictly in order. Authors are drawn so that the first people of the list write most of the commits. About
one commit message in eight has a body, and one in eight subjects carries a pull-request number.
Some author names have non-ASCII characters. Commits with one parent change one of the small files;
a merge keeps the tree of its first parent. The remote's `main` is a few commits behind the local
one, and about a third of the live branches also exist on the remote.

### The long file, for blame

Until iteration 5 the data set had only the nine one-line files, so it could not exercise blame.
The generator now also writes one long text file, `src/graph/layout.rs`: 4,985 lines at the head,
created in the root commit and changed by 2,040 of the 100,000 commits (every change replaces,
inserts or deletes lines in one to three places), spread over the whole history and over all 34
identities. At the first change at or after three tenths of the history the file is moved from
`src/core/graph_layout.rs`, with a small edit in the same commit, so `git log --follow` finds the
rename (similarity 99 %). The file's changes ride on commits the history already makes, so the
graph, the refs and every author, date and message are what they were before; only the trees, and
so the commit ids, differ. The head changed from `8542cb6c07617ff2992d57d6dcbdb2ea58f98612` to
the one above. The file is used by the history and blame measurements (see
[Method](method.md)).

## The variants

Each variant is made from the same generator, so its main history is the same.

| Name | Commits | What is added | Used for | Gated? |
|---|---|---|---|---|
| `synthetic-100k` | 100,000 | nothing: the plain data set above | the three gates, frame times, search, tabs, history and blame, hide and solo, automatic refresh | yes |
| `synthetic-100k-diff` | 100,002 | two commits on top of `main`, dated far in the future so they are the first rows. The first adds three files in `bench-diff/`; the second changes about one line in fifty of each | the diff measurements | no |
| `synthetic-100k-refs` | 100,006 as the product shows them: 100,000 plus the 5 stashes, each shown as a row, plus one commit that only a stash reaches (the abandoned experiment) | 500 local branches (most in folders, some two deep, with `release/N.M` names), a remote `origin` with 500 remote-tracking branches (400 are the upstream of a local branch, at varied distances), a second remote with 6 branches, 500 tags (annotated and lightweight), 5 stashes, a clean work tree | the refs-heavy case: left panel, ahead and behind counts | no, recorded only |

The three diff fixtures, with their sizes counted from the cached data set:

| File | Lines on each side | Size | Why |
|---|---|---|---|
| `bench-diff/typical.rs` | 300 | 13,830 bytes | a typical file |
| `bench-diff/near-limit.rs` | 10,000 | 528,670 bytes | 20,000 lines together: exactly the diff view's limit, which is not over it |
| `bench-diff/forced.rs` | 200,000 | 10,706,670 bytes | far over the limit: the diff is refused until "Load anyway" |

The diff data set has its own head, `3d20570baf984c2e7767fbf71ed72fad22734273` (it was
`ce40372fb268ab1410f8afe2cd4542285325c1af` before the long file existed). The fixtures are opt-in in
the generator, and a test pins that the plain data set, its head and every other repository the
generator makes do not change when they are off. The refs variant is made by `tools/bench/add-refs.py`
after the generator has run, deterministically; it refuses any folder that is not a fresh plain data
set.

## Why synthetic

- **Repeatable.** The same head commit every time. Two runs, or two machines, measure the same
  repository, so a difference is not a difference of data.
- **Shareable and private.** A real project's history is not ours to publish. Everything in the data
  set is invented: names, wording and addresses on `example.*` domains, so nothing private can leak
  into a result.
- **At the scale that matters.** The project's target is roughly 100,000 commits and hundreds of
  branches. Finding a real repository of exactly that shape, on demand, is not practical.
- **Controllable.** Fixtures can put a file just under or far over the diff limit, or a branch on
  every kind of upstream distance, on purpose.

## What it does not represent

Read the figures with these limits in mind.

- **Tiny work tree.** The latest tree has ten files. Anything that scales with the number or size of
  files in a work tree (status of a big checkout, large-tree diffs, a long untracked-files scan) is
  not exercised here.
- **Uniform content.** Notes files are one line; the long file's lines and the diff fixtures' lines
  are all alike, and one line in fifty changes. Real files differ in line length and in how changes
  cluster, which changes diff and blame cost.
- **An easy blame.** The synthetic file is 4,985 lines and blames in about 1.2 s. A real file measured
  earlier on another repository, with 13,462 lines and 2,815 commits, took 3.1 s plain and 13.7 s
  with copy detection (from the roadmap; the raw data is not in the repository, so the comparison
  is the roadmap's, not this site's). The benchmark measures plain blame only; moved and copied
  line detection are much slower in Git and are not measured.
- **A graph with the generator's habits.** Topics live for a bounded time, at most 24 at once, and are
  merged or abandoned. Real histories have long-lived branches, rebases, release branches and merges
  across them in patterns this generator does not produce.
- **No odd content.** No binary files, no submodules, no large-file storage, no `.mailmap`, no
  shallow or partial clones, no network drive, no repository with unusual configuration.
- **Commit-graph present.** Without it, a 100,000-commit history took 567 ms to show first rows
  against 92 ms with it (one package's measurement in the iteration 2 fix round, on generated repositories with 50
  branches, medians of 5; the raw data was not kept). A real repository may have no commit-graph
  file; the application shows a hint when one is missing and at least 10,000 commits have loaded.
- **A plain data set with no upstreams.** No local branch has an upstream, so the ahead and behind
  time reads "not applicable" on it; only the refs variant measures it.
- **Local, warm, one machine.** The repository sits on the Mac's own disk and the files are in the
  system's cache after the warm-up launch. A cold start, a network drive and any Windows machine are
  not measured.

Next: the figures themselves, on [Results](results.md).
