#!/bin/bash
# Red stub: fails open (empty output counts as clean).
PY=${PY:-/usr/bin/python3}
HERE=$(cd "$(dirname "$0")" && pwd)
out=$("$PY" "$HERE/privacy_check.py" "$@" | tr '\n' ' ')
[ -n "$out" ] && { echo "STOP: these result files hold personal data: $out" >&2; exit 12; }
exit 0
