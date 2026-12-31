# Shaders: compiled at run time or ahead of time

This page records one comparison made on 2026-12-31 and the maintainer's decision. It answers question 9 of [the outcome of round 0.6.2](../project/iterations/round-0-6-2.md#round-062-outcome). It is not a gate run and not the recorded result of any version: the two runs are in the results index and in no gate table or chart.

## The question

On macOS the product builds GPUI with `runtime_shaders`, so the Metal shaders are compiled when the application runs and the build needs no `metal` compiler. The new GPUI can instead take shaders compiled ahead of time. Round 0.6.2 left open whether to keep the feature or change. After installing Xcode 27.3 and the Metal Toolchain, the maintainer asked for a comparison both ways, with the benchmark: start-up, idle memory and file size. The maintainer's words on 2026-12-31: "the computer will be available for a couple of hours, please run the shaders tasks".

## Method

- Two builds of 0.6.2.
  - **Run time (as released):** `main` at `99a1b98671fab742b2c2c21d424ae65d5c8c81df`.
  - **Ahead of time:** commit `6993b3468e7f384df2ad1771f9da870f9d788944` on the local branch `shaders/aot-compare`, which was never pushed. It deletes two lines of the macOS section of `crates/gitmedussa/Cargo.toml`, the comment and `gpui_platform = { workspace = true, features = ["runtime_shaders"] }`, so that GPUI's build script compiles the shaders with the local `metal` compiler. `Cargo.lock` did not change, nothing was downloaded and `GPUI_SHADERS_DIR` was unset. The digest of the local shader inputs starts `a7e56f169486`, the same as the name of upstream's prebuilt set.
- **The builds differ as intended:** the compiled `shaders.metallib` (162,061 bytes) is byte for byte inside the ahead-of-time program and not inside the other; the shader source is inside the run-time program and not inside the other.
- One official run of each, `tools/bench/bench-mac.sh --label <label> --attempt 1 --no-index`, one after the other, on mains power, on the maintainer's Mac (MacBook Pro, M1 Pro). The main agent ran them and started nothing else beside them.
- The load average at the start (1, 5 and 15 minutes) was 3.17, 11.89 and 10.49 for the run-time run, and 2.39, 3.18 and 4.32 for the ahead-of-time run.

Summaries: [shaders-runtime](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/shaders-runtime/attempt-1-20261231T141935Z/summary.md), [shaders-aot](https://github.com/davidbejar/gitmedussa/blob/main/docs/benchmarks/shaders-aot/attempt-1-20261231T144909Z/summary.md).

## Results

All gates passed in both runs.

| Figure | Run time | Ahead of time |
|---|---|---|
| Empty window to first frame, from `main`, median of 10 (ms) | 162.5 | 164.7 |
| First rows drawn, warm start, median of 10 (ms) | 194 | 198 |
| First rows drawn, warm start, worst of 10 (ms) | 209 | 236 |
| First rows with three restored tabs, median of 10 (ms) | 191.5 | 189.6 |
| Idle memory, empty window, median of 3 (MB) | 60.0 | 60.0 |
| Idle memory, 100,000-commit repository, median of 3 (MB) | 93.2 | 93.2 |
| Idle memory, 100,000-commit repository, worst of 3 (MB) | 93.4 | 93.3 |
| Idle memory, three tabs, median of 3 (MB) | 119.8 | 121.4 |
| Memory growth after five minutes of scrolling | 3.8 % | -1.8 % |
| Scroll frames, p95, median of 5 launches of 90 s (ms) | 9.0 | 9.1 |
| Scroll frames, p99, median of 5 launches of 90 s (ms) | 11.3 | 12.0 |
| Scroll frames, p95, one launch of 300 s (ms) | 8.8 | 8.8 |
| Scroll frames, p99, one launch of 300 s (ms) | 10.8 | 10.6 |
| Program file, release build (bytes) | 6,667,072 | 6,749,760 |

- One of the three idle runs with the repository in the run-time build held two window drawables, not three, and read 76.6 MB. The other five such runs held three ([Idle memory is bimodal](README.md#idle-memory-is-bimodal)).
- The program file built ahead of time is 82,688 bytes larger (1.24 %). The release profile strips symbols.

**The main agent's reading:** the differences are small and go both ways, and one run of each cannot tell the two builds apart.

## Limits

- **Only warm starts are measured.** The benchmark discards a warm-up launch. macOS appears to cache shaders compiled at run time: files under the user cache's `com.apple.metal` folder changed around the launches, and which process wrote them was not confirmed. **A cold first launch, after an install or an update, was not measured.**
- One run of each build. The worst first-rows launch has varied from run to run by nearly 10 % before.
- Whether the CI image `xcode-27` has the `metal` compiler is not verified; on the maintainer's Mac it came as a separate download. Tests and clippy would need it too.
- Neither run is taken as the previous result of a later benchmark: `tools/bench/analyze.py` skips the runs of a comparison of two builds (changed on 2026-12-31). The summary of each of these two runs compares itself with the 0.6.2 run.

## Decision

Asked "Keep runtime shaders and close the open point, or measure the cold start first?", the maintainer answered on 2026-12-31: "1. keep runtime shaders and close open point. I don't see it worth."

So `runtime_shaders` stays, the open point is closed, the cold start is not measured, and the branch `shaders/aot-compare` is not merged.
