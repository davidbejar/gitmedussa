#!/bin/bash
# Scratch tool of the drawables investigation (iteration 3, package I). Never merged.
#
#   tools/drawables/gate-rest.sh BIN DATASET OUTDIR LAUNCHES
#
# The idle gate's conditions: `--bench idle` on an unchanged synthetic-100k, nothing done to the
# window, the footprint sampled from outside 25 s after launch (the gate's point), then the
# IOSurface region count with vmmap, and again at 35 s. The screen lock state is read before the
# launch, at each sample and at the end; a launch that is not `ok` or saw a locked screen is
# marked VOID. Prints one line per launch.
set -u
BIN=$1; DATA=$2; OUT=$3; N=$4
mkdir -p "$OUT"
locked() { ioreg -n Root -d1 2>/dev/null | grep -Eq 'IOConsoleLocked" = Yes|CGSSessionScreenIsLocked"=Yes' && echo yes || echo no; }
cats() {  # pid file
  /usr/bin/footprint -f bytes "$1" >"$2" 2>/dev/null
  awk '/phys_footprint:/ { t = $2 }
    $2 == "B" && $4 == "B" && $6 == "B" {
      c = ""; for (i = 8; i <= NF; i++) c = c (i > 8 ? " " : "") $i
      if (c == "IOSurface") io += $1
    }
    END { printf "footprint=%.1fMB iosurface=%.1fMB", t / 1e6, io / 1e6 }' "$2"
}
regions() { /usr/bin/vmmap --summary "$1" 2>/dev/null | awk '/^IOSurface / { print $NF }'; }
for i in $(seq 1 "$N"); do
  until [ "$(locked)" = no ]; do sleep 10; done
  env -u GITMEDUSSA_DEBUG -u DRAWABLES_SEQ -u DRAWABLES_MAX -u DRAWABLES_TICK "$BIN" --bench idle \
    --repo "$DATA" --dataset synthetic-100k --seconds 40 --out "$OUT/idle-$i.json" \
    </dev/null >/dev/null 2>"$OUT/stderr-$i.txt" &
  PID=$!
  sleep 25; l1=$(locked); a=$(cats "$PID" "$OUT/fp-$i-25.txt"); ra=$(regions "$PID")
  sleep 10; l2=$(locked); b=$(cats "$PID" "$OUT/fp-$i-35.txt"); rb=$(regions "$PID")
  wait "$PID"; code=$?
  st=$(grep -o '"status": *"[a-z-]*"' "$OUT/idle-$i.json" 2>/dev/null | grep -o '"[a-z-]*"$')
  void=""; { [ "$code" != 0 ] || [ "$l1$l2" != nono ] || [ "$st" != '"ok"' ]; } && void=" VOID"
  echo "launch $i: 25s $a regions=$ra locked=$l1 | 35s $b regions=$rb locked=$l2 | exit=$code status=$st$void"
done
