#!/bin/bash
# Scratch measurement tool of the memory investigation (iteration 3, package A). Not a gate run.
#
#   [MEMPROBE_MMAP_MIN=n] tools/mem-investigation/diff-app.sh BIN DIFF-DATASET OUT [SETTLE_S] [CYCLES]
#
# Runs the product's own `--bench diff` (BIN must be the scratch build of this branch, which reads
# MEMPROBE_DIFF_SETTLE_S and MEMPROBE_DIFF_CYCLES) on DIFF-DATASET (made by
# tools/bench/prepare-dataset.sh --diff-fixtures). Its memory cycles then rest SETTLE_S seconds
# (default 25) before each reading, so the "closed" readings in the result are taken that long
# after the large diff was closed. Meanwhile the footprint and its graphics and malloc categories
# are sampled from outside every 5 s, so that a new window drawable is not taken for memory the
# allocator keeps. Waits for an unlocked screen. Memory only: the timings of the result are
# worthless on a busy machine and are not reported.
set -u
BIN=$1; DATA=$2; OUT=$3; SETTLE=${4:-25}; CYCLES=${5:-3}
mkdir -p "$OUT"
locked() { ioreg -n Root -d1 2>/dev/null | grep -Eq 'IOConsoleLocked" = Yes|CGSSessionScreenIsLocked"=Yes' && echo yes || echo no; }
until [ "$(locked)" = no ]; do sleep 10; done
T0=$(date +%s)
env -u GITMEDUSSA_DEBUG MEMPROBE_DIFF_SETTLE_S="$SETTLE" MEMPROBE_DIFF_CYCLES="$CYCLES" \
  "$BIN" --bench diff --repo "$DATA" --dataset synthetic-100k-diff --out "$OUT/diff.json" \
  </dev/null >/dev/null 2>"$OUT/stderr.txt" &
PID=$!
while kill -0 "$PID" 2>/dev/null; do
  /usr/bin/footprint -f bytes "$PID" 2>/dev/null | awk -v t="$(( $(date +%s) - T0 ))" -v l="$(locked)" '
    /phys_footprint:/ { total = $2 }
    $2 == "B" && $4 == "B" && $6 == "B" {
      cat = ""; for (i = 8; i <= NF; i++) cat = cat (i > 8 ? " " : "") $i
      if (cat == "IOSurface") io += $1
      else if (cat ~ /^IOAccelerator/) acc += $1
      else if (cat ~ /^Malloc/) mal += $1
    }
    END { if (total) printf "t=%ss footprint=%.1fMB iosurface=%.1fMB ioaccel=%.1fMB malloc=%.1fMB locked=%s\n", t, total/1e6, io/1e6, acc/1e6, mal/1e6, l }'
  sleep 5
done
wait "$PID"; echo "exit=$?"
grep -oE '"(status|footprint_[a-z]*_bytes|settle_ms|diff_cycles|window_[a-z]*)": *(\[[^]]*\]|[^,}]*)' "$OUT/diff.json"
