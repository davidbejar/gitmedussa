# Crates

gitMedussa is a Cargo workspace. The member crates live in this folder. The `spikes/` folder is
frozen reference code outside the workspace.

## What each crate is for

- `gitmedussa-core` is the library with no UI dependency. It will hold the Git engine and the
  commit graph. For now it holds the product identity: the display name `gitMedussa` and the
  version, taken from the package version.
- `gitmedussa` is the application. It builds the `gitmedussa` program with GPUI and depends on the
  core crate. For now it opens one window, with the native title bar, that shows the product name.
  Closing the last window quits the application on both systems.

## Build, test and run

Run these from the repository root. You need the Rust toolchain pinned in
`.github/workflows/ci.yml` (the `RUST_TOOLCHAIN` variable).

```sh
cargo build --release     # the program lands in target/release/gitmedussa
cargo test --workspace    # headless: no window and no GPU are needed
cargo run --release
```

Set `GITMEDUSSA_DEBUG=1` to make the application print `gitmedussa: first frame drawn` to the
error output when its first frame is drawn. GPUI only draws while the screen is unlocked.

CI also runs `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings`
on macOS (Apple Silicon), Windows x64 and Windows ARM64. The tip of every branch must pass them.

Tests are written first: a commit that adds a failing test comes before the commit that makes it
pass.
