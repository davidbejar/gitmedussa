#!/bin/bash
# Scratch tool of the drawables investigation (iteration 3, package I). Never merged.
#
#   tools/drawables/queue.sh BIN PRISTINE RW OUTDIR HOURS
#
# The whole measurement queue, unattended: a dose check of the triggers, the gate at rest (12
# launches), one round of every trigger, six refreshes a launch (3 branch, 3 commit), the scroll
# comparison of 2 and 3 drawables, then a long ticked idle run that may see a natural lock.
# Every wait for an unlocked screen gives up HOURS after the start.
set -u
BIN=$1; PRIS=$2; RW=$3; OUT=$4; HOURS=$5
HERE=$(cd "$(dirname "$0")" && pwd)
export DEADLINE=$(( $(date +%s) + HOURS * 3600 ))
mkdir -p "$OUT"
echo "== dose $(date +%H:%M)"
"$HERE/run-seq.sh" "$BIN" "$PRIS" "$OUT/dose.txt" 60 \
  "rest:5;sample:a;double:5;rest:1;sample:b;heavy:60:20;rest:1;sample:c;refresh:10;rest:1;sample:d"
grep -v '^TICK' "$OUT/dose.txt"
echo "== gate at rest $(date +%H:%M)"
"$HERE/gate-rest.sh" "$BIN" "$PRIS" "$OUT/gate" 12
echo "== triggers $(date +%H:%M)"
"$HERE/triggers.sh" "$BIN" "$PRIS" "$RW" "$OUT/trig" 1
echo "== six refreshes a launch $(date +%H:%M)"
S="rest:12;sample:rest"
for i in 1 2 3 4 5 6; do S="$S;mark:go$i;rest:2;sample:r$i+2s;rest:6;sample:r$i+8s"; done
for k in branch commit; do for n in 1 2 3; do
  "$HERE/run-seq.sh" "$BIN" "$RW" "$OUT/six-$k-$n.txt" 80 "$S" "$k"
  echo "six $k $n: $(grep '^SAMPLE' "$OUT/six-$k-$n.txt" | grep -o 'iosurface=[0-9.]*' | cut -d= -f2 | tr '\n' ' ') $(tail -1 "$OUT/six-$k-$n.txt")"
done; done
echo "== scroll 3 against 2 $(date +%H:%M)"
"$HERE/scroll-ab.sh" "$BIN" "$PRIS" "$OUT/scroll" 4 30
python3 -I "$HERE/frames.py" "$OUT"/scroll/*.json
echo "== long idle $(date +%H:%M)"
L="rest:5;sample:start"
for i in $(seq 1 40); do L="$L;rest:60;sample:m$i"; done
DRAWABLES_TICK=10 "$HERE/run-seq.sh" "$BIN" "$PRIS" "$OUT/long.txt" 2500 "$L"
grep '^SAMPLE' "$OUT/long.txt" | awk '{print $2, $3, $5, $6, $7, $NF}'
echo "== queue done $(date +%H:%M)"
