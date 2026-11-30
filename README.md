<p align="center">
  <img src="docs/design/logo/gitmedussa-mark.svg" alt="gitMedussa logo: a green Medusa face with five coloured snakes rising like branch lanes" width="160">
</p>

<h1 align="center">gitMedussa</h1>

<p align="center">
  A light, fast and beautiful Git client for Windows and macOS, built around a visual commit graph.
</p>

> **Status: choosing the UI toolkit.** There is no application code yet. The design round is
> finished and the first technology decisions are made; two candidate UI toolkits are now being
> compared with small measured prototypes.

## Where the project stands

- **Research** on the early GitKraken interface: done.
- **Design** of the main window, menus, diff, file history and blame, merge tool, interactive
  rebase and fuzzy finder: approved. See the [design decisions](docs/design/decisions.md) and the
  [mockup sources](docs/design/mockup/README.md).
- **Technology**, decided so far: a core written in Rust; the Git already installed on the
  machine does the Git work, nothing is bundled; first releases are unsigned builds for Apple
  Silicon Macs and for Windows on x64 and ARM64. The research behind this is in
  [docs/research/desktop-git-client-stack-options.md](docs/research/desktop-git-client-stack-options.md).
- **UI toolkit**: not chosen yet. GPUI and Slint are being compared.
- **Roadmap**: follows the toolkit choice.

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

The interface is dark only. The roadmap and the content of the first releases are not decided yet.

## Inspiration

gitMedussa is inspired by the early, free versions of GitKraken (2016 to 2017). The research
behind that is in
[docs/research/early-gitkraken-features-and-design.md](docs/research/early-gitkraken-features-and-design.md).

The name and the logo follow the same idea: where GitKraken has a kraken, gitMedussa has a Medusa
whose snakes rise upward like the branch lanes of a commit graph. The artwork is in
[docs/design/logo](docs/design/logo/).

gitMedussa is an independent project. It is not affiliated with or endorsed by GitKraken or its
makers, and uses none of their code or assets.

## How this project is built

This repository is also a showcase of agentic coding with Claude Code. The working method (the
maintainer is interviewed before each increment, subagents do the work, test-driven development,
every change through a pull request) is described in [CLAUDE.md](CLAUDE.md).

## Licence

[GPL-3.0](LICENSE)
