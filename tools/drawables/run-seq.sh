#!/bin/bash
# Scratch tool of the drawables investigation (iteration 3, package I). Never merged.
#
#   tools/drawables/run-seq.sh BIN DATASET OUTFILE SECONDS SEQ [GITKIND]
#
# Runs the probe binary's `--bench idle` on DATASET with DRAWABLES_SEQ=SEQ and DRAWABLES_TICK=1 (a line a second),
# and waits for it. Every `mark:goN` step of SEQ makes one change in DATASET (GITKIND: branch,
# a new branch at an older commit, the default; commit, a new empty commit on main), which the
# product's watcher turns into an automatic refresh. DATASET is written to when SEQ has marks.
# Waits first for an unlocked screen. The probe's lines go to OUTFILE.
set -u
BIN=$1; DATA=$2; OUT=$3; SECS=$4; SEQ=$5; KIND=${6:-branch}
locked() { ioreg -n Root -d1 2>/dev/null | grep -Eq 'IOConsoleLocked" = Yes|CGSSessionScreenIsLocked"=Yes' && echo yes || echo no; }
until [ "$(locked)" = no ]; do
    [ "$(date +%s)" -gt "${DEADLINE:-9999999999}" ] && { echo "DEADLINE: the screen stayed locked"; exit 9; }
    sleep 10
  done
: >"$OUT"
DRAWABLES_TICK=${DRAWABLES_TICK:-1} DRAWABLES_SEQ="$SEQ" env -u GITMEDUSSA_DEBUG "$BIN" --bench idle \
  --repo "$DATA" --dataset synthetic-100k --seconds "$SECS" --out "$OUT.json" </dev/null >/dev/null 2>"$OUT" &
PID=$!
seen=0
while kill -0 "$PID" 2>/dev/null; do
  n=$(grep -c '^MARK go' "$OUT")
  while [ "$seen" -lt "$n" ]; do
    seen=$((seen + 1))
    if [ "$KIND" = commit ]; then
      git -C "$DATA" -c user.name=probe -c user.email=probe@example.invalid \
        commit -q --allow-empty -m "probe $seen $$"
    else
      git -C "$DATA" branch "dprobe-$$-$seen" "HEAD~$((seen * 7))"
    fi
    echo "GIT change $seen ($KIND) at $(date +%s)" >>"$OUT"
  done
  sleep 0.1
done
wait "$PID"; echo "EXIT $? locked_after=$(locked)" >>"$OUT"
