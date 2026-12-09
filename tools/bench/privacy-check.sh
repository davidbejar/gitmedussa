#!/bin/bash
# Checks that no result file holds personal data (privacy_check.py has the rule). Fails closed:
# only an exit 0 of the helper together with its explicit "clean" line counts as clean.
#
#   tools/bench/privacy-check.sh RESULTS-FOLDER [--needle TEXT ...]      (interpreter: $PY)
#
# Exit codes: 0 clean; 12 personal data found (files listed on stderr); 1 the check itself could not
# run or gave an answer that is not understood (the results are then not known to be clean).
HERE=$(cd "$(dirname "$0")" && pwd)
PY=${PY:-/usr/bin/python3}
CLEAN_LINE="privacy-check: clean"

out=$("$PY" "$HERE/privacy_check.py" "$@" 2>/dev/null)
rc=$?

if [ $rc -eq 0 ] && [ "$out" = "$CLEAN_LINE" ]; then
  exit 0
fi
if [ $rc -eq 1 ] && [ -n "$out" ] && [ "$out" != "$CLEAN_LINE" ]; then
  echo "STOP: these result files hold the home folder, the user name or the host name: $(echo "$out" | tr '\n' ' ')" >&2
  echo "Do not commit them. Fix the script." >&2
  exit 12
fi
echo "STOP: the personal-data check did not run properly (exit $rc), so the results are not known to be clean." >&2
echo "Do not commit them until it has run: tools/bench/privacy-check.sh <results-folder> --needle ..." >&2
exit 1
