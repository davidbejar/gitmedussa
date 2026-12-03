# Architecture and technology decisions

Decisions agreed with the maintainer after the stack research
([docs/research/desktop-git-client-stack-options.md](../research/desktop-git-client-stack-options.md)).
Design decisions are in [docs/design/decisions.md](../design/decisions.md).

## Decided

| Topic | Decision | Date |
|---|---|---|
| Core language | Rust, for the core (Git access, commit graph, data). No garbage collector, the lowest memory floor of the options researched. | 2026-11-30 |
| Git engine | The `git` program does the Git work, as in GitHub Desktop, VS Code, Zed and GitKraken. Reads go through a long-lived `git` process (see "Git read path" below). | 2026-11-30 |
| Which Git | The Git already installed on the machine. gitMedussa bundles none; it checks the version at start-up and says clearly when Git is missing or too old. | 2026-11-30 |
| Platforms | macOS on Apple Silicon; Windows on x64 and ARM64. Intel Macs are not supported; a fork can add them. Linux is out of scope. | 2026-11-30 |
| Releases | Unsigned builds published on GitHub. Code signing and notarisation can be added later without changing the application. | 2026-11-30 |
| Accessibility | Screen-reader support is not a goal of the application. | 2026-11-30 |
| How the UI toolkit is chosen | By measurement: the same small throwaway probe is built in GPUI and in Slint and measured on a Mac and in a Windows 11 ARM virtual machine. Numbers from the virtual machine are indicative only. | 2026-11-30 |
| Probe pass marks (on the Mac, 100,000-commit data) | First drawn rows in under 300 ms warm and under 1 s cold. Under 100 MB of memory idle, and under 10% growth after five minutes of scrolling. 95% of scroll frames within one screen refresh and none over 33 ms. Drag onto a row and the right-click menu work on both systems. | 2026-11-30 |
| Probe decision rule | A candidate that misses a pass mark on the Mac drops out. If both pass, the maintainer chooses on look and feel, how the test-first behaviour went, and how well Claude worked with each toolkit. If both fail, work stops and Tauri or two native front ends are reconsidered. | 2026-11-30 |
| Probe code | Lives under `spikes/` in this repository. Kept as frozen reference only: it may be read, not copied into the product, and is not maintained. The product starts clean and test-first. | 2026-11-30, kept as reference 2026-12-03 |
| Testing in probes | Shared core code is test-driven as usual. Each probe has one interface behaviour written test-first (drag a row onto a row); the rest of the probe UI is untested throwaway code. This exception covers probes and spikes only. | 2026-11-30 |
| UI toolkit | GPUI. The maintainer is happy with how it runs, judged further measuring to be effort spent on edge cases of very large repositories that most people will not notice, and prefers how GPUI draws the commit graph: in the Slint probe the branch lines look stepped, on Windows and on the Mac. Read strictly, the probe decision rule said "both fail: stop and reconsider" (GPUI missed the two frame-timing marks, Slint missed start-up and idle memory). The maintainer set the frame-timing marks aside for GPUI after watching it scroll, judging them stricter than the goal needs. This is a maintainer decision that overrides the rule, not a clean pass. Numbers and caveats: [UI toolkit probe results](../research/ui-toolkit-probe-results.md). | 2026-12-02 |
| Git read path | One or a few long-lived `git` processes are kept open for reads (objects, diffs, blame input). Writes such as commit or push start `git` each time. No in-process Git library. Starting `git` costs about 9 ms on macOS, 34 ms on Windows x64 and 46 ms on Windows ARM64 (GitHub-hosted machines); an open process answers in about 0.05 ms. | 2026-12-03 |

## Open

- Roadmap and the content of the first iterations.
