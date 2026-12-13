# Spikes

This folder holds throwaway probes built in late November and early December 2026 to choose the UI
toolkit between GPUI and Slint. The outcome: GPUI was chosen on 2026-12-02. See
[ADR-0022](../docs/decisions/adr/0022-use-gpui-for-the-interface.md) for the decision and
[docs/research/ui-toolkit-probe-results.md](../docs/research/ui-toolkit-probe-results.md) for the
numbers and their limits.

The folder is now frozen reference. It is not product code and is not maintained. `spikes/` is frozen
after the component trial (`trial-gpui-component`), the last probe. Read it as worked
examples; do not copy it into the product, which starts clean and test-first.

| Folder | What it is |
|---|---|
| `smoke-gpui`, `smoke-slint` | The first, smallest programs: a window with text in each toolkit, to find build problems early. |
| `probe-core` | Shared Rust code for the probes: generates a synthetic 100,000-commit repository, lays out the commit graph and loads it for both probes. |
| `probe-gpui`, `probe-slint` | The same commit-graph screen built in each toolkit. Each has a `NOTES.md` with the build log, numbers and friction. |
| `git-cost` | Measures what starting `git` costs, against asking an open `git` process. |
| `measure` | The measurement harness and the committed raw results. |
| `trial-gpui-component` | The component-library trial: a small window built with `gpui-component` (GPUI Kit) from crates.io, an empty-window baseline, the cost measured against it, and `NOTES.md` with the findings. |
| `tools` | A helper script that lists the DLL imports of a Windows executable. |

The two probes are compared with the harness in [measure/](measure/README.md): protocol, definitions,
scripts for macOS and Windows, the analysis and the hands-on checklist.
