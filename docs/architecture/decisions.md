# Architecture and technology decisions

Decisions agreed with the maintainer after the stack research
([docs/research/desktop-git-client-stack-options.md](../research/desktop-git-client-stack-options.md)).
Design decisions are in [docs/design/decisions.md](../design/decisions.md).

## Decided

| Topic | Decision | Date |
|---|---|---|
| Core language | Rust, for the core (Git access, commit graph, data). No garbage collector, the lowest memory floor of the options researched. | 2026-11-30 |
| Git engine | The `git` program does the Git work, as in GitHub Desktop, VS Code, Zed and GitKraken. Whether reads use it too or an in-process library is decided after measuring the cost of starting `git` on Windows. | 2026-11-30 |
| Which Git | The Git already installed on the machine. gitMedussa bundles none; it checks the version at start-up and says clearly when Git is missing or too old. | 2026-11-30 |
| Platforms | macOS on Apple Silicon; Windows on x64 and ARM64. Intel Macs are not supported; a fork can add them. Linux is out of scope. | 2026-11-30 |
| Releases | Unsigned builds published on GitHub. Code signing and notarisation can be added later without changing the application. | 2026-11-30 |
| Accessibility | Screen-reader support is not a goal of the application. | 2026-11-30 |
| How the UI toolkit is chosen | By measurement: the same small throwaway probe is built in GPUI and in Slint and measured on a Mac and in a Windows 11 ARM virtual machine. Numbers from the virtual machine are indicative only. | 2026-11-30 |
| Probe pass marks (on the Mac, 100,000-commit data) | First drawn rows in under 300 ms warm and under 1 s cold. Under 100 MB of memory idle, and under 10% growth after five minutes of scrolling. 95% of scroll frames within one screen refresh and none over 33 ms. Drag onto a row and the right-click menu work on both systems. | 2026-11-30 |
| Probe decision rule | A candidate that misses a pass mark on the Mac drops out. If both pass, the maintainer chooses on look and feel, how the test-first behaviour went, and how well Claude worked with each toolkit. If both fail, work stops and Tauri or two native front ends are reconsidered. | 2026-11-30 |
| Probe code | Lives under `spikes/` in this repository and is removed or kept as history once the toolkit is chosen. | 2026-11-30 |
| Testing in probes | Shared core code is test-driven as usual. Each probe has one interface behaviour written test-first (drag a row onto a row); the rest of the probe UI is untested throwaway code. This exception covers probes and spikes only. | 2026-11-30 |

## Open

- UI toolkit: GPUI or Slint, after the probes.
- Read path of the Git engine: the `git` program or an in-process library.
- Roadmap and the content of the first iterations.
