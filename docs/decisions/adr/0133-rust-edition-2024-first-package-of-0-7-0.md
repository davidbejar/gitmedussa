# ADR-0133: Move to Rust edition 2024 and its formatting as the first code package of 0.7.0

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2027-01-01 |
| Decided by | The maintainer |
| Area | Technology |
| Applies from | Iteration 7 (version 0.7.0) |

This record says when and how the workspace moves to Rust edition 2024.

## Context

The workspace is on Rust edition 2021 and GPUI on 2024. On 2026-12-30 the maintainer decided the move for version 0.7.0 ([ADR-0132](0132-round-0-6-2-moves-gpui-and-the-dependencies.md)).

## Options considered

The other options offered in the question dialog are not recorded here.

## Decision

The maintainer chose "Edition and its formatting, as the first package": the move is made before any feature branch, with the 2024 formatting in a commit of its own.

On which code counts as sensitive, the maintainer chose "Also the edition 2024 move": an Opus writer and an Opus reviewer.

## Consequences

Every later package of the iteration is cut from code already in edition 2024.

## As built

Package P1, built on 2027-01-01 on the branch `it7/p1-edition`, in three code commits: what the move needs and edition 2021 already accepts (`310660ec`), the edition itself (`293cdced`), and `cargo fmt --all` alone (`8f870874`, 365 files).

- **The edition** is set once, in the workspace's `Cargo.toml`. `spikes/` and `tools/watch-probe` are not part of the workspace and stay on 2021.
- **The toolchain** is unchanged: CI pins Rust 1.100.1, which is also the one on the maintainer's Mac. The dependency resolver stays at version 2 and `Cargo.lock` did not change.
- **Rewrites kept** from `cargo fix --edition`: `unsafe extern` on nine blocks of foreign functions, `unsafe` around the calls that change the process environment (seven tests, each alone in its executable), and `+ use<>` on two functions of the interface whose callers use the context again while they hold the result.
- **Rewrites not kept:** `+ use<>` on 19 other functions, which compile without it, and the older `expr_2021` form in a test's macro. The file view's field `gen`, a reserved word in 2024, is named `text_gen` instead of `r#gen`.
- **Order of drops.** From 2024, a temporary value in the condition of an `if let` or in the last expression of a block is dropped earlier. The compiler's lints named no `if let` and 17 last expressions (16 on macOS, one more in a Windows test). Because the `if let` lint misses some forms, the compiler's intermediate code (MIR) of every function was also compared between the two editions, with the same source, for macOS and for Windows x64. Apart from drops that only free memory, one function of the product drops in another order, `RealBackend::remotes` of the left panel: two handles of the same repository, one right after the other, which changes nothing. No lock, borrow, channel, process or file is let go at another moment. Only the normal path was compared, not the unwinding after a panic; release builds do not unwind (`panic = "abort"`). No code was changed for the order of drops. The independent review repeated the comparison with a tool of its own, which left out no type and also covered Windows on ARM64, and came to the same result.
- **Clippy.** From 2024 its lint `collapsible_if` asks for let chains (`if let .. && ..`), at 52 places on macOS. Rewriting them was not part of the move, so the lint is off for the workspace (`[workspace.lints.clippy]` in `Cargo.toml`, which the three crates now inherit; it holds nothing else). That also turns it off for two plain nested `if`s, which CI refused before; the code has none today. Whether the code adopts let chains is open. The ways found: rewrite the 52 places in a commit of their own and turn the lint on again; leave it off; allow it only at the 52 places; or tell Clippy, in a `clippy.toml`, that the oldest supported Rust is 1.87, from before let chains, which keeps the lint for plain nested `if`s but is not true of the code and needs another lint, `incompatible_msrv`, off.
- **Tests:** 4,883 passed and 26 ignored on macOS, before and after.

## Related

- [ADR-0132](0132-round-0-6-2-moves-gpui-and-the-dependencies.md)
- [Iteration 7](../../project/iterations/iteration-7.md)

Source: the maintainer's answers of 2027-01-01 in the question dialog, as the orchestrator relayed them.
