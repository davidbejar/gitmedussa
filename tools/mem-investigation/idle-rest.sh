#!/bin/bash
# Scratch measurement tool of the memory investigation (iteration 3, package A). Not a gate run.
#
#   tools/mem-investigation/idle-rest.sh BIN DATASET OUT [LAUNCHES]
#
# LAUNCHES (default 3) launches of the product's own `--bench idle` on DATASET (an unchanged
# synthetic-100k made by tools/bench/prepare-dataset.sh), each for 40 s. The gate's sample point is
# 25 s after launch; a second sample is taken at 35 s. Each sample records the physical footprint
# and, from the same `footprint` report, the graphics surfaces (IOSurface), GPU driver memory and
# malloc regions. Launches wait for an unlocked screen (GPUI draws nothing while it is locked) and
# say whether it stayed unlocked. Memory only.
set -u
BIN=$1; DATA=$2; OUT=$3; N=${4:-3}
mkdir -p "$OUT"
locked() { ioreg -n Root -d1 2>/dev/null | grep -Eq 'IOConsoleLocked" = Yes|CGSSessionScreenIsLocked"=Yes' && echo yes || echo no; }
sample() {  # pid label file
  /usr/bin/footprint -f bytes "$1" >"$3" 2>/dev/null
  awk -v label="$2" '
    /phys_footprint:/ { total = $2 }
    $2 == "B" && $4 == "B" && $6 == "B" {
      cat = ""; for (i = 8; i <= NF; i++) cat = cat (i > 8 ? " " : "") $i
      if (cat == "IOSurface") io += $1
      else if (cat ~ /^IOAccelerator/) acc += $1
      else if (cat ~ /^Malloc/) mal += $1
    }
    END { printf "%s footprint=%.1fMB iosurface=%.1fMB ioaccel=%.1fMB malloc=%.1fMB\n", label, total/1e6, io/1e6, acc/1e6, mal/1e6 }' "$3"
}
for i in $(seq 1 "$N"); do
  until [ "$(locked)" = no ]; do sleep 10; done
  env -u GITMEDUSSA_DEBUG "$BIN" --bench idle --repo "$DATA" --dataset synthetic-100k \
    --seconds 40 --out "$OUT/idle-$i.json" </dev/null >/dev/null 2>"$OUT/stderr-$i.txt" &
  PID=$!
  sleep 25; a=$(sample "$PID" "launch-$i at 25s (gate point)" "$OUT/footprint-$i-25s.txt")
  sleep 10; b=$(sample "$PID" "launch-$i at 35s" "$OUT/footprint-$i-35s.txt")
  wait "$PID"; code=$?
  echo "$a"; echo "$b"
  echo "launch-$i exit=$code locked_after=$(locked) window: $(grep -o '"window_[a-z]*": *[^,}]*' "$OUT/idle-$i.json" 2>/dev/null | tr '\n' ' ')"
done
