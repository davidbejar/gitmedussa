#!/bin/bash
# gitMedussa UI toolkit measurement on macOS: GPUI against Slint, alternating run by run.
#
#   spikes/measure/measure-mac.sh [options]
#
#   --quick                One run of each scenario, 5 s scrolls, no five-minute run. Validation only.
#   --force                Run even on battery power (otherwise the script refuses).
#   --cold                 Cold-start run only: one launch of each toolkit, no build, no warm-up.
#                          Run it as the first thing after a reboot and a login (wait two minutes).
#   --first gpui|slint     Which toolkit goes first in the alternation (default gpui).
#   --secondary-renderers  Also run start-up and scroll for the extra Slint renderers (Skia,
#                          femtovg on wgpu), as separate, clearly labelled SECONDARY result sets.
#   --yes                  Do not wait for Enter before starting.
#   --out-root DIR         Where the results folder is created (default spikes/measure/results).
#   --cache DIR            Where fixtures are cached (default ~/Library/Caches/gitmedussa-spike).
#   --only a,b,c           Run only these scenarios (names as in the summary: startup, scroll,
#                          scroll-trivial, scroll-stream, diff-scroll, select-walk, scroll-topo,
#                          idle, scroll-300s). For re-running one scenario or testing.
#   --long-seconds N       Length of the long run in seconds (default 300). For testing the sampling
#                          path only: the memory samples are then taken at 15 s and N-15 s.
#
# The protocol and the definitions are in spikes/measure/README.md. Results: one folder per run
# with manifest.jsonl, one JSON per launch, machine.json, and (after the run) summary.md / .json
# written by analyze.py.

set -u

HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/../.." && pwd)

QUICK=0; FORCE=0; COLD=0; SECONDARY=0; YES=0; FIRST=gpui; LONG_S=300; ONLY=
OUT_ROOT="$HERE/results"
CACHE="${GITMEDUSSA_SPIKE_CACHE:-$HOME/Library/Caches/gitmedussa-spike}"
while [ $# -gt 0 ]; do
  case "$1" in
    --quick) QUICK=1 ;;
    --force) FORCE=1 ;;
    --cold) COLD=1 ;;
    --secondary-renderers) SECONDARY=1 ;;
    --yes) YES=1 ;;
    --first) shift; FIRST="$1" ;;
    --out-root) shift; OUT_ROOT="$1" ;;
    --cache) shift; CACHE="$1" ;;
    --long-seconds) shift; LONG_S="$1" ;;
    --only) shift; ONLY=",$1," ;;
    -h|--help) sed -n '2,26p' "$0"; exit 0 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
  shift
done
case "$FIRST" in gpui|slint) ;; *) echo "--first must be gpui or slint" >&2; exit 2 ;; esac

die() { echo "STOP: $*" >&2; exit 1; }

# ------------------------------------------------------------------------------------------
# Tools: cargo is not necessarily on PATH; prefer stable (an older toolchain cannot build GPUI).
# ------------------------------------------------------------------------------------------
if ! command -v cargo >/dev/null 2>&1; then
  for d in "$HOME/.cargo/bin" "$HOME"/.rustup/toolchains/stable-*/bin "$HOME"/.rustup/toolchains/*/bin; do
    if [ -x "$d/cargo" ]; then PATH="$d:$PATH"; export PATH; break; fi
  done
fi
PY=/usr/bin/python3
[ -x "$PY" ] || PY=$(command -v python3) || die "python3 not found"

# ------------------------------------------------------------------------------------------
# Power.
# ------------------------------------------------------------------------------------------
BATT=$(pmset -g batt 2>/dev/null | head -1)
case "$BATT" in
  *"AC Power"*) POWER_OK=1 ;;
  *) POWER_OK=0 ;;
esac
if [ $POWER_OK -eq 0 ]; then
  if [ $FORCE -eq 0 ]; then
    die "the Mac is on battery power ($BATT). Plug it in, or use --force (the numbers will not be official)."
  fi
  echo "WARNING: on battery power ($BATT). --force given: these numbers are NOT valid for the decision."
fi

# ------------------------------------------------------------------------------------------
# Plan. One line per scenario: name|bench|extra args|reps|nominal seconds|snapshot|samples|frontmost check
# samples: label:seconds,label:seconds   (seconds after launch)
# ------------------------------------------------------------------------------------------
if [ $QUICK -eq 1 ]; then SCROLL_S=5; else SCROLL_S=20; fi
q() { if [ $QUICK -eq 1 ]; then echo "$2"; else echo "$1"; fi; }
plan_main() {
  if [ $COLD -eq 1 ]; then
    echo "startup|startup||1|2|date||0"
    return
  fi
  echo "startup|startup||$(q 10 1)|2|date||0"
  echo "scroll|scroll|--seconds $SCROLL_S|$(q 5 1)|$((SCROLL_S + 3))|date||1"
  echo "scroll-trivial|scroll|--seconds $SCROLL_S --trivial-rows|$(q 3 1)|$((SCROLL_S + 3))|date||1"
  echo "scroll-stream|scroll-stream|--seconds $SCROLL_S|$(q 3 1)|$((SCROLL_S + 4))|date||1"
  echo "diff-scroll|diff-scroll|--seconds $SCROLL_S|$(q 3 1)|$((SCROLL_S + 3))|date||1"
  echo "select-walk|select-walk||$(q 3 1)|8|date||1"
  echo "scroll-topo|scroll|--seconds $SCROLL_S|$(q 2 1)|$((SCROLL_S + 3))|topo||1"
  echo "idle|idle|--seconds 30|$(q 3 1)|33|date|idle:25|0"
  if [ $QUICK -eq 0 ]; then
    echo "scroll-300s|scroll|--seconds $LONG_S|1|$((LONG_S + 3))|date|growth_start:15,growth_end:$((LONG_S - 15))|1"
  fi
}
plan_secondary() {
  echo "startup|startup||$(q 10 1)|2|date||0"
  echo "scroll|scroll|--seconds $SCROLL_S|$(q 5 1)|$((SCROLL_S + 3))|date||1"
}
PAUSE=3
est_seconds() {
  local total=0 line reps nom
  while IFS='|' read -r _n _b _e reps nom _s _m _f; do
    [ -n "$_n" ] || continue
    if [ -n "$ONLY" ]; then case "$ONLY" in *",$_n,"*) ;; *) continue ;; esac; fi
    total=$((total + reps * 2 * (nom + PAUSE)))
  done < <(plan_main)
  if [ $COLD -eq 0 ]; then total=$((total + 2 * (2 + PAUSE))); fi
  if [ $SECONDARY -eq 1 ] && [ $COLD -eq 0 ]; then
    while IFS='|' read -r _n _b _e reps nom _s _m _f; do
      [ -n "$_n" ] || continue
      total=$((total + 2 * (reps * (nom + PAUSE) + 2 + PAUSE)))
    done < <(plan_secondary)
  fi
  echo $total
}
EST=$(est_seconds)

# ------------------------------------------------------------------------------------------
# Paths.
# ------------------------------------------------------------------------------------------
GPUI_EXE="$REPO/spikes/probe-gpui/target/release/probe-gpui"
SLINT_EXE="$REPO/spikes/probe-slint/target/release/probe-slint"
SKIA_EXE="$REPO/spikes/probe-slint/target/skia/release/probe-slint"
WGPU_EXE="$REPO/spikes/probe-slint/target/wgpu/release/probe-slint"
FIXTURE_EXE="$REPO/spikes/probe-core/target/release/probe-fixture"
SNAP_DATE="$CACHE/probe-100k-date.snap"
SNAP_TOPO="$CACHE/probe-100k-topo.snap"
DIFF="$CACHE/probe-20k.diff"

STAMP=$(date +%Y%m%d-%H%M)
if [ $COLD -eq 1 ]; then RESNAME="mac-cold-$STAMP"; elif [ $QUICK -eq 1 ]; then RESNAME="mac-quick-$STAMP"; else RESNAME="mac-$STAMP"; fi
RES="$OUT_ROOT/$RESNAME"
n=1; while [ -e "$RES" ]; do n=$((n + 1)); RES="$OUT_ROOT/$RESNAME-$n"; done  # never reuse a folder
RUNS="$RES/runs"
MANIFEST="$RES/manifest.jsonl"

echo
echo "gitMedussa toolkit measurement, macOS"
echo "  results folder : $RES"
echo "  mode           : $([ $COLD -eq 1 ] && echo 'cold start only' || ([ $QUICK -eq 1 ] && echo 'QUICK (validation, not for results)' || echo full))"
echo "  power          : $BATT"
echo "  fixtures cache : $CACHE"
echo "  estimated time : about $(( (EST + 59) / 60 )) minutes of measuring$([ $COLD -eq 0 ] && echo ', plus the first build (up to about 10 minutes if never built) and fixtures (about 20 s)')"
[ $SECONDARY -eq 1 ] && echo "  secondary      : Slint Skia and femtovg-wgpu renderers (start-up and scroll), extra builds"
echo
echo "Leave the Mac alone while this runs: do not touch the keyboard, mouse or trackpad, do not lock"
echo "the screen, keep the display on and the lid open, close other apps, and do not put another"
echo "window over the probes. Measurement windows open on this screen and are the frontmost app."
echo
if [ $YES -eq 0 ]; then
  printf 'Press Enter to start (Ctrl+C to cancel) '
  read -r _
fi

mkdir -p "$RUNS" || die "cannot create $RES"
: > "$MANIFEST"

# Keep the display and the system awake for the whole run (no permissions needed).
caffeinate -dimu -t $((EST + 1200)) >/dev/null 2>&1 &
CAFF_PID=$!
cleanup() { kill "$CAFF_PID" 2>/dev/null; }
trap cleanup EXIT
trap 'kill $(jobs -p) 2>/dev/null; cleanup; echo; echo "Interrupted."; exit 130' INT TERM

# ------------------------------------------------------------------------------------------
# Build.
# ------------------------------------------------------------------------------------------
BUILD_LOG="$RES/build.log"
build() {
  local dir=$1; shift
  echo "  building $dir $*"
  (cd "$REPO/spikes/$dir" && cargo build --release --locked "$@") >>"$BUILD_LOG" 2>&1 || {
    tail -20 "$BUILD_LOG" >&2
    echo "cargo: $(command -v cargo), $(rustc --version 2>/dev/null)" >&2
    die "build of $dir failed (see $BUILD_LOG)"
  }
}
if [ $COLD -eq 0 ]; then
  echo "Building (release, --locked); log: $BUILD_LOG"
  command -v cargo >/dev/null 2>&1 || die "cargo not found (not on PATH, not in ~/.cargo/bin or ~/.rustup)"
  build probe-core
  build probe-gpui
  build probe-slint
  if [ $SECONDARY -eq 1 ]; then
    build probe-slint --features skia --target-dir target/skia
    build probe-slint --features femtovg-wgpu --target-dir target/wgpu
  fi
fi
[ -x "$GPUI_EXE" ] || die "$GPUI_EXE missing (run once without --cold to build)"
[ -x "$SLINT_EXE" ] || die "$SLINT_EXE missing (run once without --cold to build)"

# ------------------------------------------------------------------------------------------
# Fixtures, generated once outside the repository.
# ------------------------------------------------------------------------------------------
mkdir -p "$CACHE"
if [ ! -f "$SNAP_DATE" ] || [ ! -f "$SNAP_TOPO" ] || [ ! -f "$DIFF" ]; then
  [ -x "$FIXTURE_EXE" ] || die "probe-fixture missing: $FIXTURE_EXE"
  command -v git >/dev/null 2>&1 || die "git not found (needed once to generate the fixtures)"
  echo "Generating fixtures into $CACHE (once)"
  WORK=$(mktemp -d "$CACHE/work.XXXXXX")
  "$FIXTURE_EXE" gen-repo "$WORK/repo" >/dev/null &&
    "$FIXTURE_EXE" snapshot "$WORK/repo" -o "$SNAP_DATE" --date-order >/dev/null &&
    "$FIXTURE_EXE" snapshot "$WORK/repo" -o "$SNAP_TOPO" >/dev/null &&
    "$FIXTURE_EXE" gen-diff -o "$DIFF" >/dev/null || die "fixture generation failed"
  rm -rf "$WORK"
fi
[ -f "$SNAP_DATE" ] && [ -f "$SNAP_TOPO" ] && [ -f "$DIFF" ] || die "fixtures missing in $CACHE"

# ------------------------------------------------------------------------------------------
# Memory tool: ONE external tool for both probes.
# ------------------------------------------------------------------------------------------
MEM_TOOL=ps
fp_bytes() { /usr/bin/footprint -f bytes --noCategories "$1" 2>/dev/null | sed -n 's/.*Footprint: \([0-9][0-9]*\) B.*/\1/p' | head -1; }
if [ -x /usr/bin/footprint ]; then
  sleep 30 & TEST_PID=$!
  TEST_FP=$(fp_bytes $TEST_PID)
  kill $TEST_PID 2>/dev/null; wait $TEST_PID 2>/dev/null
  if [ -n "$TEST_FP" ]; then MEM_TOOL=footprint; fi
fi
if [ "$MEM_TOOL" = footprint ]; then
  echo "Memory: /usr/bin/footprint works without elevated rights (physical footprint, bytes)."
else
  echo "Memory: /usr/bin/footprint did NOT work here; falling back to 'ps -o rss=' (resident size)."
fi

# ------------------------------------------------------------------------------------------
# Helpers.
# ------------------------------------------------------------------------------------------
SCRUB=()
for v in $(env | sed -En 's/^((PROBE|SLINT)_[A-Za-z0-9_]*)=.*/\1/p'); do SCRUB+=(-u "$v"); done
LAUNCH='import os,sys,time; t=int(time.time()*1000); os.execv(sys.argv[1], sys.argv[1:]+["--launch-epoch-ms", str(t)])'

lock_state() {
  if ioreg -n Root -d1 2>/dev/null | grep -Eq 'IOConsoleLocked" = Yes|CGSSessionScreenIsLocked"=Yes'; then echo true; else echo false; fi
}
front_is() {  # is process $1 the frontmost application?
  local front fpid
  front=$(lsappinfo front 2>/dev/null)
  [ -n "$front" ] || { echo null; return; }
  fpid=$(lsappinfo info -only pid "$front" 2>/dev/null | sed -n 's/.*pid = \([0-9][0-9]*\).*/\1/p' | head -1)
  if [ "$fpid" = "$1" ]; then echo true; else echo false; fi
}
now_s() { date +%s; }

exe_for() {  # toolkit variant
  case "$1:$2" in
    gpui:default) echo "$GPUI_EXE" ;;
    slint:default) echo "$SLINT_EXE" ;;
    slint:skia) echo "$SKIA_EXE" ;;
    slint:femtovg-wgpu) echo "$WGPU_EXE" ;;
  esac
}

validate() {  # file scenario locked_before locked_after -> prints a reason or nothing
  local f=$1 name=$2 lb=$3 la=$4 frames exp
  if [ ! -f "$f" ]; then echo "no result file (the probe did not start or crashed)"; return; fi
  if grep -q '"error"' "$f"; then echo "the probe wrote an error result"; return; fi
  if grep -Eq '"timed_out": true' "$f"; then echo "timed out (the window never drew or was covered)"; return; fi
  if grep -Eq '"coverage_problem": true' "$f"; then echo "coverage problem (window covered, minimised or not visible)"; return; fi
  if [ "$lb" = true ] || [ "$la" = true ]; then echo "screen locked or display asleep"; return; fi
  frames=$(sed -n 's/^ *"frames": \([0-9][0-9]*\),*$/\1/p' "$f" | head -1)
  exp=$(sed -n 's/^ *"frames_expected": \([0-9.][0-9.]*\),*$/\1/p' "$f" | head -1)
  if [ "$name" != select-walk ] && [ -n "$frames" ] && [ -n "$exp" ]; then
    if awk -v f="$frames" -v e="$exp" 'BEGIN { exit !(e > 0 && f < 0.8 * e) }'; then
      echo "frames $frames below 80 percent of expected $exp"; return
    fi
  fi
}

json_str_or_null() { if [ -z "$1" ]; then printf null; else printf '"%s"' "$1"; fi; }

# run_probe toolkit variant name bench "extra" snapkey samples fg index attempt warmup phase
# Sets LAST_REASON (empty when the run is valid).
run_probe() {
  local tk=$1 var=$2 name=$3 bench=$4 extra=$5 snapkey=$6 samples=$7 fg=$8 idx=$9 att=${10} warm=${11} phase=${12}
  local exe snap tag out dir lb la pid t0 killer ec wall mem="" fgres=null s label at now
  exe=$(exe_for "$tk" "$var")
  [ "$snapkey" = topo ] && snap=$SNAP_TOPO || snap=$SNAP_DATE
  dir="$tk"; [ "$var" != default ] && dir="$tk-$var"
  mkdir -p "$RUNS/$dir"
  if [ "$warm" = 1 ]; then tag="warmup"; else tag="$name-$(printf %02d "$idx")-a$att"; fi
  out="$RUNS/$dir/$tag.json"
  local envv=()
  [ "$var" = skia ] && envv=(SLINT_BACKEND=winit-skia)
  [ "$var" = femtovg-wgpu ] && envv=(SLINT_BACKEND=winit-femtovg-wgpu)
  local secs=20 w prev=""
  for w in $extra; do [ "$prev" = "--seconds" ] && secs=$w; prev=$w; done

  lb=$(lock_state)
  # shellcheck disable=SC2086
  env ${SCRUB[@]+"${SCRUB[@]}"} ${envv[@]+"${envv[@]}"} "$PY" -c "$LAUNCH" "$exe" --snapshot "$snap" --diff "$DIFF" --bench "$bench" --out "$out" $extra >/dev/null 2>&1 &
  pid=$!
  t0=$(now_s)
  ( sleep $((secs + 90)); kill -9 $pid 2>/dev/null ) >/dev/null 2>&1 &
  killer=$!
  # Events in time order: the frontmost check, then the memory samples.
  local events=""
  [ "$fg" = 1 ] && events="fg:3"
  if [ -n "$samples" ]; then events="$events $(echo "$samples" | tr ',' ' ')"; fi
  local ev
  for ev in $events; do
    label=${ev%%:*}; at=${ev##*:}
    while [ $(( $(now_s) - t0 )) -lt "$at" ]; do
      kill -0 $pid 2>/dev/null || break
      sleep 0.2
    done
    kill -0 $pid 2>/dev/null || break
    if [ "$label" = fg ]; then
      fgres=$(front_is $pid)
    else
      local fpv rssk
      now=$(( $(now_s) - t0 ))
      fpv=""; [ "$MEM_TOOL" = footprint ] && fpv=$(fp_bytes $pid)
      rssk=$(ps -o rss= -p $pid 2>/dev/null | tr -d ' ')
      [ -n "$mem" ] && mem="$mem,"
      mem="$mem{\"t_s\":$now,\"label\":\"$label\""
      [ -n "$fpv" ] && mem="$mem,\"footprint\":$fpv"
      [ -n "$rssk" ] && mem="$mem,\"rss\":$((rssk * 1024))"
      mem="$mem}"
    fi
  done
  wait $pid 2>/dev/null; ec=$?
  pkill -P $killer 2>/dev/null; kill $killer 2>/dev/null; wait $killer 2>/dev/null
  wall=$(( $(now_s) - t0 ))
  la=$(lock_state)
  LAST_REASON=$(validate "$out" "$name" "$lb" "$la")
  if [ "$ec" = 137 ] && [ -z "$LAST_REASON" ]; then LAST_REASON="killed after the script timeout"; fi
  [ "$warm" = 1 ] && LAST_REASON=""
  printf '{"file":"runs/%s/%s.json","toolkit":"%s","variant":"%s","scenario":"%s","index":%s,"attempt":%s,"warmup":%s,"phase":"%s","exit_code":%s,"wall_s":%s,"locked_before":%s,"locked_after":%s,"frontmost_ok":%s,"discarded":%s,"mem_tool":"%s","mem":[%s]}\n' \
    "$dir" "$tag" "$tk" "$var" "$name" "$idx" "$att" "$([ "$warm" = 1 ] && echo true || echo false)" "$phase" "$ec" "$wall" "$lb" "$la" "$fgres" \
    "$(json_str_or_null "$LAST_REASON")" "$MEM_TOOL" "$mem" >> "$MANIFEST"
}

run_slot() {  # toolkit variant name bench extra snapkey samples fg index phase
  local tk=$1 var=$2 name=$3 maxatt=3 att=1
  [ $QUICK -eq 1 ] && maxatt=1
  [ $COLD -eq 1 ] && maxatt=1
  while [ $att -le $maxatt ]; do
    run_probe "$1" "$2" "$3" "$4" "$5" "$6" "$7" "$8" "$9" "$att" 0 "${10}"
    if [ -z "$LAST_REASON" ]; then
      echo "  ok       $tk$([ "$var" != default ] && echo "/$var") $name #$9 (attempt $att)"
      sleep $PAUSE
      return
    fi
    echo "  DISCARD  $tk$([ "$var" != default ] && echo "/$var") $name #$9 attempt $att: $LAST_REASON"
    sleep $PAUSE
    att=$((att + 1))
  done
  echo "  GAVE UP  $tk$([ "$var" != default ] && echo "/$var") $name #$9 after $maxatt attempt(s)"
}

other() { [ "$1" = gpui ] && echo slint || echo gpui; }

run_block() {  # variant phase first-toolkit  (the plan lines are in the PLAN array)
  local var=$1 phase=$2 first=$3 second line name bench extra reps nom snapkey samples fg i a b
  second=$(other "$first")
  [ "$var" != default ] && { first=slint; second=slint; }
  for line in "${PLAN[@]}"; do
    IFS='|' read -r name bench extra reps nom snapkey samples fg <<< "$line"
    [ -n "$name" ] || continue
    echo
    echo "== $name x $reps per toolkit$([ "$var" != default ] && echo " ($var)")"
    i=1
    while [ "$i" -le "$reps" ]; do
      if [ $((i % 2)) -eq 1 ]; then a=$first; b=$second; else a=$second; b=$first; fi
      run_slot "$a" "$var" "$name" "$bench" "$extra" "$snapkey" "$samples" "$fg" "$i" "$phase"
      if [ "$var" = default ]; then
        run_slot "$b" "$var" "$name" "$bench" "$extra" "$snapkey" "$samples" "$fg" "$i" "$phase"
      fi
      i=$((i + 1))
    done
  done
}

load_plan() {  # function name that prints the plan
  PLAN=()
  local l n
  while IFS= read -r l; do
    [ -n "$l" ] || continue
    n=${l%%|*}
    if [ -n "$ONLY" ]; then case "$ONLY" in *",$n,"*) ;; *) continue ;; esac; fi
    PLAN+=("$l")
  done < <("$1")
}

# ------------------------------------------------------------------------------------------
# machine.json
# ------------------------------------------------------------------------------------------
write_machine() {  # $1 = "start" or "end"
  LOAD="$(sysctl -n vm.loadavg 2>/dev/null)" PWR="$BATT" MEMTOOL="$MEM_TOOL" RESDIR="$RES" WHEN="$1" \
  QUICKF=$QUICK COLDF=$COLD REPO="$REPO" "$PY" - <<'PYEOF'
import json, os, re, subprocess

def sh(*cmd):
    try:
        return subprocess.check_output(cmd, stderr=subprocess.DEVNULL).decode("utf-8", "replace").strip()
    except Exception:
        return None

path = os.path.join(os.environ["RESDIR"], "machine.json")
try:
    m = json.load(open(path))
except Exception:
    m = {}
when = os.environ["WHEN"]
m["load_average_" + when] = os.environ.get("LOAD")
if when == "start":
    hw = sh("system_profiler", "SPHardwareDataType") or ""
    disp = sh("system_profiler", "SPDisplaysDataType") or ""
    def grab(text, key):
        mt = re.search(r"^\s*" + re.escape(key) + r":\s*(.+)$", text, re.M)
        return mt.group(1).strip() if mt else None
    hz = re.search(r"([0-9]+(?:\.[0-9]+)?)\s*Hz", disp)
    repo = os.environ["REPO"]
    def lock_version(crate, name):
        try:
            t = open(os.path.join(repo, "spikes", crate, "Cargo.lock")).read()
            mt = re.search(r'name = "%s"\nversion = "([^"]+)"' % re.escape(name), t)
            return mt.group(1) if mt else None
        except Exception:
            return None
    m.update({
        "kind": "mac",
        "model": grab(hw, "Model Name"),
        "model_identifier": grab(hw, "Model Identifier"),
        "chip": grab(hw, "Chip"),
        "macos_version": (sh("sw_vers", "-productVersion") or "") + " (" + (sh("sw_vers", "-buildVersion") or "") + ")",
        "cpu": sh("sysctl", "-n", "machdep.cpu.brand_string"),
        "cpu_count": sh("sysctl", "-n", "hw.ncpu"),
        "memory_bytes": int(sh("sysctl", "-n", "hw.memsize") or 0),
        "display": grab(disp, "Resolution"),
        "display_refresh_hz": float(hz.group(1)) if hz else None,
        "display_refresh_note": None if hz else "macOS does not report it here; the probes report the refresh rate themselves (refresh_hz)",
        "power": os.environ.get("PWR"),
        "power_source": "mains" if "AC Power" in (os.environ.get("PWR") or "") else "battery",
        "git_version": sh("git", "--version"),
        "rustc": sh("rustc", "--version"),
        "toolkit_versions": {
            "gpui": "git zed-industries/zed@7ac54b354902618be46dccf90c06edffdf0b87dd (gpui_platform 0.1.0)",
            "slint": lock_version("probe-slint", "slint"),
        },
        "repository_commit": sh("git", "-C", repo, "rev-parse", "HEAD"),
        "repository_dirty_files_under_spikes": len((sh("git", "-C", repo, "status", "--porcelain", "spikes") or "").splitlines()),
        "memory_tool": os.environ.get("MEMTOOL"),
        "memory_tool_note": "physical footprint from /usr/bin/footprint" if os.environ.get("MEMTOOL") == "footprint" else "FALLBACK: ps -o rss= (resident size); footprint did not work",
        "quick": os.environ.get("QUICKF") == "1",
        "cold": os.environ.get("COLDF") == "1",
    })
json.dump(m, open(path, "w"), indent=2)
PYEOF
}
write_machine start

# ------------------------------------------------------------------------------------------
# Run.
# ------------------------------------------------------------------------------------------
if [ $COLD -eq 0 ]; then
  echo
  echo "Warm-up: one start-up of each toolkit (not part of the statistics)"
  for tk in gpui slint; do
    run_probe "$tk" default startup startup "" date "" 0 0 1 1 warmup
    echo "  warm-up $tk: ${LAST_REASON:-ok}"
    sleep $PAUSE
  done
fi

PHASE=main; [ $COLD -eq 1 ] && PHASE=cold
load_plan plan_main
run_block default "$PHASE" "$FIRST"

if [ $SECONDARY -eq 1 ] && [ $COLD -eq 0 ]; then
  for var in skia femtovg-wgpu; do
    echo
    echo "SECONDARY renderer block: slint / $var"
    run_probe slint "$var" startup startup "" date "" 0 0 1 1 secondary
    echo "  warm-up slint/$var: ${LAST_REASON:-ok}"
    sleep $PAUSE
    load_plan plan_secondary
    run_block "$var" secondary slint
  done
fi

write_machine end
echo
echo "--------------------------------------------------------------------------"
echo "Results folder: $RES"
echo "Summary (analyze.py):"
echo
"$PY" "$HERE/analyze.py" "$RES"
echo "--------------------------------------------------------------------------"
