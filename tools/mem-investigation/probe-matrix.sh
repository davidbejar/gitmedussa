#!/bin/bash
# Scratch: runs the headless probe once per memory option and prints the footprint lines.
#   tools/mem-investigation/probe-matrix.sh load <synthetic-100k copy> [refreshes]
#   tools/mem-investigation/probe-matrix.sh diff <scratch folder> [cycles]
# Build first: (cd tools/mem-investigation/probe && cargo build --release), and for mimalloc
# also: cargo build --release --features mimalloc --target-dir target-mimalloc
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
P=$HERE/probe/target/release/mem-probe
PM=$HERE/probe/target-mimalloc/release/mem-probe
WHAT=$1; ARG=$2; N=${3:-10}
run() { echo "################ $*"; env "$@" | grep -v "^    size"; }
run ALLOC=system "$P" "$WHAT" "$ARG" "$N"
run ALLOC=system RELIEF=1 "$P" "$WHAT" "$ARG" "$N"
run ALLOC=zone "$P" "$WHAT" "$ARG" "$N"
run ALLOC=zone-destroy "$P" "$WHAT" "$ARG" "$N"
run ALLOC=arena "$P" "$WHAT" "$ARG" "$N"
run ALLOC=mmap MMAP_MIN=65536 "$P" "$WHAT" "$ARG" "$N"
[ -x "$PM" ] && run ALLOC=system "$PM" "$WHAT" "$ARG" "$N"
if [ "$WHAT" = load ]; then
  run ALLOC=system BATCH=512 "$P" "$WHAT" "$ARG" "$N"
  run ALLOC=system BATCH=100000 "$P" "$WHAT" "$ARG" "$N"
fi
