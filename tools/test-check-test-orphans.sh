#!/bin/sh
# Tests of `tools/check-test-orphans.sh`, which has to count only the leftovers of finished test
# runs: a fixture whose test binary is still alive belongs to a run that is going on, perhaps
# another agent's on the same machine, and is no orphan.
#   usage: tools/test-check-test-orphans.sh
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/check-orphans-test.XXXXXX")
failed=0
decoy=""
cleanup() {
    [ -n "$decoy" ] && kill "$decoy" 2>/dev/null
    rm -rf "$work"
}
trap cleanup EXIT

# A long-lived process whose command line looks like a fixture of the test binary `pid`.
start_decoy() {
    folder="$work/gitmedussa-test-$1-decoy"
    mkdir -p "$folder"
    # A script, not a copy of a system program (macOS kills a copied program: its signature no
    # longer fits). Its command line, `sh <folder>/fake-git`, holds the folder's name.
    printf 'while :; do sleep 1; done\n' >"$folder/fake-git"
    sh "$folder/fake-git" &
    decoy=$!
}

stop_decoy() {
    kill "$decoy" 2>/dev/null
    wait "$decoy" 2>/dev/null
    decoy=""
}

expect() { # expect <name> <wanted exit status> <got>
    if [ "$2" -ne "$3" ]; then
        echo "FAIL: $1: wanted exit status $2, got $3" >&2
        failed=1
    else
        echo "ok: $1"
    fi
}

# A fixture whose test binary is alive (this script stands in for it): not an orphan.
start_decoy $$
sleep 1 # the process must be started for pgrep to see it
"$here/check-test-orphans.sh" 1 >/dev/null 2>&1
expect "a fixture of a live test run is not an orphan" 0 $?
stop_decoy

# A fixture whose test binary is gone: an orphan. A process id that is certainly dead: one that
# just ended.
sh -c 'exit 0' &
gone=$!
wait "$gone"
start_decoy "$gone"
sleep 1
"$here/check-test-orphans.sh" 1 >/dev/null 2>&1
expect "a fixture of a finished test run is an orphan" 1 $?
stop_decoy

# Nothing left: it passes.
"$here/check-test-orphans.sh" 1 >/dev/null 2>&1
expect "nothing left passes" 0 $?

exit "$failed"
