#!/bin/bash
# gitMedussa product benchmark on macOS: the one script the main agent runs at the end of an iteration.
#
#   tools/bench/bench-mac.sh --label <iteration-name> [--attempt <n>] [options]
#
#   --label NAME       Required. The iteration, for example iteration-0 (letters, digits, . _ -).
#   --attempt N        Which attempt at the gates this is: 1, 2 or 3 (default 1; at most three per
#                      iteration). It is recorded in machine.json and in the summary.
#   --quick            Testing the script itself: 2 start-ups, 1 idle run of 8 s and, with the dataset,
#                      2 first-rows launches, 1 idle run on the dataset, a 20 s scroll and 2 scroll-frames
#                      launches of 20 s. Not a result.
#   --wait             Wait until the run conditions hold instead of refusing (for unattended use).
#   --wait-limit MIN   With --wait: give up after MIN minutes (default 60). Exit code 11.
#   --force            Run although a condition is not met. Recorded in the results; the run is then
#                      not official.
#   --dataset-dir DIR  Where the synthetic-100k dataset is kept (default: a cache folder outside the
#                      repository, `tools/bench/prepare-dataset.sh --print-default-dir`). It is made
#                      once (about 40 s, 140 MB) and reused while its head is the known one.
#   --dataset NAME     The dataset the repository runs use: synthetic-100k (default, the gated one) or
#                      synthetic-100k-refs (the same history with 500 branches, 500 tags, two remotes
#                      and 5 stashes; its figures are recorded, never gated, and the diff run is left
#                      out). Use another --label for it, for example iteration-3-refs.
#   --recorded-only    Run only the build, the run conditions, machine.json and the three recorded speed
#                      measurements below, on the dataset: no gate launch, no start-up, no diff. For adding
#                      the measurements to an iteration whose gate run exists. Its summary holds recorded
#                      measurements only and no gate figures: no verdict, not a gate attempt, and its index
#                      line says "recorded only". Use a label of its own. Needs a dataset.
#   --no-dataset       Do not prepare the datasets (the runs use none; the diff run needs the diff dataset
#                      and is left out too).
#   --prepare-dataset-only
#                      Prepare the dataset and exit; nothing is measured, no conditions are checked.
#   --out-root DIR     Where results go (default docs/benchmarks in this repository).
#   --no-index         Do not update the results index in the README of the output root.
#   -h, --help         This text.
#
# Run conditions (docs/benchmarks/README.md): on mains power, screen unlocked, no cargo or rustc
# running. The machine and the display are kept awake with caffeinate for the whole run.
#
# Exit codes: 0 done; 1 something failed; 2 bad usage; 10 conditions not met (refused);
#             11 gave up waiting for the conditions; 12 a result file holds personal data;
#             130 interrupted.
#
# What it does: builds the release binary with --locked, builds and generates the dataset (or reuses
# the cached one) and checks it has a commit-graph file, records the machine, then runs one
# discarded warm-up start-up, 10 warm start-up launches and 3 idle launches (memory sampled with
# /usr/bin/footprint at 25 s); then, on the dataset, one discarded warm-up first-rows launch, 10
# first-rows launches, 3 idle launches on the repository (sampled at 25 s), one 300 s scroll
# (memory sampled at 15 s and at 285 s after launch; it alone decides the memory growth gate) and five
# `scroll-frames` launches of 90 s (no memory sample); and runs analyze.py on the results folder.
# A whole pass took about 21 minutes in iteration 6, from start to end with the build and the recorded launches
# (machine.json of that run); the five 90 s launches add about 8 (5 x about 93 s of wall time and a 3 s pause each),
# so about 29 minutes. The estimate is not yet timed with them.
#
# The `scroll-frames` launches (fix round 0.6.1, ADR-0131) are the product's `scroll` scenario run five times
# for 90 s, planned under their own name and under `recorded_plan` in machine.json, never under `plan`: they
# give the frame timing, whose figures analyze.py reports as the median of the five launches with the lowest
# and the highest beside it, and they are not gated and change no gate, verdict or exit code (a launch that
# fails is discarded and tried again like every launch, up to three times; one that ran and is then left out by the
# analysis, for a window problem or a stall, is not run again, and the report says "median of n of 5"). The growth gate counts the launches planned as
# `scroll` only, and a 90 s launch has no sample at 285 s. A --recorded-only run makes none of them. --quick
# makes two of 20 s so that the plumbing can be tried; they are not a result.
#
# After the gate runs, with a dataset, three speed measurements are RECORDED and NEVER GATED (their
# launches are planned under `recorded_plan` in machine.json, and nothing in them changes a gate, the
# verdict or the exit code; a failed one is only discarded): `ahead-behind` (the time to the ahead and
# behind counts after the open), `idle-cpu` (the product's processor time over an idle stretch with the
# repository open and the watcher on, read twice from outside with `ps`) and `change-to-view` (the time
# from a file made in the work tree to the view showing it). The change is made only in a throwaway
# copy of the dataset, made for the launch in the temporary folder and deleted after, never in the
# cached folders; the helper tools/bench/bench_helpers.py makes the copy, reads `ps` and makes the change.
#
# From iteration 4 three more figures are recorded the same way (recorded, not gated), after the ones above:
# `search` (the time from a query being set to the search having caught up with every loaded commit,
# for one common word and one that matches nothing, in the real window) and `idle-tabs` (the memory
# with three tabs open: the dataset plus two throwaway copies of it, all loaded, the first one
# shown, idle, the footprint read from outside at a fixed time) and `first-rows-restored` (the first rows
# when the window starts from a saved session of those three tabs, built in memory by the product, the
# dataset active; one discarded warm-up, then 10 launches). A figure that could not be taken is
# discarded and reported NOT MEASURED, loudly, by analyze.py; it never fails a gate or the script.
# Every launch of the product gets GITMEDUSSA_SETTINGS_DIR set to a fresh temporary folder that is
# removed after it (the bench modes open no settings store; this is belt and braces), so a run can
# never touch the settings of the person who runs it.
#
# From iteration 5 the window-buffer memory is recorded beside the idle footprint (recorded, not gated): at
# each idle sample (the gate's, also the one with three tabs) a second `/usr/bin/footprint -f bytes` call,
# with the categories, gives the IOSurface category, so a reader sees whether the run was on the low level
# (two window drawables) or the high one (three). The gate's own reading is the call it always was.
# The dataset's description in machine.json also names the long file of the blame benchmark.
#
# From iteration 5 (decision 13) five more figures are recorded the same way (recorded, not gated), after all the
# ones above, as one launch of the product's `history` scenario, repeated (`history` in recorded_plan): the time to
# the first history entry and to the full history list of the dataset's long file (opened at HEAD), the time from
# the File side with plain blame being asked for to the text, to the first blame result and to the complete blame,
# and the idle memory with the History open, File side shown and blame complete (footprint read from outside at a
# fixed time inside the idle stretch, the window-buffer memory beside it). The long file's path comes from the
# dataset (`--file`, see prepare-dataset.sh); a dataset without the long file has no history launch. The memory
# is a gate-style reading, the times are the product's own (Instant, to the end of the presenting frame).
#
# From iteration 6 (the maintainer's decision, recorded, not gated) four more figures are recorded the same way,
# after all the ones above, as one launch of the product's `hide-solo` scenario, repeated (`hide-solo` in
# recorded_plan): the time of a hide, of a solo and of "Show all" (after a hide and after a solo) of one local
# branch of the dataset, each from the call to the end of the next frame presented with the new rows, and the
# idle memory while branches are hidden (the branch soloed; footprint read from outside at a fixed time inside
# the idle stretch, the window-buffer memory beside it), with the rows shown against the rows of the whole
# history. Unlike `history` it needs no long file. The history launch also records one full lane-colour
# lookup of the blamed commits (`history_lane_lookup_*`), no extra launch. A figure that could not be taken
# is discarded and reported NOT MEASURED; it never fails a gate or the script.
#
# Adding a scenario later: add one line to `plan_main` below (name, product bench scenario, extra
# product arguments, number of launches, nominal seconds, memory samples) and its launch count to
# `plan` in write_machine. A scenario on the dataset takes $DATASET_ARGS as its extra arguments.
# analyze.py reads the per-launch lines and result files.

set -u

HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/../.." && pwd)

EXIT_CONDITIONS=10
EXIT_WAIT_LIMIT=11
EXIT_PRIVACY=12

LABEL=""; ATTEMPT=1; QUICK=0; WAIT=0; WAIT_LIMIT_MIN=60; FORCE=0; NO_INDEX=0
NO_DATASET=0; RECORDED_ONLY=0; PREPARE_ONLY=0; DATASET_DIR=""; DATASET_DIR_GIVEN=0; DATASET_CHOICE=synthetic-100k
OUT_ROOT="$REPO/docs/benchmarks"
while [ $# -gt 0 ]; do
  case "$1" in
    --label) [ $# -ge 2 ] || { echo "--label needs a value" >&2; exit 2; }; LABEL="$2"; shift ;;
    --attempt) [ $# -ge 2 ] || { echo "--attempt needs a value" >&2; exit 2; }; ATTEMPT="$2"; shift ;;
    --quick) QUICK=1 ;;
    --wait) WAIT=1 ;;
    --wait-limit) [ $# -ge 2 ] || { echo "--wait-limit needs a value" >&2; exit 2; }; WAIT_LIMIT_MIN="$2"; shift ;;
    --force) FORCE=1 ;;
    --out-root) [ $# -ge 2 ] || { echo "--out-root needs a value" >&2; exit 2; }; OUT_ROOT="$2"; shift ;;
    --no-index) NO_INDEX=1 ;;
    --dataset-dir) [ $# -ge 2 ] || { echo "--dataset-dir needs a value" >&2; exit 2; }; DATASET_DIR="$2"; DATASET_DIR_GIVEN=1; shift ;;
    --dataset) [ $# -ge 2 ] || { echo "--dataset needs a value" >&2; exit 2; }; DATASET_CHOICE="$2"; shift ;;
    --no-dataset) NO_DATASET=1 ;;
    --recorded-only) RECORDED_ONLY=1 ;;
    --prepare-dataset-only) PREPARE_ONLY=1 ;;
    -h|--help) sed -n '2,112p' "$0"; exit 0 ;;
    *) echo "unknown option: $1 (try --help)" >&2; exit 2 ;;
  esac
  shift
done
case "$DATASET_CHOICE" in synthetic-100k|synthetic-100k-refs) ;; *) echo "--dataset must be synthetic-100k or synthetic-100k-refs" >&2; exit 2 ;; esac
[ -n "$LABEL" ] || { echo "--label is required (for example --label iteration-0)" >&2; exit 2; }
case "$LABEL" in *[!A-Za-z0-9._-]*|"") echo "--label may only hold letters, digits, . _ -" >&2; exit 2 ;; esac
case "$ATTEMPT" in 1|2|3) ;; *) echo "--attempt must be 1, 2 or 3 (three attempts at most per iteration)" >&2; exit 2 ;; esac
[ $NO_DATASET -eq 1 ] && [ $RECORDED_ONLY -eq 1 ] && { echo "--no-dataset and --recorded-only cannot go together (the measurements need a dataset)" >&2; exit 2; }
[ $RECORDED_ONLY -eq 1 ] && [ $PREPARE_ONLY -eq 1 ] && { echo "--recorded-only and --prepare-dataset-only cannot go together" >&2; exit 2; }
[ $NO_DATASET -eq 1 ] && [ $PREPARE_ONLY -eq 1 ] && { echo "--no-dataset and --prepare-dataset-only cannot go together" >&2; exit 2; }
case "$WAIT_LIMIT_MIN" in *[!0-9]*|"") echo "--wait-limit must be a whole number of minutes" >&2; exit 2 ;; esac
[ "$(uname -s)" = Darwin ] || { echo "this script is for macOS" >&2; exit 2; }

die() { echo "STOP: $*" >&2; exit 1; }
now_s() { date +%s; }

# ------------------------------------------------------------------------------------------
# Tools. cargo is not necessarily on PATH. An older toolchain cannot build GPUI, so a stable-*
# toolchain is put first on PATH whenever one is installed.
# ------------------------------------------------------------------------------------------
RUSTUP_DIR="${RUSTUP_HOME:-$HOME/.rustup}"
for d in "$RUSTUP_DIR"/toolchains/stable-*/bin; do
  if [ -x "$d/cargo" ]; then PATH="$d:$PATH"; export PATH; break; fi
done
if ! command -v cargo >/dev/null 2>&1; then
  [ -x "$HOME/.cargo/bin/cargo" ] && { PATH="$HOME/.cargo/bin:$PATH"; export PATH; }
fi
command -v cargo >/dev/null 2>&1 || die "cargo not found (not on PATH, no stable toolchain in $RUSTUP_DIR/toolchains)"
PY=/usr/bin/python3
[ -x "$PY" ] || PY=$(command -v python3) || die "python3 not found"

# ------------------------------------------------------------------------------------------
# The dataset: the synthetic 100,000-commit repository, made by crates/gitmedussa-testrepo and kept
# in a cache folder outside the repository. prepare-dataset.sh builds the generator, generates into a
# fresh folder, checks the head and the commit-graph file, and reuses a good one.
# ------------------------------------------------------------------------------------------
DATASET_NAME=$DATASET_CHOICE
DATASET_FLAGS=()
[ "$DATASET_NAME" = synthetic-100k-refs ] && DATASET_FLAGS=(--refs-fixtures)
DATASET_ARGS=""
DS_COMMITS=""; DS_HEAD=""; DS_GRAPH=""
DS_LONG=""; DS_LONG_OLD=""; DS_LONG_LINES=""; DS_LONG_COMMITS=""
prepare_dataset() {
  local out want
  # The product gets the folder as a plain word in its argument list, and the plan is split on |:
  # refuse a folder that would break that before a dataset is made in it.
  want=${DATASET_DIR:-$("$HERE/prepare-dataset.sh" ${DATASET_FLAGS[@]+"${DATASET_FLAGS[@]}"} --print-default-dir)}
  case "$want" in *[[:space:]\|]*) die "the dataset folder must not hold spaces or |: $want (use --dataset-dir)" ;; esac
  if [ -n "$DATASET_DIR" ]; then
    out=$("$HERE/prepare-dataset.sh" ${DATASET_FLAGS[@]+"${DATASET_FLAGS[@]}"} --dir "$DATASET_DIR" --name "$DATASET_NAME")
  else
    out=$("$HERE/prepare-dataset.sh" ${DATASET_FLAGS[@]+"${DATASET_FLAGS[@]}"} --name "$DATASET_NAME")
  fi || die "the dataset could not be prepared (see above)"
  ds_get() { printf '%s\n' "$out" | sed -n "s/^$1=//p" | head -1; }
  DATASET_DIR=$(ds_get dataset_dir); DS_COMMITS=$(ds_get dataset_commits)
  DS_HEAD=$(ds_get dataset_head); DS_GRAPH=$(ds_get dataset_commit_graph)
  # The long file of the blame benchmark, read from the dataset by prepare-dataset.sh (empty when it has none).
  DS_LONG=$(ds_get dataset_long_file); DS_LONG_OLD=$(ds_get dataset_long_file_old)
  DS_LONG_LINES=$(ds_get dataset_long_file_lines); DS_LONG_COMMITS=$(ds_get dataset_long_file_commits)
  # The history launch gets the path as plain words of its plan line, split on |: a path that would break
  # that is not used (the generator's path never does).
  case "$DS_LONG" in *[[:space:]\|]*) DS_LONG="" ;; esac
  [ -n "$DATASET_DIR" ] && [ -n "$DS_HEAD" ] || die "prepare-dataset.sh gave no dataset"
  DATASET_ARGS="--repo $DATASET_DIR --dataset $DATASET_NAME"
  HAVE_DATASET=1
  echo "  dataset         : $DATASET_NAME, $DS_COMMITS commits, head ${DS_HEAD:0:10}, commit-graph $DS_GRAPH, in ${DATASET_DIR/#"$HOME"/\~}"
}
# The diff dataset: the same history with the generator's diff fixtures on top, in its own folder
# (next to the plain dataset when --dataset-dir was given). Only the diff scenario uses it.
DIFF_NAME=synthetic-100k-diff
DIFF_ARGS=""; HAVE_DIFF=0
DD_DIR=""; DD_COMMITS=""; DD_HEAD=""
prepare_diff_dataset() {
  local out want
  # The refs run is recorded apart and measures the same things on another dataset: no diff run.
  [ "$DATASET_NAME" = synthetic-100k ] || return 0
  # A recorded-only run has no diff launch.
  [ $RECORDED_ONLY -eq 1 ] && return 0
  if [ $DATASET_DIR_GIVEN -eq 1 ]; then want="$DATASET_DIR-diff"; else want=$("$HERE/prepare-dataset.sh" --diff-fixtures --print-default-dir); fi
  case "$want" in *[[:space:]\|]*) die "the diff dataset folder must not hold spaces or |: $want (use --dataset-dir)" ;; esac
  # The diff run is recorded, never gated: a failure here must not stop the gate runs. Warn, skip the
  # diff launch (HAVE_DIFF stays 0, so no diff_plan or diff_dataset is recorded) and go on.
  out=$("$HERE/prepare-dataset.sh" --diff-fixtures --dir "$want") || {
    echo "  WARNING: the diff dataset could not be prepared (see above); the diff run is skipped and the gate runs go on." >&2
    return 0
  }
  dd_get() { printf '%s\n' "$out" | sed -n "s/^$1=//p" | head -1; }
  DD_DIR=$(dd_get dataset_dir); DD_COMMITS=$(dd_get dataset_commits); DD_HEAD=$(dd_get dataset_head)
  [ -n "$DD_DIR" ] && [ -n "$DD_HEAD" ] || {
    echo "  WARNING: prepare-dataset.sh gave no diff dataset; the diff run is skipped and the gate runs go on." >&2
    return 0
  }
  DIFF_ARGS="--repo $DD_DIR --dataset $DIFF_NAME"
  HAVE_DIFF=1
  echo "  diff dataset    : $DIFF_NAME, $DD_COMMITS commits, head ${DD_HEAD:0:10}, in ${DD_DIR/#"$HOME"/\~}"
}
if [ $PREPARE_ONLY -eq 1 ]; then
  prepare_dataset
  prepare_diff_dataset
  exit 0
fi

# ------------------------------------------------------------------------------------------
# Clean-up and keeping the Mac awake come first, so that waiting for the conditions is covered too.
# ------------------------------------------------------------------------------------------
CHILD_PID=""
KILLER_PID=""
CAFF_PID=""
HELPER_PID=""
RES=""
WORK=$(mktemp -d "${TMPDIR:-/tmp}/gitmedussa-bench.XXXXXX") || die "cannot create a temporary folder"
# The throwaway copy of the dataset that the change-to-view launch changes: inside WORK, by its physical
# path (the watcher reports real paths), and with no space or | in it (the plan is split on |).
CHANGE_COPY="$(cd "$WORK" && pwd -P)/change-copy"
# The two other tabs of the idle-tabs launch: throwaway copies of the dataset, made once, in the same place.
TAB_B="$(cd "$WORK" && pwd -P)/tab-b"
TAB_C="$(cd "$WORK" && pwd -P)/tab-c"
case "$CHANGE_COPY" in *[[:space:]\|]*) die "the temporary folder must not hold spaces or |: $CHANGE_COPY" ;; esac
cleanup() {
  [ -n "$KILLER_PID" ] && { pkill -P "$KILLER_PID" 2>/dev/null; kill "$KILLER_PID" 2>/dev/null; }
  [ -n "$CHILD_PID" ] && kill -9 "$CHILD_PID" 2>/dev/null
  [ -n "$HELPER_PID" ] && kill "$HELPER_PID" 2>/dev/null
  [ -n "$CAFF_PID" ] && kill "$CAFF_PID" 2>/dev/null
  [ -n "$WORK" ] && rm -rf "$WORK"
  # The mark folders of an interrupted change-to-view launch: never left in the results.
  [ -n "$RES" ] && rm -rf "$RES"/runs/*.sync
}
trap cleanup EXIT
trap 'echo; echo "Interrupted."; exit 130' INT TERM

# Keep the system and the display awake for the whole run; -w makes caffeinate end with this script.
caffeinate -dimu -w $$ >/dev/null 2>&1 &
CAFF_PID=$!

# ------------------------------------------------------------------------------------------
# Run conditions.
# ------------------------------------------------------------------------------------------
lock_state() {
  if ioreg -n Root -d1 2>/dev/null | grep -Eq 'IOConsoleLocked" = Yes|CGSSessionScreenIsLocked"=Yes'; then echo true; else echo false; fi
}

# Sets COND_FAIL (tags: power, lock, builds) and COND_MSG (sentences); BATT is the pmset line.
check_conditions() {
  COND_FAIL=""; COND_MSG=""
  BATT=$(pmset -g batt 2>/dev/null | head -1)
  case "$BATT" in
    *"AC Power"*) ;;
    *) COND_FAIL="$COND_FAIL power"; COND_MSG="$COND_MSG
  - the Mac is on battery power ($BATT): plug it in" ;;
  esac
  if [ "$(lock_state)" = true ]; then
    COND_FAIL="$COND_FAIL lock"; COND_MSG="$COND_MSG
  - the screen is locked: GPUI draws nothing then; unlock it"
  fi
  if pgrep -x cargo >/dev/null 2>&1 || pgrep -x rustc >/dev/null 2>&1; then
    COND_FAIL="$COND_FAIL builds"; COND_MSG="$COND_MSG
  - cargo or rustc is running: another build would disturb the timings"
  fi
  COND_FAIL="${COND_FAIL# }"
}

WAITED_S=0
OVERRIDDEN=""
# The failed conditions of the last check_conditions that --force has not already accepted.
unforced_failures() {
  local tag out=""
  for tag in $COND_FAIL; do
    case " $OVERRIDDEN " in *" $tag "*) ;; *) out="$out $tag" ;; esac
  done
  echo "${out# }"
}
# Applies the --wait / --force policy. $1 is "start" (refuse or wait) or "again" (re-check).
ensure_conditions() {
  check_conditions
  [ -z "$COND_FAIL" ] && return 0
  if [ $WAIT -eq 1 ]; then
    local t0 last
    t0=$(now_s); last=0
    echo "Waiting for the run conditions:$COND_MSG"
    while [ -n "$COND_FAIL" ]; do
      if [ $(( $(now_s) - t0 )) -ge $((WAIT_LIMIT_MIN * 60)) ]; then
        WAITED_S=$((WAITED_S + $(now_s) - t0))
        echo "Gave up after $WAIT_LIMIT_MIN minutes; still not met:$COND_MSG" >&2
        exit $EXIT_WAIT_LIMIT
      fi
      sleep 10
      check_conditions
      if [ $(( $(now_s) - t0 - last )) -ge 300 ] && [ -n "$COND_FAIL" ]; then
        last=$(( $(now_s) - t0 )); echo "  still waiting ($((last / 60)) min):$COND_MSG"
      fi
    done
    WAITED_S=$((WAITED_S + $(now_s) - t0))
    echo "The run conditions hold now (waited $((WAITED_S))s in total)."
    return 0
  fi
  if [ $FORCE -eq 1 ]; then
    echo "WARNING: --force given although:$COND_MSG"
    echo "         The run goes ahead and is recorded as forced: it is not an official result."
    local tag
    for tag in $COND_FAIL; do
      case " $OVERRIDDEN " in *" $tag "*) ;; *) OVERRIDDEN="${OVERRIDDEN:+$OVERRIDDEN }$tag" ;; esac
    done
    return 0
  fi
  echo "REFUSED: the run conditions are not met:$COND_MSG" >&2
  echo "Fix them, or use --wait to wait for them, or --force to run anyway (recorded as forced)." >&2
  exit $EXIT_CONDITIONS
}

# ------------------------------------------------------------------------------------------
# Plan. One line per scenario:
#   name | product scenario | extra product arguments | launches | nominal seconds | samples
# samples: label:seconds-after-launch, comma separated (taken with footprint and ps).
# ------------------------------------------------------------------------------------------
if [ $QUICK -eq 1 ]; then
  IDLE_SECONDS=8; IDLE_SAMPLE=5; STARTUPS=2; IDLES=1
  FIRST_ROWS_RUNS=2; IDLE_REPO_RUNS=1; SCROLL_RUNS=1; SCROLL_SECONDS=20; GROWTH_START=5; GROWTH_END=15
  SCROLL_FRAMES_RUNS=2; SCROLL_FRAMES_SECONDS=20
  AHEAD_RUNS=1; CPU_RUNS=1; CPU_SECONDS=14; CPU_START=6; CPU_END=12
  SEARCH_RUNS=1; TABS_RUNS=1; TABS_SECONDS=14; TABS_SAMPLE=12; RESTORED_RUNS=2
  HISTORY_RUNS=1; HISTORY_SECONDS=20; HISTORY_SAMPLE=16
  HIDE_RUNS=1; HIDE_SECONDS=30; HIDE_SAMPLE=24
else
  IDLE_SECONDS=30; IDLE_SAMPLE=25; STARTUPS=10; IDLES=3
  FIRST_ROWS_RUNS=10; IDLE_REPO_RUNS=3; SCROLL_RUNS=1; SCROLL_SECONDS=300; GROWTH_START=15; GROWTH_END=285
  # Fix round 0.6.1 (ADR-0131): five more scroll launches of 90 s, for the frame timing (the median of the five).
  SCROLL_FRAMES_RUNS=5; SCROLL_FRAMES_SECONDS=90
  AHEAD_RUNS=3; CPU_RUNS=2; CPU_SECONDS=50; CPU_START=12; CPU_END=42
  SEARCH_RUNS=3; TABS_RUNS=3; TABS_SECONDS=35; TABS_SAMPLE=30; RESTORED_RUNS=10
  # The history launch: idle starts when the list, the text and the blame are all shown (estimated at 5 to 10 s after
  # launch on the dataset; the analysis checks that the sample was inside the stretch), so 25 s of 30 s.
  HISTORY_RUNS=3; HISTORY_SECONDS=30; HISTORY_SAMPLE=25
  # The hide-solo launch: idle starts after the load, the choice of the branch (every local branch hidden and shown
  # once: about 400 hides at about 10 to 15 ms, so 5 to 8 s; the engine's cost was measured with visible_bench in
  # release at 2.6 ms for the index and 7 ms for the layout of 100,000 rows, the view's part not) and the repetitions
  # (about 2 s), so the start is expected near 10 to 14 s. The sample at 33 s of 40 s leaves about 19 s of room; the
  # analysis checks that the sample was inside the stretch. If it says the sample was taken before the stretch began,
  # raise these two.
  HIDE_RUNS=3; HIDE_SECONDS=40; HIDE_SAMPLE=33
fi
CHANGE_RUNS=1
# The repository scenarios run only when there is a dataset: the product refuses one without a
# repository, and the gates need the dataset's name in the results.
HAVE_DATASET=0
DIFF_RUNS=1
plan_main() {
  # A recorded-only run (RECORDED_ONLY) has none of the gate launches, nor the start-up ones, nor the diff.
  if [ $RECORDED_ONLY -eq 0 ]; then
  echo "startup|startup||$STARTUPS|3|"
  echo "idle|idle|--seconds $IDLE_SECONDS|$IDLES|$((IDLE_SECONDS + 4))|idle:$IDLE_SAMPLE"
  if [ $HAVE_DATASET -eq 1 ]; then
    # The names `first-rows` and `scroll` are the ones analyze.py reads for the gates; the idle run
    # on the dataset is the product's `idle` scenario with $DATASET_ARGS, planned under its own name
    # so its result files do not clash with the empty window idle (analyze.py takes the scenario
    # from the result, not from this name). The product starts counting idle time and scrolling when
    # the repository is loaded (about 2 s after launch), so the samples at 25 s (idle) and at 15 s and
    # 285 s (scroll) are inside the run.
    echo "first-rows|first-rows|$DATASET_ARGS|$FIRST_ROWS_RUNS|8|"
    echo "idle-repo|idle|--seconds $IDLE_SECONDS $DATASET_ARGS|$IDLE_REPO_RUNS|$((IDLE_SECONDS + 4))|idle:$IDLE_SAMPLE"
    echo "scroll|scroll|--seconds $SCROLL_SECONDS $DATASET_ARGS|$SCROLL_RUNS|$((SCROLL_SECONDS + 10))|growth_start:$GROWTH_START,growth_end:$GROWTH_END"
    # Fix round 0.6.1 (ADR-0131): the product's scroll scenario again, five launches of 90 s under their OWN name. The
    # growth gate counts the launches planned as `scroll`, and a 90 s launch has no sample at 285 s, so these are never
    # planned under that name. No memory samples. Recorded, not gated: planned under `recorded_plan` in machine.json.
    echo "scroll-frames|scroll|--seconds $SCROLL_FRAMES_SECONDS $DATASET_ARGS|$SCROLL_FRAMES_RUNS|$((SCROLL_FRAMES_SECONDS + 10))|"
  fi
  if [ $HAVE_DIFF -eq 1 ]; then
    # Recorded, not gated: the product's diff scenario (5 timed repetitions after 1 discarded, and 5 memory
    # cycles, read by the product itself). Its own total limit is 240 s, under this nominal time plus the
    # killer's 60 s (a run takes about 30 s). Planned under `diff_plan` in machine.json, not `plan`.
    echo "diff|diff|$DIFF_ARGS|$DIFF_RUNS|200|"
  fi
  fi
  if [ $HAVE_DATASET -eq 1 ]; then
    # Recorded, not gated, and planned under `recorded_plan` in machine.json (not `plan`): the time to
    # the ahead and behind counts; the processor time of an idle repository with the watcher on (the
    # product's `idle` scenario, read twice from outside, both readings inside its idle stretch); and
    # the change on disk to the view, on a throwaway copy of the dataset (see run_launch). Their own
    # limits are under the nominal times plus the killer's 60 s.
    echo "ahead-behind|ahead-behind|$DATASET_ARGS|$AHEAD_RUNS|40|"
    echo "idle-cpu|idle|--seconds $CPU_SECONDS $DATASET_ARGS|$CPU_RUNS|$((CPU_SECONDS + 4))|cpu_start:$CPU_START,cpu_end:$CPU_END"
    echo "change-to-view|change-to-view|--repo $CHANGE_COPY --dataset $DATASET_NAME|$CHANGE_RUNS|60|"
    # Iteration 4, recorded and not gated, planned under `recorded_plan` too: the search time on the whole
    # history (the dataset itself, read only); the memory with three tabs (the dataset and two copies of it,
    # all loaded; idle starts when the two others are loaded, about 10 s after launch, so the sample is later
    # than the idle gate's).
    echo "search|search|$DATASET_ARGS|$SEARCH_RUNS|40|"
    echo "idle-tabs|idle-tabs|--seconds $TABS_SECONDS $DATASET_ARGS --tab $TAB_B --tab $TAB_C|$TABS_RUNS|$((TABS_SECONDS + 20))|idle:$TABS_SAMPLE"
    # The first rows when the window starts from a saved session of three tabs (the dataset active, the two
    # copies behind it), measured as the first-rows gate is; the session is built in memory by the product
    # from these arguments. One discarded warm-up launch first (see the run loop), then the planned ones.
    echo "first-rows-restored|first-rows-restored|$DATASET_ARGS --tab $TAB_B --tab $TAB_C|$RESTORED_RUNS|10|"
    # Iteration 5, recorded and not gated, planned under `recorded_plan` too and last: the file history and
    # the blame of the dataset's long file, then the idle memory with the History open. Only a dataset that has
    # the long file. The nominal time covers the idle stretch and the list, text and blame before it.
    if [ -n "$DS_LONG" ]; then
      echo "history|history|$DATASET_ARGS --file $DS_LONG --seconds $HISTORY_SECONDS|$HISTORY_RUNS|$((HISTORY_SECONDS + 20))|idle:$HISTORY_SAMPLE"
    fi
    # Iteration 6, recorded and not gated, planned under `recorded_plan` too and last: a hide, a solo and a show
    # all of one branch timed to the frame, then the idle memory with the branch soloed. Any dataset with branches.
    echo "hide-solo|hide-solo|$DATASET_ARGS --seconds $HIDE_SECONDS|$HIDE_RUNS|$((HIDE_SECONDS + 40))|idle:$HIDE_SAMPLE"
  fi
}
PAUSE=3

# ------------------------------------------------------------------------------------------
# Start: conditions, repository state, results folder.
# ------------------------------------------------------------------------------------------
echo
echo "gitMedussa product benchmark, macOS"
echo "  label / attempt : $LABEL / $ATTEMPT$([ $QUICK -eq 1 ] && echo '  (QUICK: tests the script, not a result)')"
ensure_conditions start
START_UTC=$(date -u +%Y-%m-%dT%H:%M:%SZ)
STAMP=$(date -u +%Y%m%dT%H%M%SZ)
LOAD_START=$(sysctl -n vm.loadavg 2>/dev/null)

# The state of the repository is recorded before anything is written into it.
GIT_COMMIT=$(git -C "$REPO" rev-parse HEAD 2>/dev/null || echo unknown)
if [ -z "$(git -C "$REPO" status --porcelain 2>/dev/null)" ]; then TREE_CLEAN=true; else TREE_CLEAN=false; fi

RES="$OUT_ROOT/$LABEL/attempt-$ATTEMPT-$STAMP"
n=1; while [ -e "$RES" ]; do n=$((n + 1)); RES="$OUT_ROOT/$LABEL/attempt-$ATTEMPT-$STAMP-$n"; done
RUNS="$RES/runs"
mkdir -p "$RUNS" || die "cannot create the results folder"
LAUNCHES="$RES/launches.jsonl"
: > "$LAUNCHES"

echo "  results folder  : ${RES#"$REPO"/}"
echo "  power           : $BATT"
echo "  commit          : ${GIT_COMMIT:0:10}, working tree clean: $TREE_CLEAN"
echo

# ------------------------------------------------------------------------------------------
# Build.
# ------------------------------------------------------------------------------------------
echo "Building the release binary (cargo build --release --locked)"
BUILD_LOG="$WORK/build.log"
(cd "$REPO" && cargo build --release --locked) >"$BUILD_LOG" 2>&1 || {
  tail -25 "$BUILD_LOG" >&2
  die "the release build failed"
}
BIN="$REPO/target/release/gitmedussa"
[ -x "$BIN" ] || die "the release binary is missing after the build"
VERSION_LINE=$("$BIN" --version 2>/dev/null) || die "the binary does not answer --version"
echo "  built: $VERSION_LINE"

# The dataset is made here, before the conditions are checked again: generating it is a build and a
# burst of work that must not overlap a measurement.
if [ $NO_DATASET -eq 0 ]; then
  echo "Preparing the dataset"
  prepare_dataset
  prepare_diff_dataset
else
  echo "No dataset (--no-dataset): the runs use none."
fi

# Another build may have started during ours: check again right before measuring.
ensure_conditions again

# ------------------------------------------------------------------------------------------
# Memory tool: /usr/bin/footprint is the gate's tool; ps is recorded as a second figure.
# ------------------------------------------------------------------------------------------
fp_bytes() { /usr/bin/footprint -f bytes --noCategories "$1" 2>/dev/null | sed -n 's/.*Footprint: \([0-9][0-9]*\) B.*/\1/p' | head -1; }
MEM_TOOL=ps
if [ -x /usr/bin/footprint ]; then
  sleep 30 & TEST_PID=$!
  TEST_FP=$(fp_bytes $TEST_PID)
  kill $TEST_PID 2>/dev/null; wait $TEST_PID 2>/dev/null
  [ -n "$TEST_FP" ] && MEM_TOOL=footprint
fi
if [ "$MEM_TOOL" = footprint ]; then
  echo "Memory tool: /usr/bin/footprint (physical footprint, bytes); ps resident size recorded as well."
else
  echo "WARNING: /usr/bin/footprint did not work here; only ps resident size is recorded. The memory gate needs footprint."
fi

# ------------------------------------------------------------------------------------------
# machine.json. No user name, host name or home path: strings are scrubbed of the home folder.
# ------------------------------------------------------------------------------------------
write_machine() {  # $1 = start | end
  LOAD="$(sysctl -n vm.loadavg 2>/dev/null)" WHEN="$1" RESDIR="$RES" LABEL="$LABEL" ATTEMPT="$ATTEMPT" \
  QUICKF=$QUICK FORCEF=$FORCE OVERRIDDEN="$OVERRIDDEN" WAITED="$WAITED_S" START_UTC="$START_UTC" \
  GIT_COMMIT="$GIT_COMMIT" TREE_CLEAN="$TREE_CLEAN" BATT="$BATT" MEM_TOOL="$MEM_TOOL" \
  IDLE_SAMPLE="$IDLE_SAMPLE" STARTUPS="$STARTUPS" IDLES="$IDLES" IDLE_SECONDS="$IDLE_SECONDS" \
  RECORDED_ONLY="$RECORDED_ONLY" FIRST_ROWS_RUNS="$FIRST_ROWS_RUNS" IDLE_REPO_RUNS="$IDLE_REPO_RUNS" SCROLL_RUNS="$SCROLL_RUNS" \
  SCROLL_SECONDS="$SCROLL_SECONDS" SCROLL_FRAMES_RUNS="$SCROLL_FRAMES_RUNS" SCROLL_FRAMES_SECONDS="$SCROLL_FRAMES_SECONDS" GROWTH_START="$GROWTH_START" GROWTH_END="$GROWTH_END" HAVE_DATASET="$HAVE_DATASET" \
  BIN="$BIN" VERSION_LINE="$VERSION_LINE" REPO="$REPO" DS_NAME="$([ -n "$DS_HEAD" ] && echo "$DATASET_NAME")" \
  DS_COMMITS="$DS_COMMITS" DS_HEAD="$DS_HEAD" DS_GRAPH="$DS_GRAPH" \
  DS_LONG="$DS_LONG" DS_LONG_OLD="$DS_LONG_OLD" DS_LONG_LINES="$DS_LONG_LINES" DS_LONG_COMMITS="$DS_LONG_COMMITS" \
  AHEAD_RUNS="$AHEAD_RUNS" CPU_RUNS="$CPU_RUNS" CHANGE_RUNS="$CHANGE_RUNS" SEARCH_RUNS="$SEARCH_RUNS" TABS_RUNS="$TABS_RUNS" RESTORED_RUNS="$RESTORED_RUNS" HISTORY_RUNS="$HISTORY_RUNS" HIDE_RUNS="$HIDE_RUNS" \
  HAVE_DIFF="$HAVE_DIFF" DIFF_RUNS="$DIFF_RUNS" DIFF_NAME="$DIFF_NAME" DD_COMMITS="$DD_COMMITS" DD_HEAD="$DD_HEAD" "$PY" - <<'PYEOF'
import datetime, json, os, re, subprocess

def sh(*cmd):
    try:
        return subprocess.check_output(cmd, stderr=subprocess.DEVNULL).decode("utf-8", "replace").strip()
    except Exception:
        return None

home = os.path.expanduser("~")
def scrub(value):
    if isinstance(value, str):
        return value.replace(home, "~")
    if isinstance(value, list):
        return [scrub(v) for v in value]
    if isinstance(value, dict):
        return dict((k, scrub(v)) for k, v in value.items())
    return value

path = os.path.join(os.environ["RESDIR"], "machine.json")
try:
    m = json.load(open(path))
except Exception:
    m = {}
when = os.environ["WHEN"]
m["load_average_" + when] = os.environ.get("LOAD")
if when == "end":
    m["end_utc"] = datetime.datetime.utcnow().strftime("%Y-%m-%dT%H:%M:%SZ")
    m["waited_s"] = int(os.environ["WAITED"])
else:
    hw = sh("system_profiler", "SPHardwareDataType") or ""
    disp = sh("system_profiler", "SPDisplaysDataType") or ""
    def grab(text, key):
        mt = re.search(r"^\s*" + re.escape(key) + r":\s*(.+)$", text, re.M)
        return mt.group(1).strip() if mt else None
    forced = os.environ["FORCEF"] == "1"
    # The launches planned, by their name in the plan (plan_main); the analysis counts the valid
    # launches of each name against these.
    plan = {"startup": int(os.environ["STARTUPS"]), "idle": int(os.environ["IDLES"])}
    recorded_only = os.environ["RECORDED_ONLY"] == "1"
    if recorded_only:
        plan = {}  # no gate launch: the analysis has nothing of a gate to count
    elif os.environ["HAVE_DATASET"] == "1":
        plan.update({
            "first-rows": int(os.environ["FIRST_ROWS_RUNS"]),
            "idle-repo": int(os.environ["IDLE_REPO_RUNS"]),
            "scroll": int(os.environ["SCROLL_RUNS"]),
        })
    m.update({
        "schema_version": 1,
        "label": os.environ["LABEL"],
        "attempt": int(os.environ["ATTEMPT"]),
        "start_utc": os.environ["START_UTC"],
        "quick": os.environ["QUICKF"] == "1",
        "forced": forced and bool(os.environ["OVERRIDDEN"].strip()),
        "overridden": os.environ["OVERRIDDEN"].split(),
        "model": grab(hw, "Model Name"),
        "model_identifier": grab(hw, "Model Identifier"),
        "chip": grab(hw, "Chip"),
        "memory_bytes": int(sh("sysctl", "-n", "hw.memsize") or 0),
        "cpu_count": int(sh("sysctl", "-n", "hw.ncpu") or 0),
        "macos_version": (sh("sw_vers", "-productVersion") or "") + " (" + (sh("sw_vers", "-buildVersion") or "") + ")",
        "display_mode": grab(disp, "Resolution"),
        "display_note": "macOS does not report the refresh rate here; the product reports it in each result (refresh_hz)",
        "power": os.environ["BATT"],
        "power_source": "mains" if "AC Power" in os.environ["BATT"] else "battery",
        "git_commit": os.environ["GIT_COMMIT"],
        "tree_clean": os.environ["TREE_CLEAN"] == "true",
        "rustc": sh("rustc", "--version"),
        "cargo": sh("cargo", "--version"),
        "product": os.environ["VERSION_LINE"],
        "binary_bytes": os.path.getsize(os.environ["BIN"]),
        "memory_tool": os.environ["MEM_TOOL"],
        "idle_sample_s": int(os.environ["IDLE_SAMPLE"]),
        "idle_seconds": int(os.environ["IDLE_SECONDS"]),
        "plan": plan,
        # The diff run is recorded, never gated: planned apart from `plan`, which the gates count.
        "diff_plan": {"diff": int(os.environ["DIFF_RUNS"])} if os.environ["HAVE_DIFF"] == "1" else None,
        # The three speed measurements are recorded, never gated: planned apart from `plan` too.
        "recorded_only": recorded_only,
        "recorded_plan": {
            "ahead-behind": int(os.environ["AHEAD_RUNS"]),
            "idle-cpu": int(os.environ["CPU_RUNS"]),
            "change-to-view": int(os.environ["CHANGE_RUNS"]),
            "search": int(os.environ["SEARCH_RUNS"]),
            "idle-tabs": int(os.environ["TABS_RUNS"]),
            "first-rows-restored": int(os.environ["RESTORED_RUNS"]),
            # Iteration 5: only a dataset with the long file has the history launch.
            **({"history": int(os.environ["HISTORY_RUNS"])} if os.environ.get("DS_LONG") else {}),
            # Iteration 6: the hide, solo and show all launch, on any dataset.
            "hide-solo": int(os.environ["HIDE_RUNS"]),
            # Fix round 0.6.1: the five 90 s scroll launches of the frame timing. A recorded-only run makes none.
            **({"scroll-frames": int(os.environ["SCROLL_FRAMES_RUNS"])} if os.environ["RECORDED_ONLY"] != "1" else {}),
        } if os.environ["HAVE_DATASET"] == "1" else None,
        "scroll_seconds": int(os.environ["SCROLL_SECONDS"]) if os.environ["HAVE_DATASET"] == "1" else None,
        "scroll_frames_seconds": int(os.environ["SCROLL_FRAMES_SECONDS"]) if os.environ["HAVE_DATASET"] == "1" and os.environ["RECORDED_ONLY"] != "1" else None,
        "growth_sample_s": [int(os.environ["GROWTH_START"]), int(os.environ["GROWTH_END"])] if os.environ["HAVE_DATASET"] == "1" else None,
        # The dataset that was prepared, by name, size and head: never its folder.
        "dataset": {
            "name": os.environ["DS_NAME"],
            "commits": int(os.environ["DS_COMMITS"]),
            "head": os.environ["DS_HEAD"],
            "commit_graph": os.environ["DS_GRAPH"] == "true",
            # The long file of the blame benchmark, when the dataset has it: later results name it.
            **({"long_file": {
                "path": os.environ["DS_LONG"],
                "old_path": os.environ["DS_LONG_OLD"],
                "lines": int(os.environ["DS_LONG_LINES"]),
                "commits": int(os.environ["DS_LONG_COMMITS"]),
            }} if os.environ.get("DS_LONG") else {}),
        } if os.environ.get("DS_NAME") else None,
        "diff_dataset": {
            "name": os.environ["DIFF_NAME"],
            "commits": int(os.environ["DD_COMMITS"]),
            "head": os.environ["DD_HEAD"],
            "commit_graph": True,
        } if os.environ["HAVE_DIFF"] == "1" else None,
    })
with open(path, "w") as f:
    json.dump(scrub(m), f, indent=2)
    f.write("\n")
PYEOF
}
write_machine start

# ------------------------------------------------------------------------------------------
# One launch.
# ------------------------------------------------------------------------------------------
# The launcher takes the wall clock and then replaces itself with the product, so the product has
# the same pid and gets the launcher's epoch in milliseconds.
LAUNCH='import os,sys,time; t=int(time.time()*1000); os.execv(sys.argv[1], sys.argv[1:]+["--launch-epoch-ms", str(t)])'

LAST_REASON=""
# run_launch name product-scenario "extra args" "samples" nominal-seconds index slot-attempt warmup
run_launch() {
  local name=$1 bench=$2 extra=$3 samples=$4 nominal=$5 idx=$6 att=$7 warm=$8
  local tag file rel lb la fb fa pid t0 killer ec wall mem="" ev label at now fpv rssk
  if [ "$warm" = 1 ]; then tag="warmup-$name"; else tag="$name-$(printf %02d "$idx")"; fi
  [ "$att" -gt 1 ] && tag="$tag-a$att"
  rel="runs/$tag.json"; file="$RES/$rel"

  # The change-to-view launch changes files: only in a fresh throwaway copy of the dataset, made here.
  # Nothing is made for any other launch, so the gate launches run exactly as before.
  if [ "$bench" = change-to-view ]; then
    if ! "$PY" "$HERE/bench_helpers.py" copy "$DATASET_DIR" "$CHANGE_COPY" >/dev/null 2>"$WORK/copy-error.txt"; then
      LAST_REASON="the throwaway copy of the dataset could not be made"
      printf '{"file":"%s","scenario":"%s","index":%s,"warmup":false,"slot_attempt":%s,"exit_code":null,"wall_s":0,"locked_before":false,"locked_after":false,"discarded":"%s","mem":[]}\n' \
        "$rel" "$name" "$idx" "$att" "$LAST_REASON" >> "$LAUNCHES"
      return
    fi
  fi
  # The idle-tabs launch opens two more folders: throwaway copies of the dataset, made once and reused by
  # the later launches (the cached dataset is only read). Nothing is made for any other launch.
  case "$bench" in idle-tabs|first-rows-restored) NEEDS_TABS=1 ;; *) NEEDS_TABS=0 ;; esac
  if [ $NEEDS_TABS -eq 1 ]; then
    if [ ! -d "$TAB_B/.git" ] || [ ! -d "$TAB_C/.git" ]; then
      rm -rf "$TAB_B" "$TAB_C"
      if ! { "$PY" "$HERE/bench_helpers.py" copy "$DATASET_DIR" "$TAB_B" && "$PY" "$HERE/bench_helpers.py" copy "$DATASET_DIR" "$TAB_C"; } >/dev/null 2>"$WORK/copy-error.txt"; then
        rm -rf "$TAB_B" "$TAB_C"
        LAST_REASON="the throwaway copies of the dataset for the tabs could not be made"
        printf '{"file":"%s","scenario":"%s","index":%s,"warmup":false,"slot_attempt":%s,"exit_code":null,"wall_s":0,"locked_before":false,"locked_after":false,"discarded":"%s","mem":[]}\n' \
          "$rel" "$name" "$idx" "$att" "$LAST_REASON" >> "$LAUNCHES"
        return
      fi
    fi
  fi
  [ $WAIT -eq 1 ] && ensure_conditions again
  check_conditions
  fb=$(unforced_failures)
  case " $COND_FAIL " in *" lock "*) lb=true ;; *) lb=false ;; esac
  # A settings folder of its own for this launch, removed after it: the product never sees the real one.
  SETTINGS_DIR=$(mktemp -d "$WORK/settings.XXXXXX")
  # shellcheck disable=SC2086
  env -u GITMEDUSSA_DEBUG GITMEDUSSA_SETTINGS_DIR="$SETTINGS_DIR" "$PY" -c "$LAUNCH" "$BIN" --bench "$bench" --out "$file" $extra </dev/null >/dev/null 2>"$WORK/stderr.txt" &
  pid=$!; CHILD_PID=$pid
  t0=$(now_s)
  if [ "$bench" = change-to-view ]; then
    # The helper makes the changes the product asks for with its marks, in the copy.
    "$PY" "$HERE/bench_helpers.py" drive --sync-dir "${file%.json}.sync" --repo "$CHANGE_COPY" --limit $((nominal + 30)) </dev/null >/dev/null 2>&1 &
    HELPER_PID=$!
  fi
  ( sleep $((nominal + 60)); kill -9 $pid 2>/dev/null ) >/dev/null 2>&1 &
  killer=$!; KILLER_PID=$killer
  for ev in $(echo "$samples" | tr ',' ' '); do
    label=${ev%%:*}; at=${ev##*:}
    while [ $(( $(now_s) - t0 )) -lt "$at" ]; do
      kill -0 $pid 2>/dev/null || break
      sleep 0.2
    done
    kill -0 $pid 2>/dev/null || break
    now=$(( $(now_s) - t0 ))
    [ -n "$mem" ] && mem="$mem,"
    case "$label" in
      cpu_*)
        # A processor time reading (idle-cpu): the product's cumulative CPU time from `ps`, with the clock
        # before and after the call. No footprint here: it would add work inside the measured stretch.
        cpuf=$("$PY" "$HERE/bench_helpers.py" cpu $pid 2>/dev/null)
        mem="$mem{\"t_s\":$now,\"label\":\"$label\"${cpuf:+,$cpuf}}"
        ;;
      *)
        fpv=""; [ "$MEM_TOOL" = footprint ] && fpv=$(fp_bytes $pid)
        rssk=$(ps -o rss= -p $pid 2>/dev/null | tr -d ' ')
        # The window-buffer memory beside the idle footprint: a second call with the categories, after the
        # gate's reading and the resident size, for the idle sample only. Recorded, never gated: when it
        # gives nothing the sample is what it always was.
        iosf=""
        [ "$label" = idle ] && [ "$MEM_TOOL" = footprint ] && iosf=$("$PY" "$HERE/bench_helpers.py" iosurface $pid 2>/dev/null)
        mem="$mem{\"t_s\":$now,\"label\":\"$label\""
        [ -n "$fpv" ] && mem="$mem,\"footprint_bytes\":$fpv"
        [ -n "$rssk" ] && mem="$mem,\"rss_bytes\":$((rssk * 1024))"
        mem="$mem${iosf:+,$iosf}}"
        ;;
    esac
  done
  wait $pid 2>/dev/null; ec=$?
  CHILD_PID=""
  rm -rf "$SETTINGS_DIR"
  pkill -P $killer 2>/dev/null; kill $killer 2>/dev/null; wait $killer 2>/dev/null
  KILLER_PID=""
  if [ "$bench" = change-to-view ]; then
    [ -n "$HELPER_PID" ] && { kill "$HELPER_PID" 2>/dev/null; wait "$HELPER_PID" 2>/dev/null; }
    HELPER_PID=""
    # The marks and the throwaway copy go with the launch.
    rm -rf "${file%.json}.sync" "$CHANGE_COPY"
  fi
  wall=$(( $(now_s) - t0 ))
  check_conditions
  fa=$(unforced_failures)
  case " $COND_FAIL " in *" lock "*) la=true ;; *) la=false ;; esac

  LAST_REASON=""
  if [ ! -f "$file" ]; then LAST_REASON="no result file (the product did not start, or crashed: exit code $ec)"
  elif [ "$ec" != 0 ]; then LAST_REASON="exit code $ec"
  elif ! grep -q '"status": "ok"' "$file"; then LAST_REASON="the product wrote a result that is not ok (no frame presented? window hidden or screen locked)"
  elif [ -n "$fb$fa" ]; then LAST_REASON="the run conditions broke around the launch (${fb:-none} before, ${fa:-none} after): power, screen lock or a build"
  elif [ -n "$samples" ] && [ -z "$mem" ]; then LAST_REASON="no memory sample was taken"
  fi
  [ "$warm" = 1 ] && [ -z "$LAST_REASON" ] && LAST_REASON=""
  local disc=null
  [ -n "$LAST_REASON" ] && disc="\"$LAST_REASON\""
  printf '{"file":"%s","scenario":"%s","index":%s,"warmup":%s,"slot_attempt":%s,"exit_code":%s,"wall_s":%s,"locked_before":%s,"locked_after":%s,"discarded":%s,"mem":[%s]}\n' \
    "$rel" "$name" "$idx" "$([ "$warm" = 1 ] && echo true || echo false)" "$att" "$ec" "$wall" "$lb" "$la" "$disc" "$mem" >> "$LAUNCHES"
}

# run_slot name bench extra samples nominal index: up to three tries for one launch of the plan.
run_slot() {
  local att=1 max=3
  [ $QUICK -eq 1 ] && max=1
  while [ $att -le $max ]; do
    run_launch "$1" "$2" "$3" "$4" "$5" "$6" "$att" 0
    if [ -z "$LAST_REASON" ]; then
      echo "  ok       $1 #$6$([ $att -gt 1 ] && echo " (try $att)")"
      sleep $PAUSE
      return
    fi
    echo "  DISCARD  $1 #$6 try $att: $LAST_REASON"
    sleep $PAUSE
    att=$((att + 1))
  done
  echo "  GAVE UP  $1 #$6 after $max try(ies)"
}

# ------------------------------------------------------------------------------------------
# Run.
# ------------------------------------------------------------------------------------------
echo
if [ $RECORDED_ONLY -eq 0 ]; then
echo "Warm-up launch (not part of the statistics)"
run_launch startup startup "" "" 3 0 1 1
echo "  warm-up: ${LAST_REASON:-ok}"
sleep $PAUSE
fi
if [ $HAVE_DATASET -eq 1 ] && [ $RECORDED_ONLY -eq 0 ]; then
  # A discarded launch on the dataset, so that the first measured first-rows launch is as warm as
  # the others (the repository's files are in the file cache). Not part of the statistics.
  echo "Warm-up launch on the dataset (not part of the statistics)"
  # shellcheck disable=SC2086
  run_launch first-rows first-rows "$DATASET_ARGS" "" 8 0 1 1
  echo "  warm-up: ${LAST_REASON:-ok}"
  sleep $PAUSE
fi

while IFS='|' read -r name bench extra reps nominal samples; do
  [ -n "$name" ] || continue
  echo
  echo "== $name x $reps"
  if [ "$name" = first-rows-restored ]; then
    # A discarded launch, as for the first-rows gate: the copies are made and their files are in the cache.
    # shellcheck disable=SC2086
    run_launch "$name" "$bench" "$extra" "" "$nominal" 0 1 1
    echo "  warm-up: ${LAST_REASON:-ok}"
    sleep $PAUSE
  fi
  i=1
  while [ "$i" -le "$reps" ]; do
    run_slot "$name" "$bench" "$extra" "$samples" "$nominal" "$i"
    i=$((i + 1))
  done
done < <(plan_main)

write_machine end

# ------------------------------------------------------------------------------------------
# Analyse, then check that nothing personal is in the results.
# ------------------------------------------------------------------------------------------
echo
echo "--------------------------------------------------------------------------"
rm -rf "$RES"/runs/*.sync  # a mark folder of a launch that did not end cleanly is no result
ANALYZE_ARGS=("$RES" --results-root "$OUT_ROOT")
[ $NO_INDEX -eq 1 ] && ANALYZE_ARGS+=(--no-index)
"$PY" "$HERE/analyze.py" "${ANALYZE_ARGS[@]}" || die "analyze.py failed"
echo "--------------------------------------------------------------------------"
echo "Results folder: ${RES#"$REPO"/}"

# The home folder, the user name and the host and computer names must be nowhere in the results,
# except inside the hardware model identifier that machine.json records (a host name that is also the
# first part of the model identifier would match it). privacy-check.sh fails closed: if the check
# cannot run, the script stops too.
NEEDLES=()
for needle in "$HOME" "$(id -un)" "$(hostname)" "$(hostname -s)" "$(scutil --get LocalHostName 2>/dev/null)" "$(scutil --get ComputerName 2>/dev/null)"; do
  [ -n "$needle" ] && [ "$needle" != "/" ] && NEEDLES+=(--needle "$needle")
done
[ ${#NEEDLES[@]} -gt 0 ] || die "no name to check the results against (HOME is empty?): the results are not known to be clean. Do not commit them."
PY="$PY" "$HERE/privacy-check.sh" "$RES" "${NEEDLES[@]}"
rc=$?
[ $rc -eq 0 ] || exit $rc
exit 0
