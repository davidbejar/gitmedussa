#!/bin/bash
# Scratch tool of the drawables investigation (iteration 3, package I). Never merged.
#
#   tools/drawables/scroll-ab.sh BIN DATASET OUTDIR PAIRS SECONDS
#
# PAIRS pairs of the product's `--bench scroll` for SECONDS seconds, alternating the layer's
# maximum drawable count (DRAWABLES_MAX) between 3 and 2, the order flipped every pair. The
# IOSurface bytes are read from outside in the middle of each run. Frame
# figures: tools/drawables/frames.py on the result files.
set -u
BIN=$1; DATA=$2; OUT=$3; PAIRS=$4; SECS=$5
mkdir -p "$OUT"
locked() { ioreg -n Root -d1 2>/dev/null | grep -Eq 'IOConsoleLocked" = Yes|CGSSessionScreenIsLocked"=Yes' && echo yes || echo no; }
one() {  # max label
  until [ "$(locked)" = no ]; do
    [ "$(date +%s)" -gt "${DEADLINE:-9999999999}" ] && { echo "DEADLINE: the screen stayed locked"; exit 9; }
    sleep 10
  done
  DRAWABLES_MAX=$1 env -u GITMEDUSSA_DEBUG -u DRAWABLES_SEQ -u DRAWABLES_TICK "$BIN" --bench scroll \
    --repo "$DATA" --dataset synthetic-100k --seconds "$SECS" --out "$OUT/$2.json" \
    </dev/null >/dev/null 2>"$OUT/$2.err" &
  local pid=$! half=$((SECS / 2 + 3))
  sleep "$half"
  local io; io=$(/usr/bin/footprint -f bytes "$pid" 2>/dev/null | awk '$2 == "B" && $NF == "IOSurface" { s += $1 } END { printf "%.1f", s / 1e6 }')
  wait "$pid"; local code=$?
  local wp; wp=$(grep -o '"window_problem": *[^,}]*' "$OUT/$2.json" 2>/dev/null)
  local nd; nd=$(grep -c "failed to retrieve next drawable" "$OUT/$2.err")
  echo "$2 max=$1 exit=$code $wp next_drawable_failures=$nd iosurface_mid=${io}MB locked_end=$(locked) load=$(sysctl -n vm.loadavg | awk '{print $2}')"
}
for p in $(seq 1 "$PAIRS"); do
  if [ $((p % 2)) -eq 1 ]; then one 3 "max3-$p"; one 2 "max2-$p"; else one 2 "max2-$p"; one 3 "max3-$p"; fi
done
