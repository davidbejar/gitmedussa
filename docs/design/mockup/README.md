# Design mockup sources

These are the source files of the gitMedussa design mockup: one `.dc.html` file per screen and
`canvas.json`, the layout index. They are the record of the design agreed in the design round
(see [../decisions.md](../decisions.md)).

They are written for a design canvas tool and depend on its runtime, so they do not render when
opened directly from this repository or in a browser. The live, interactive canvas is a private
page kept by the maintainer.

| File | Screen | Status |
|---|---|---|
| `Main.dc.html` | Main window: tabs, toolbar, left panel, commit graph, right panel | Approved |
| `Logo-D.dc.html` | Logo, concept D with bold wordmark | Approved |
| `Logo-A.dc.html`, `Logo-B.dc.html`, `Logo-E.dc.html`, `Logo-F.dc.html` | Earlier logo concepts and wordmark alternatives | Not chosen, kept for the record |
| `Menus.dc.html` | Right-click and drag-and-drop menus | Awaiting review |
| `Diff.dc.html` | Diff view: unified, split, inline, word-level | Awaiting review |
| `History.dc.html` | File history and blame | Awaiting review |
| `MergeTool.dc.html` | Merge conflict tool | Awaiting review |
| `Rebase.dc.html` | Interactive rebase | Awaiting review |
| `Finder.dc.html` | Fuzzy finder and command palette | Awaiting review |

All repositories, people, commits and code shown in the mockup are fictional sample data. The
mockup is a design prototype and implies nothing about the technology gitMedussa will be built
with.
