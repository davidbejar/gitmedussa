#!/usr/bin/env bash
# Idle measurement on macOS. Usage: measure-idle.sh BINDIR REPO OUTDIR [SECONDS] [RUNS]
# BINDIR holds the three release binaries: probe-baseline, probe-notify-backend, probe-native-backend.
# Every configuration is started RUNS times, all at once, then sampled early and late.
# Output: OUTDIR/idle.tsv (one row per run) and OUTDIR/<config>-<run>.{out,time}.
set -u
BIN=$1; REPO=$2; OUT=$3; SECS=${4:-60}; RUNS=${5:-3}
mkdir -p "$OUT"
# name|binary|mode|latency_ms
CONFIGS="baseline|probe-baseline|linked|0
notify-linked|probe-notify-backend|linked|0
notify-watch|probe-notify-backend|watch|0
native-linked|probe-native-backend|linked|0
native-watch|probe-native-backend|watch|0
notify-watch-50ms|probe-notify-backend|watch|50
native-watch-50ms|probe-native-backend|watch|50"

fp_kb() { # physical footprint in KB of a pid
  footprint "$1" 2>/dev/null | awk '/Footprint: [0-9]/ { for (i = 1; i < NF; i++) if ($i == "Footprint:") { v = $(i+1); u = $(i+2) } if (u == "MB") v *= 1024; else if (u == "GB") v *= 1048576; else if (u == "bytes" || u == "B") v /= 1024; printf "%d", v; exit }'
}
threads() { echo $(( $(ps -M -p "$1" | wc -l) - 1 )); }
rss_kb() { ps -o rss= -p "$1" | tr -d ' '; }

while IFS='|' read -r name bin mode lat; do
  for r in $(seq "$RUNS"); do
    /usr/bin/time -l "$BIN/$bin" "$mode" "$REPO" --seconds "$SECS" --latency-ms "$lat" \
      > "$OUT/$name-$r.out" 2> "$OUT/$name-$r.time" &
  done
done <<< "$CONFIGS"
sleep 3
sample() { # sample LABEL
  while IFS='|' read -r name bin mode lat; do
    for r in $(seq "$RUNS"); do
      pid=$(sed -n 's/^started pid=\([0-9]*\).*/\1/p' "$OUT/$name-$r.out")
      [ -n "$pid" ] || continue
      printf '%s\t%s\t%s\t%s\t%s\t%s\n' "$1" "$name" "$r" "$(fp_kb "$pid")" "$(rss_kb "$pid")" "$(threads "$pid")"
    done
  done <<< "$CONFIGS"
}
{ printf 'when\tconfig\trun\tfootprint_kb\trss_kb\tthreads\n'; sample early; } > "$OUT/idle.tsv"
sleep $(( SECS - 12 ))
sample late >> "$OUT/idle.tsv"
wait
echo done
