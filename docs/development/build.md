# Building gitMedussa

How to build, run and check gitMedussa from source, for someone who wants to change it or just try the code. It lists what you need on macOS and Windows, the commands, the layout of the workspace and the small programs (examples) that ship with the code.

## What you need

| You need | Why | Where it is decided |
|---|---|---|
| The Rust toolchain **1.100.1** (stable) with `rustfmt` and `clippy` | The version CI builds and tests with. The repository has no `rust-toolchain` file on purpose: the pin lives in the `RUST_TOOLCHAIN` variable of `.github/workflows/ci.yml` (and `package.yml`), because such a file would also apply to the frozen crates under `spikes/`. | `.github/workflows/ci.yml` |
| Git 2.31.0 or newer on the machine | gitMedussa does not bring Git: it runs the `git` it finds, and refuses a version below 2.31.0. The tests also run real `git`. | [Architecture decisions](../decisions/adr/0089-require-git-2-31-0.md) |
| Python 3 | Only for the tooling tests (`tools/`) and the benchmark scripts. The application itself does not need it. | `tools/` |

A newer or older toolchain may build the project, but CI does not check it. `tools/ci-local.sh` prints the toolchain it used and warns when it differs from the pin.

### macOS

- Apple Silicon (arm64). The release target is `aarch64-apple-darwin`; no Intel build is made.
- macOS 27.0 or later is the minimum of the installer (`MACOSX_DEPLOYMENT_TARGET` is 27.0 in the workflow). CI builds on the `xcode-27` runner image, which has macOS 27 and Xcode 27.
- A macOS development environment with Xcode (CI uses the Xcode 27 image). No Metal shader compiler is needed: the application compiles its shaders when it starts (`runtime_shaders`, set in `crates/gitmedussa/Cargo.toml`).
- Git: Apple's `/usr/bin/git` is a stand-in until the command line tools are installed. gitMedussa treats the stand-in as "Git not found".

### Windows

- The targets are `x86_64-pc-windows-msvc` (x64) and `aarch64-pc-windows-msvc` (ARM64), built with the MSVC toolchain. Both link the C runtime statically (`.cargo/config.toml`, `+crt-static`), so the program needs no Visual C++ redistributable; CI checks the imports of the finished executable with `spikes/tools/check_imports.py`.
- `crates/gitmedussa/build.rs` embeds the application icon and the version into `gitmedussa.exe` when the target is Windows. It does this with the `embed-resource` crate; the hosted Windows runners of CI have what it needs.
- Windows is built and tested by CI on `windows-latest` and `windows-11-arm`. This page cannot say more about setting up a developer machine on Windows than that: the repository holds no instructions for it, and nothing of 0.5.1 has been tried on Windows beyond CI.

## Get the code and the toolchain

The repository is public on GitHub. Install `rustup` (the Rust installer) first, then:

```sh
git clone https://github.com/davidbejar/gitmedussa.git
cd gitmedussa
rustup toolchain install 1.100.1 --profile minimal --component rustfmt,clippy
rustup default 1.100.1
```

The two `rustup` lines are the commands CI uses (without its `--target`, which is only for cross-builds). The first build fetches the pinned GPUI revision, and a few other pinned dependencies, from Zed's repository and other git repositories on GitHub over the network, so the first build needs a connection.

The only macOS and Xcode combination verified to work is the one CI uses: macOS 27 with Xcode 27 (the `xcode-27` runner image). The repository does not establish that any other combination works.

## Build and run

From the repository root:

```sh
cargo build --release       # the program lands in target/release/gitmedussa
cargo run --release -p gitmedussa         # or: cargo run --release -p gitmedussa -- <folder of a repository>
cargo run --release -p gitmedussa -- --version
cargo test --workspace      # headless: no window and no GPU are needed
```

- With no argument the application opens its welcome screen. With one folder path it opens that repository.
- `--version` prints the version and exits without a window. The application shows its version as "Version 0.5.1 (abc1234)": the version and the short commit of the build. The commit is baked in at build time by `crates/gitmedussa/build.rs`, from the `GITMEDUSSA_COMMIT` variable or from `git`.
- A debug build (`cargo run -p gitmedussa`) works but is not the speed the project measures. Use `--release` to judge speed or memory.
- The first build is long: the release profile uses whole-program optimisation (`lto = "fat"`, one code-generation unit per crate) on purpose, because speed outranks build time. The release build in CI with no cache takes 7 to 9 minutes per installer job on the hosted runners. The repository holds no build time for this product on a developer machine: the figures of 52 s and about 1.3 GB of peak memory in [parallel work](parallel-work.md#measurements) belong to a smaller GPUI program, not to this one.
- `Cargo.lock` is committed, and CI builds with `--locked`: a change that would alter the lock file has to commit the new lock file.

The release profile in the root `Cargo.toml` is: `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`. A panic therefore ends the process.

## What to run before you push

CI runs these on every pull request into `main`. Run the same on your machine first:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
tools/check-test-orphans.sh        # macOS and Linux
```

On a Mac, `tools/ci-local.sh` does all the macOS steps of CI in order, including the installer and its smoke test: see [local CI](local-ci.md). [Testing](testing.md) explains the tests.

## The workspace in brief

The root `Cargo.toml` is a Cargo workspace whose members are the folders under `crates/`. The `spikes/` folder is frozen reference code outside the workspace: you may read it, but nothing is copied from it into the product.

| Crate | What it is |
|---|---|
| `gitmedussa-core` | The library with no user-interface code: the Git engine (the only code that starts `git`), the commit loader and store, the graph layout, diffs, blame and file history, the file watcher, fuzzy matching and the settings file. |
| `gitmedussa` | The application: the GPUI window and every view, and the `gitmedussa` program. It depends on the core crate. |
| `gitmedussa-testrepo` | Not shipped. Writes real Git repositories with a deterministic history, including the 100,000-commit `synthetic-100k` repository of the benchmark. Other crates use it in their tests. |

[The guide to the code](https://github.com/davidbejar/gitmedussa/blob/main/crates/README.md) says in detail what is where, and the [architecture pages](../architecture/overview.md) explain how the parts work together. The user interface is built with GPUI, pinned to one commit of Zed's repository in the root `Cargo.toml`.

Two other folders matter to a builder: `packaging/` (the installer scripts, see [packaging](packaging.md)) and `tools/` (the benchmark scripts, the local CI script, the orphan check and the documentation checks).

## The examples

Small programs under `crates/*/examples/`. Run one with `cargo run --release -p <crate> --example <name> -- <arguments>`.

| Example | What it does |
|---|---|
| `gitmedussa-core`: `load-timing` | Times one load of a repository the way the window sees it: when the first batch of commits arrives and when the load finishes. |
| `gitmedussa-core`: `search-timing` | Times the commit search on a synthetic table of commits (100,000 by default) or on a repository. |
| `gitmedussa-core`: `diff-memory` | Measures the process memory after a very large diff is opened and closed, on macOS. |
| `gitmedussa-core`: `fake-git`, `fake-log-git` | Stand-in `git` programs that the tests use to cause failures real Git cannot (a Git that hangs, dies, floods stderr or is too old). Not for people. |
| `gitmedussa`: `history-stand-in-git` | A stand-in `git` for the file-history tests. Not for people. |

The speed benchmark itself is not an example: the released binary measures itself through its `--bench` modes, and `tools/bench/bench-mac.sh` runs it. See [Testing](testing.md#the-benchmark-in-brief).
