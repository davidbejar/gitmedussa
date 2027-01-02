# Local CI on the Mac

How to run, on your own Mac, the same checks that GitHub's automatic build runs on every pull request into `main`. It is for anyone who changes the code and wants to know a change will pass before pushing it. CI (continuous integration) is that automatic build: it formats, lints, builds and tests the code on macOS and Windows and builds the installers.

GitHub's hosted macOS jobs were often cancelled while they waited in the queue (decision of
2026-12-10). `tools/ci-local.sh` runs the same steps on this Mac, so a change can be checked
before a merge without waiting for a runner. It is a script, not a self-hosted runner.
The documentation site is checked by a separate workflow: see
[documentation-site.md](documentation-site.md).

## Run it

From the worktree to check:

```sh
tools/ci-local.sh                 # every step, in CI's order, stops at the first failure
tools/ci-local.sh --skip-smoke    # without the smoke test, which opens the app window
tools/ci-local.sh --only clippy   # one step
tools/ci-local.sh --list          # the steps and their commands
```

It prints a summary with each step's result and duration, and exits 0 when all passed, 1 when a
step failed (the message names it) and 2 when it did not start (bad option, no `cargo`, a
benchmark running).

Agents pass the build-slot wrapper of `parallel-work.md` through `GITMEDUSSA_BUILD_SLOT`, and
clippy, test and release then run through it. Without the variable the script runs cargo plainly.
It finds `cargo` in `/opt/homebrew/opt/rustup/bin` when it is not on `PATH`. It refuses to start
while `bench-mac.sh` is running, because a build would disturb the benchmark's timings.

## What it runs

| Step | Command (as in the workflow) | Workflow |
| --- | --- | --- |
| `fmt` | `cargo fmt --all --check` | ci.yml |
| `clippy` | `cargo clippy --workspace --all-targets --locked --target aarch64-apple-darwin -- -D warnings` | ci.yml |
| `test` | `cargo test --workspace --locked --target aarch64-apple-darwin` | ci.yml |
| `orphans` | `tools/check-test-orphans.sh` | ci.yml |
| `release` | `cargo build --release --locked --target aarch64-apple-darwin` | ci.yml, package.yml |
| `bench-tools` | `python3 -m unittest discover -s tools/bench -p 'test_*.py'` | ci.yml (an Ubuntu job) |
| `notices` | `notices.py` into `target/notices/`: the third-party notices file | package.yml |
| `package` | `build-dmg.sh` into `out/` (an ignored folder), with that file | package.yml |
| `smoke` | `smoke-test.sh` on that dmg: starts the app for 6 seconds | package.yml |

The smoke step is stricter than CI: CI only notes a missing `first frame presented` (a hosted
runner may have no display), the script fails then, because a Mac has one. GPUI draws no frame
while the screen is locked, so unlock the Mac first or use `--skip-smoke`.

The `orphans` step looks for fake git programs left by any test run on the machine, so it fails
falsely while another test run (another worktree, an agent) is going on. Run it again when the
machine is quiet.

## What it does not cover

- The Windows jobs (x64 and ARM64), and the Windows installer and its smoke test. Only CI builds
  those.
- The Dependencies workflow (`deny.yml`). After a dependency change run `cargo deny --locked check`
  and `python3 packaging/notices/notices.py --check` by hand.
- GitHub services: installing the toolchain, the cargo cache, the artifact upload, and the
  package workflow's gate job. The toolchain is the one `cargo` finds, not CI's pin; the script
  prints the toolchain it used and warns when it differs from the pin. `CARGO_INCREMENTAL` is left
  alone, so the local build cache stays warm.

## Keeping it in step with CI

The commands live as `CMD_<step>` lines at the top of the script. `tools/test_ci_local.py`
compares them with the `run:` lines of `ci.yml` and `package.yml` and fails when they differ. Run
it, with the other tests of the script (fake cargo, no build), with:

```sh
python3 -m unittest discover -s tools -p 'test_ci_local.py'
```

CI runs this test too (the `bench-tools` job of `ci.yml`), and the drift check fails when a macOS
job gains any `cargo`, `tools/`, `python3` or `sh` command the script lacks.

When you change a command in a workflow, change the same `CMD_` line.
