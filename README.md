# gitMedussa

A light, fast and beautiful Git client for Windows and macOS, built around a visual commit graph.

> **Status: design phase.** There is no application code yet. The project is currently agreeing
> its features, look and feel; architecture and technology choices come after that.

## Why

Visual Git clients make team history readable: who committed what, on which branch, and when.
The ones with the best interfaces tend to be heavy and slow. gitMedussa aims to keep the beautiful
interface and drop the weight.

Priorities, in order:

1. **Efficiency and speed.** Very low memory use, instant start, smooth interaction on large
   repositories (around 100,000 commits and hundreds of branches).
2. **A beautiful interface.** Look and feel is a core feature.
3. **One codebase for Windows and macOS.**

## Planned features

- A commit graph across many branches, with author avatars and coloured branch lanes
- Right-click actions on commits and branches: cherry-pick, revert, reset, create branch or tag
- Drag one branch onto another to merge, rebase or fast-forward
- Staging by file, hunk or line
- Diff views (unified, split, inline) with word-level highlighting
- File history and blame: when was this introduced, and by whom
- Stashes, a merge conflict tool, interactive rebase, undo and redo
- Repository tabs, a fuzzy finder and commit search
- Pure Git: works with any remote using your existing credentials, with no account or sign-in

The roadmap and the content of the first releases are not decided yet.

## Inspiration

gitMedussa is inspired by the early, free versions of GitKraken (2016 to 2017). The research
behind that is in
[docs/research/early-gitkraken-features-and-design.md](docs/research/early-gitkraken-features-and-design.md).

gitMedussa is an independent project. It is not affiliated with or endorsed by GitKraken or its
makers, and uses none of their code or assets.

## How this project is built

This repository is also a showcase of agentic coding with Claude Code. The working method (the
maintainer is interviewed before each increment, subagents do the work, test-driven development,
every change through a pull request) is described in [CLAUDE.md](CLAUDE.md).

## Licence

[GPL-3.0](LICENSE)
