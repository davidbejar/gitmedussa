# Decision record template

Copy this page to start a new decision record. It shows the sections every record has and what goes in each. For anyone who records a decision of the project.

Copy the block below into a new file `docs/decisions/adr/NNNN-short-kebab-title.md`, where `NNNN` is the next free number, and add the record to the index and to the nav in `mkdocs.yml`. Design decisions use the same form in `docs/decisions/design/`, with ids `DES-NNNN`.

```markdown
# ADR-NNNN: A title that states the decision

| Field | Value |
|---|---|
| Status | Accepted / Amended by ADR-NNNN / Superseded by ADR-NNNN / Working choice, not confirmed / Open |
| Date | YYYY-MM-DD |
| Decided by | The maintainer (or: working choice of the orchestrator, not yet confirmed) |
| Area | Architecture / Technology / Performance / Testing / Release / Security / Process / Documentation |
| Applies from | A version or an iteration |

One or two sentences: what this record decides, for whom it matters.

## Context

The problem and the forces at play, for a reader who knows nothing of the project.
Figures, dates and names exactly as measured or recorded.

## Options considered

Each option with what spoke for it and against it, as far as the record or the research shows.
If no alternatives were recorded, write: "The record names no alternatives."

## Decision

The decision in the maintainer's words where they exist, quoted exactly.

## Consequences

What the decision makes easy, what it costs, what it rules out, and measured effects.

## As built

What the code does today, with links to the source files and to the architecture page that
explains it. Long implementation notes go to a page under docs/architecture/notes/.

## Related

Records this one replaces, amends or depends on, and the roadmap iteration.
```

## Rules for the content

- Write only what the sources show: the maintainer's answers, the roadmap, the research documents, `CLAUDE.md`, the commit history and the code. Where the reasoning was not recorded, say so in one sentence.
- Only the maintainer decides. A working choice of the orchestrator or of a package author is recorded with the status "Working choice, not confirmed" and "Decided by: working choice ..., not yet confirmed", never as Accepted. A question nobody has answered is Open.
- A record is not edited to change its decision. A new decision gets a new record, and the old record's status becomes "Superseded by ADR-NNNN" or "Amended by ADR-NNNN".
