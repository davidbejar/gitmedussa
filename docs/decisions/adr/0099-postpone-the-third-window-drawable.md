# ADR-0099: Measure the third window drawable later, and ask upstream first

| Field | Value |
|---|---|
| Status | Open (measure only in round 0.6.2) |
| Date | 2026-12-10 |
| Decided by | The maintainer |
| Area | Performance |
| Applies from | Postponed |

This record leaves GPUI's third window drawable on macOS as it is in the product for now: the evidence went to the GPUI project, the measurement was postponed twice, and round 0.6.2 measured it without a patch. The question is open.

## Context

The idle memory of a macOS window sits at one of two levels, about 78 and about 95 MB. The gap is one extra window drawable (an IOSurface) of 16,646,144 bytes, which GPUI holds after any scrolling; what decides whether a run reaches it is not established. With an idle gate at 100 MB at the time ([ADR-0029](0029-gate-each-iteration-on-three-speed-figures.md)), the high level made the gate noisy. The evidence is in [the research note](../../research/gpui-third-drawable.md). The maintainer raised the question upstream on 2026-12-10 (zed-industries/zed discussion 68093).

## Options considered

From the research note, "Options and costs":

1. Leave it. Cost: 16.6 MB, one fifth of the idle footprint, and a noisy memory gate.
2. Maximum two drawables always. Saves 16.6 MB in every state; risk of more waiting for a drawable under heavy frames; needs a GPUI change or a local fork.
3. Trim when idle. Saves the memory when idle; adds complexity and a possible stutter after idle. Not measured.
4. Make our own gate deterministic and report the problem upstream. Costs nothing upstream, saves no memory.
5. Shrink the layer to 1 x 1 while idle (the technique of `zed-industries/zed#67482`). Not measured.

When postponing, the maintainer named three options to reconsider: "1: measure only; 2: measure, then patch our GPUI pin if clean; 3: drop it".

## Decision

The answers in order. On 2026-12-09 (from [ADR-0094](0094-close-iteration-3-and-plan-a-fix-round.md)): first "Investigate now" (package I), then, because the investigation could not finish, "Move it out of iteration 3"; then "Iteration 4."

On 2026-12-10, "Decisions of 2026-12-10 (fix round after iteration 3): the third window drawable":

The two idle memory levels of a macOS window (about 78 and about 95 MB) differ by one window
drawable of 16,646,144 bytes; the evidence is in
[the research note](../../research/gpui-third-drawable.md). The maintainer decided, in the question
dialog:

- **1.** The buffers: "1 and 4, in the sense that we go with 1 but we also report to upstream and see if
  we get an answer before iteration 4 tackles this." Iteration 4 measures two drawing buffers
  properly; the evidence is prepared so that the maintainer can raise it with the GPUI project.
- **2.** The idle memory gate: "Decide with the buffer question in iteration 4".

Nothing is built for either. Both were owed to iteration 4; on 2026-12-10 the maintainer moved the
buffer question to iteration 5 and lifted the gate (see the decisions of iteration 4 below).

On 2026-12-10, at the interview for iteration 4:

- Package I, the third window drawing buffer, moves from iteration 4 to iteration 5: "Postpone it
  to iteration 5, hopefully by then there's something in the discussion, otherwise we reconsider
  between options 1, 2 and 3, or others" (1: measure only; 2: measure, then patch our GPUI pin if
  clean; 3: drop it). The upstream discussion (zed-industries/zed discussion 68093) had no reply on
  2026-12-10. The idle gate no longer waits for it.

On 2026-12-11, at the interview for iteration 5:

**Third window buffer.** Postponed again; it is not in this iteration. The chosen option was
"Postpone again, not in iteration 5": leave it out and look at the discussion again when the review
iterations are planned (the clause is from the option's text). The benchmark reports the
window-buffer (IOSurface) memory beside the footprint. The upstream discussion
(zed-industries/zed, discussion 68093) had no reply on 2026-12-11; see the
[research note](../../research/gpui-third-drawable.md).

On 2026-12-29, for round 0.6.2 ([ADR-0132](0132-round-0-6-2-moves-gpui-and-the-dependencies.md)).
The chosen option was "Yes, measure only": a probe after the pin move, with the results in the
[research note](../../research/gpui-third-drawable.md), no patch and no upstream post. The facts of
that day: GPUI had moved to zed-industries/gpui on 2026-12-09; `setMaximumDrawableCount(3)` is still
a literal, now in `crates/gpui_renderer_metal/src/metal_renderer.rs`; the upstream discussion
(zed-industries/zed, discussion 68093), posted in the zed repository one day after that move, had no
reply; gpui issue 13 (the same topic, two drawables) was closed on 2026-12-10 as "not planned in the
short term". The question stays open.

As measured on the new pin (2026-12-30), with no patch
([research note](../../research/gpui-third-drawable.md), "Probe of 2026-12-30"). With a repository
loaded, the window held three drawables (49.9 MB of IOSurface) in all 25 launches first read at
2 s or later and in 3 of 5 read from 0.3 s. The empty window held two in all but one launch. No
window went from three back to two, idle or covered. In GPUI's code at `8033604e`, handing a
drawable back drops the reference to it and nothing shrinks the layer. A bare Metal layer, without
GPUI, kept a third surface once it had one, and over 3 to 5 frames reached it more surely when a
drawable was taken ahead. That makes GPUI's new prefetch a possible cause, not a shown one. No redraw loop was
found in the product. Whether two drawables would be enough is not settled: it cannot be measured
without a change. The question stays open.

On 2026-12-30 the maintainer asked for a new upstream post: "lets continue, we need to relook at the
extra window buffer, open again a discussion in the right forum in github", and later "i assume all is
good so you post upstream". The text is at the end of the research note. Asked through the question dialog how to post it, after GPUI's
`CONTRIBUTING.md` rule against model-written replies was found, the maintainer chose "I post it myself". Whether to keep the third
drawable or limit it in the product was not decided and stays open. Later on 2026-12-30, to that question, the maintainer answered "1. is fine.": the drawable is accepted as it is for round 0.6.2. That is not a decision never to limit it; "we need to relook at the extra window buffer" and the upstream discussion still stand.

Where the quoted text says "above" or "below", it means the old decisions file. The [source map](source-map.md) shows where each of its sections went, and Related below links the records it points to.

## Consequences

- The idle gate no longer waits for it: it was lifted to 120 MB ([ADR-0100](0100-lift-the-gates-to-350-ms-and-120-mb.md)).
- From iteration 5 the benchmark reports the window-buffer (IOSurface) memory beside the footprint.
- An A/B of 2026-12-11 found the idle footprint bimodal on both the iteration 4 and the fix round builds (about 74 MB or about 90 to 94 MB), with the whole difference in IOSurface ([research note](../../research/gpui-third-drawable.md)).

## As built

Nothing is built. See [Memory](../../architecture/memory.md) and [the benchmark document](../../benchmarks/README.md), "The window buffers (recorded, not gated)".

## Related

- [ADR-0094](0094-close-iteration-3-and-plan-a-fix-round.md), [ADR-0100](0100-lift-the-gates-to-350-ms-and-120-mb.md), [ADR-0132](0132-round-0-6-2-moves-gpui-and-the-dependencies.md).

Moved from the old decisions file: Decisions of 2026-12-10: the third window drawable; related answers of 2026-12-09 and 2026-12-11. The [source map](source-map.md) lists where every part of that file went.
