#!/bin/sh
# Fails if a test run left a fake `git` of the core crate's tests (or a process it started)
# running. The fakes live in `$TMPDIR/gitmedussa-test-<pid>-...` and
# `$TMPDIR/gitmedussa-compute-<pid>-...`. They end by themselves once their parent is gone, so
# the check waits a few seconds for stragglers before it counts. Unix only (needs pgrep).
#
# Run it right after `cargo test` and before anything else starts tests on the machine: it
# cannot tell the leftovers of one run from the live fakes of another.
#   usage: tools/check-test-orphans.sh [seconds to wait, default 5]
pattern='gitmedussa-(test|compute)-[0-9]+-'
wait_seconds=${1:-5}
i=0
while [ "$i" -lt "$wait_seconds" ] && pgrep -f "$pattern" >/dev/null; do
    sleep 1
    i=$((i + 1))
done
if pgrep -f "$pattern" >/dev/null; then
    echo "test fixture processes are still running after the tests:" >&2
    pgrep -fl "$pattern" >&2
    exit 1
fi
echo "no test fixture process left"
