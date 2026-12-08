#!/bin/bash
# Scratch measurement tool of the memory investigation (iteration 3, package A). Not a gate run.
#
#   tools/mem-investigation/idle-refresh.sh BIN DATASET OUT [REFRESHES] [KIND]
#
# Starts the product's own bench mode (`--bench idle` on DATASET, a synthetic-100k copy made by
# tools/bench/prepare-dataset.sh --dir ...), then records the physical footprint (the gate's tool,
# `footprint -f bytes`) at rest, then after each automatic refresh that reads the history. A
# refresh is caused by a change on disk in DATASET:
#   KIND=branch  a new branch at an existing commit (refs change: the history is compared, the
#                rows are the same, only the labels change). The default.
#   KIND=commit  a new empty commit on main (the history differs: the graph is rebuilt).
# DATASET is written to (branches or commits): never point it at a repository you care about.
# Each refresh is confirmed by seeing a `git log` child of the product. Memory only: timings on a
# busy machine mean nothing. Prints one line per sample and writes vmmap summaries to OUT.
set -u
BIN=$1; DATA=$2; OUT=$3; N=${4:-5}; KIND=${5:-branch}
mkdir -p "$OUT"
fp() { /usr/bin/footprint -f bytes --noCategories "$1" 2>/dev/null | awk '/phys_footprint:/ {print $2; exit}'; }
mb() { awk -v b="$1" 'BEGIN { printf "%.1f", b / 1e6 }'; }
T0=$(date +%s)
NS=0
# One reading: the gate's figure, then from the same tool's categories the graphics surfaces
# (IOSurface: the window's drawables), the GPU driver memory and the malloc regions (all
# "Malloc ..." categories), dirty plus compressed bytes as `footprint` counts them.
sample() {  # label
  NS=$((NS + 1))
  local f="$OUT/footprint-$(printf %02d $NS).txt"
  /usr/bin/footprint -f bytes "$PID" >"$f" 2>/dev/null
  local b; b=$(awk '/phys_footprint:/ {print $2; exit}' "$f")
  local parts; parts=$(awk '
    $2 == "B" && $4 == "B" && $6 == "B" {
      cat = ""; for (i = 8; i <= NF; i++) cat = cat (i > 8 ? " " : "") $i
      if (cat == "IOSurface") io += $1
      else if (cat ~ /^IOAccelerator/) acc += $1
      else if (cat ~ /^Malloc/) mal += $1
    }
    END { printf "iosurface=%.1fMB ioaccel=%.1fMB malloc=%.1fMB", io/1e6, acc/1e6, mal/1e6 }' "$f")
  echo "t=$(( $(date +%s) - T0 ))s $1 footprint=$(mb "${b:-0}")MB $parts locked=$(locked)"
}
vm() { /usr/bin/vmmap --summary "$PID" >"$OUT/vmmap-$1.txt" 2>/dev/null; }

locked() { ioreg -n Root -d1 2>/dev/null | grep -Eq 'IOConsoleLocked" = Yes|CGSSessionScreenIsLocked"=Yes' && echo yes || echo no; }
# GPUI draws nothing and a refresh never runs while the screen is locked: wait for it.
until [ "$(locked)" = no ]; do sleep 10; done
env -u GITMEDUSSA_DEBUG "$BIN" --bench idle --repo "$DATA" --dataset synthetic-100k \
  --seconds 900 --out "$OUT/idle-result.json" </dev/null >/dev/null 2>"$OUT/stderr.txt" &
PID=$!
trap 'kill $PID 2>/dev/null' EXIT
sleep 25; sample "rest-25s(gate-point)"
sleep 10; sample "rest-35s"; vm rest

# Waits up to 20 s for a `git log` child of the product; prints whether one was seen.
saw_log() {
  local i
  for i in $(seq 1 500); do
    if pgrep -P "$PID" -f " log " >/dev/null 2>&1; then
      echo yes; return
    fi
    sleep 0.02
  done
  echo no
}

for r in $(seq 1 "$N"); do
  if [ "$KIND" = commit ]; then
    git -C "$DATA" -c user.name=probe -c user.email=probe@example.invalid \
      commit -q --allow-empty -m "probe $r $$"
  else
    git -C "$DATA" branch "mem-probe-$$-$r" "HEAD~$((r * 7))"
  fi
  seen=$(saw_log)
  sleep 5; sample "refresh-$r(git-log-seen=$seen)+5s"
  sleep 10; sample "refresh-$r+15s"
  [ "$r" -eq 1 ] && { sleep 15; sample "refresh-1+30s"; vm refresh1; }
done
sleep 20; sample "after-all-refreshes+20s"
sleep 20; sample "after-all-refreshes+40s"; vm end
