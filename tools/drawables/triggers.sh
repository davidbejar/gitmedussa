#!/bin/bash
# Scratch tool of the drawables investigation (iteration 3, package I). Never merged.
#
#   tools/drawables/triggers.sh BIN PRISTINE RW OUTDIR ROUNDS [CANDIDATE ...]
#
# Each round launches the probe once per candidate (round robin, so slow changes of the machine
# spread over all candidates). Each launch rests 12 s after the load, samples, runs the trigger,
# samples 3 s and 33 s later. PRISTINE is never written; RW receives the git changes of the
# refresh candidates.
set -u
BIN=$1; PRIS=$2; RW=$3; OUT=$4; ROUNDS=$5; shift 5
HERE=$(cd "$(dirname "$0")" && pwd)
seq_of() {
  case $1 in
    control) echo "rest:1" ;;
    refresh600) echo "refresh:600" ;;
    scroll10) echo "scroll:10" ;;
    jank30) echo "jank:30:30" ;;
    jank100) echo "jank:100:10" ;;
    double20) echo "double:20" ;;
    heavy) echo "heavy:60:20" ;;
    resize) echo "resize:1200:760;rest:2;resize:1280:800" ;;
    minimize) echo "minimize;rest:4;deminiaturize;rest:2" ;;
    hide) echo "hide;rest:4;unhide;rest:2" ;;
    key2) echo "key2" ;;
    occlude) echo "occlude:4" ;;
    branch|commit) echo "mark:go1;rest:5" ;;
    *) echo "unknown candidate $1" >&2; exit 2 ;;
  esac
}
CANDS=("$@")
[ ${#CANDS[@]} -eq 0 ] && CANDS=(control refresh600 scroll10 jank30 jank100 double20 heavy resize minimize hide key2 occlude branch commit)
mkdir -p "$OUT"
for r in $(seq 1 "$ROUNDS"); do
  for c in "${CANDS[@]}"; do
    s="rest:12;sample:before;$(seq_of "$c");rest:3;sample:after;rest:30;sample:after+30"
    data=$PRIS; kind=branch
    case $c in branch) data=$RW ;; commit) data=$RW; kind=commit ;; esac
    f="$OUT/$c-$r.txt"
    "$HERE/run-seq.sh" "$BIN" "$data" "$f" 75 "$s" "$kind"
    b=$(grep '^SAMPLE before ' "$f" | grep -o 'iosurface=[0-9.]*MB')
    a=$(grep '^SAMPLE after ' "$f" | grep -o 'iosurface=[0-9.]*MB')
    a30=$(grep '^SAMPLE after+30 ' "$f" | grep -o 'iosurface=[0-9.]*MB')
    fr=$(grep -E '^SAMPLE (before|after\+30) ' "$f" | grep -o 'frames=[0-9]*' | tr '\n' ' ')
    lk=$(grep -o 'locked=[a-z]*' "$f" | sort | uniq -c | tr '\n' ' ')
    echo "$c round $r: before $b, after $a, after+30 $a30, $fr; $lk; $(tail -1 "$f")"
  done
done
