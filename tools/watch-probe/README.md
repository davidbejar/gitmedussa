# watch-probe

Throwaway probe for the watcher comparison of iteration 3 (package 3). It is not product code and
is not a member of the product workspace: its own `[workspace]` table makes it a separate root with
its own `Cargo.lock`, so the product's dependency tree is untouched. The result is in
[docs/architecture/watcher-comparison.md](../../docs/architecture/watcher-comparison.md).

Each backend is a separate cargo feature, so each is a separate binary and nothing is hidden in
the baseline. The release profile is a copy of the product's.

```sh
cd tools/watch-probe
cargo build --release                              # baseline: watches nothing
cargo build --release --features notify-backend    # the notify crate (9.0.0)
cargo build --release --features native-backend    # FSEvents (macOS) or ReadDirectoryChangesW (Windows)
```

Build one backend at a time and copy each binary out of `target/release/watch-probe` under the
names `probe-baseline`, `probe-notify-backend` and `probe-native-backend` (the scripts expect them).

```sh
watch-probe watch DIR [--seconds N] [--latency-ms N]   # watch DIR recursively and stay idle
watch-probe linked DIR [--seconds N]                   # same binary, no watcher started
watch-probe burst DIR N                                # create and delete N files in DIR/burst
watch-probe selfcheck                                  # watch a temp folder, expect an event
```

The handlers only count events (`events`, `rescans`, `errors`), printed at the end.

Scripts (macOS only, they use `footprint`, `ps -M` and `/usr/bin/time -l`):

- `measure-idle.sh BINDIR REPO OUTDIR [SECONDS] [RUNS]`: starts every configuration RUNS times at
  once and samples footprint, resident size and threads early and late.
- `measure-burst.sh BINDIR REPO OUTDIR [FILES] [RUNS]`: all watchers on one throwaway repository,
  a separate process makes the burst. Never point it at the benchmark dataset.

The Windows self-check runs on the two Windows CI runners through
`.github/workflows/watch-probe.yml`, only when this folder changes.
