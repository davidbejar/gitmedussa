#!/bin/bash
# Scratch: the loader options over many refreshes, to see whether the step levels off.
#   tools/mem-investigation/probe-plateau.sh <synthetic-100k copy> [refreshes]
# Prints, per option, the footprint after the first load, after refreshes 1, 5, 10, 20 and the
# last, and 20 s after the last.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
P=$HERE/probe/target/release/mem-probe
DATA=$1; N=${2:-30}
run() {
  echo "################ $*"
  env SETTLE=1 WAIT=20 "$@" "$P" load "$DATA" "$N" |
    grep -E "first load, rested|refresh (1|5|10|20|$N), rested|rest 20 s|NOT|refresh 1: (zone|arena)|refresh 1: same"
}
run ALLOC=system
run ALLOC=system BATCH=512
run ALLOC=system BATCH=1024
run ALLOC=system BATCH=2048
run ALLOC=mmap MMAP_MIN=65536
run ALLOC=zone-refresh
run ALLOC=zone-destroy
run ALLOC=arena
