# After iteration 5: code review and documentation

This page holds two short sections of the old roadmap: what was decided about the code review and documentation iterations that come after iteration 5, and the decision of 2026-12-13 to run the documentation push (this site) at version 0.5.1.

*Section names in this text, such as "Iteration 4" or "How an iteration runs", refer to other pages of the project documentation: find them through the [list of iterations](index.md), [how an iteration runs](../iteration-process.md) and the [source map](../roadmap-source-map.md).*


Decided 2026-12-13 by the maintainer: further feature iterations of milestone 1 come first, before
the code review and documentation iterations; the first is version 0.6.0
([ADR-0125](../../decisions/adr/0125-add-feature-iterations-to-milestone-1-before-its-reviews.md),
[ADR-0126](../../decisions/adr/0126-number-the-first-further-feature-iteration-0-6-0.md)). The
review and documentation iterations therefore do not come directly after iteration 5. The
[roadmap](../roadmap.md#what-comes-next) gives the order.

Decided 2026-12-06 by the maintainer: at the end of milestone 1 there will be one or more
iterations of code review and documentation, and milestone 1 cannot be called complete before
them. Their number and content are decided when iteration 5 is done, in an interview. Only after
them is milestone 1 complete. The maintainer then tries it on the Mac and in the Windows virtual
machine before milestone 2 is planned.

Decided 2026-12-08: one task of this iteration is a security pass. It decides the threat model
for reading a repository, which stays a proposal until then.

Decided 2026-12-08: this documentation work includes a list of known issues and limitations, from
the decisions of 2026-12-08 in the [architecture decisions](../../decisions/adr/source-map.md#decisions-of-2026-12-08-iteration-3):

- A branch or tag pointing at a stash's own commit draws that stash as an ordinary commit with its
  helper commits visible (item 12).
- An unusual stash record (a link, a FIFO, oversize, malformed) shows no stash rows, until fixed
  (item 13).
- A hand-edited or crafted stash record line can show a commit no branch reaches; it shows more,
  never hides (item 14, a threat model residual).
- Windows 8.3 short names of `.git` are misclassified as working files (item 19).
- Network volumes are refused by the watcher (item 21).
- A needless rescan when the repository was written about 100 ms before opening (item 23).
- On Windows a repository folder cannot be deleted while gitMedussa has it open (item 24).
- A Git process that cannot be killed is given up after 30 s and stays a zombie until exit on macOS
  (item 27).

## Documentation push (version 0.5.1, no new version)

Decided 2026-12-13 by the maintainer, in the nine decisions recorded in the
[architecture decisions](../../decisions/adr/source-map.md#decisions-of-2026-12-13-the-documentation-push) under "Decisions of 2026-12-13: the
documentation push". It is documentation only: a new README, a documentation site built with
MkDocs and published on GitHub Pages, and numbered decision records. It changes no behaviour of
the application and no version: the product stays at 0.5.1. It changes documents only; the application
and its version stay as they are. It reaches main through one pull request from the branch `docs/documentation-push`.
How the site is built and published: [documentation-site.md](../../development/documentation-site.md).

