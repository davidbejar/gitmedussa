#!/usr/bin/env bash
# Burst test on macOS. Usage: measure-burst.sh BINDIR REPO OUTDIR [FILES] [RUNS]
# REPO must be a throwaway repository (the burst creates and deletes FILES files in REPO/burst).
# In each run all four watcher configurations watch REPO at once, a separate process makes the burst,
# and each watcher prints its counts when its time is up.
set -u
BIN=$1; REPO=$2; OUT=$3; FILES=${4:-10000}; RUNS=${5:-3}
mkdir -p "$OUT"
CONFIGS="notify-0ms|probe-notify-backend|0
native-0ms|probe-native-backend|0
notify-50ms|probe-notify-backend|50
native-50ms|probe-native-backend|50"
for r in $(seq "$RUNS"); do
  while IFS='|' read -r name bin lat; do
    /usr/bin/time -l "$BIN/$bin" watch "$REPO" --seconds 25 --latency-ms "$lat" \
      > "$OUT/$name-$r.out" 2> "$OUT/$name-$r.time" &
  done <<< "$CONFIGS"
  sleep 3
  "$BIN/probe-baseline" burst "$REPO" "$FILES" > "$OUT/burst-$r.out"
  wait
done
printf 'config\trun\tevents\trescans\terrors\tpeak_footprint_kb\tcycles\tinstructions\n' > "$OUT/burst.tsv"
for r in $(seq "$RUNS"); do
  while IFS='|' read -r name bin lat; do
    res=$(sed -n 's/^result //p' "$OUT/$name-$r.out")
    ev=$(echo "$res" | sed -n 's/.*events=\([0-9]*\).*/\1/p')
    rs=$(echo "$res" | sed -n 's/.*rescans=\([0-9]*\).*/\1/p')
    er=$(echo "$res" | sed -n 's/.*errors=\([0-9]*\).*/\1/p')
    pk=$(awk '/peak memory footprint/ { printf "%d", $1 / 1024 }' "$OUT/$name-$r.time")
    cy=$(awk '/cycles elapsed/ { print $1 }' "$OUT/$name-$r.time")
    ins=$(awk '/instructions retired/ { print $1 }' "$OUT/$name-$r.time")
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$name" "$r" "$ev" "$rs" "$er" "$pk" "$cy" "$ins" >> "$OUT/burst.tsv"
  done <<< "$CONFIGS"
done
cat "$OUT/burst.tsv"
