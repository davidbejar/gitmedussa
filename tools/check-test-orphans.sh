#!/bin/sh
# Fails if a finished test run left a fake `git` of the core crate's tests (or a process it
# started) running. The fakes live in `$TMPDIR/gitmedussa-test-<pid>-...` and
# `$TMPDIR/gitmedussa-compute-<pid>-...`, where <pid> is the process id of the test binary that
# made them. They end by themselves once their parent is gone, so the check waits a few seconds
# for stragglers before it counts. Unix only (needs pgrep and ps).
#
# Only the fixtures of a test binary that is gone count. A fixture whose <pid> is still alive
# belongs to a run that is going on, perhaps another agent's on the same machine, and is not
# an orphan. So the check is safe beside other test runs; run it after your own has finished.
#   usage: tools/check-test-orphans.sh [seconds to wait, default 5]
pattern='gitmedussa-(test|compute)-[0-9]+-'
wait_seconds=${1:-5}

# The orphans: one "<process id> <command line>" line each, for every process whose command line
# names a fixture folder of a test binary that no longer runs.
orphans() {
    pgrep -f "$pattern" | while read -r process; do
        line=$(ps -o command= -p "$process" 2>/dev/null) || continue
        owner=$(printf '%s\n' "$line" |
            sed -n -E 's/.*gitmedussa-(test|compute)-([0-9]+)-.*/\2/p' | head -n 1)
        [ -n "$owner" ] || continue
        # `ps -p` only asks whether the process exists (`kill -0` fails for another user's).
        if ! ps -p "$owner" >/dev/null 2>&1; then
            echo "$process $line"
        fi
    done
}

i=0
while [ "$i" -lt "$wait_seconds" ] && [ -n "$(orphans)" ]; do
    sleep 1
    i=$((i + 1))
done
left=$(orphans)
if [ -n "$left" ]; then
    echo "test fixture processes are still running after the tests:" >&2
    echo "$left" >&2
    exit 1
fi
echo "no test fixture process left"
