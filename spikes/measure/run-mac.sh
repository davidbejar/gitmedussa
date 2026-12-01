#!/bin/bash
# Opens one probe interactively for the hands-on check in CHECKLIST.md.
#
#   spikes/measure/run-mac.sh gpui|slint [--topo]
#
# Builds the probe (release) if needed, creates the cached fixtures if they are missing
# (~/Library/Caches/gitmedussa-spike), then opens the probe. Close the window to end it.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/../.." && pwd)
CACHE="${GITMEDUSSA_SPIKE_CACHE:-$HOME/Library/Caches/gitmedussa-spike}"
TK="${1:-}"; shift || true
SNAP_NAME=probe-100k-date.snap
for a in "$@"; do
  case "$a" in --topo) SNAP_NAME=probe-100k-topo.snap ;; *) echo "unknown option: $a" >&2; exit 2 ;; esac
done
case "$TK" in gpui|slint) ;; *) echo "usage: run-mac.sh gpui|slint [--topo]" >&2; exit 2 ;; esac

# cargo may be off PATH; prefer stable (an older toolchain cannot build GPUI).
if ! command -v cargo >/dev/null 2>&1; then
  for d in "$HOME/.cargo/bin" "$HOME"/.rustup/toolchains/stable-*/bin "$HOME"/.rustup/toolchains/*/bin; do
    if [ -x "$d/cargo" ]; then PATH="$d:$PATH"; export PATH; break; fi
  done
fi
command -v cargo >/dev/null 2>&1 || { echo "cargo not found" >&2; exit 1; }

echo "Building probe-$TK (release) if needed ..."
(cd "$REPO/spikes/probe-$TK" && cargo build --release --locked 2>&1 | grep -E '^(error|warning: unused)|Finished' ) || true
EXE="$REPO/spikes/probe-$TK/target/release/probe-$TK"
[ -x "$EXE" ] || { echo "build failed: $EXE missing" >&2; exit 1; }

if [ ! -f "$CACHE/probe-100k-date.snap" ] || [ ! -f "$CACHE/probe-100k-topo.snap" ] || [ ! -f "$CACHE/probe-20k.diff" ]; then
  echo "Generating fixtures into $CACHE (once) ..."
  (cd "$REPO/spikes/probe-core" && cargo build --release --locked 2>&1 | grep -E '^error|Finished')
  FIX="$REPO/spikes/probe-core/target/release/probe-fixture"
  mkdir -p "$CACHE"
  WORK=$(mktemp -d "$CACHE/work.XXXXXX")
  "$FIX" gen-repo "$WORK/repo" >/dev/null &&
    "$FIX" snapshot "$WORK/repo" -o "$CACHE/probe-100k-date.snap" --date-order >/dev/null &&
    "$FIX" snapshot "$WORK/repo" -o "$CACHE/probe-100k-topo.snap" >/dev/null &&
    "$FIX" gen-diff -o "$CACHE/probe-20k.diff" >/dev/null || { echo "fixture generation failed" >&2; exit 1; }
  rm -rf "$WORK"
fi

echo "Opening probe-$TK with $SNAP_NAME. Close the window when you are done."
# A clean environment: no leftover PROBE_* or SLINT_* variables from another session.
SCRUB=()
for v in $(env | sed -En 's/^((PROBE|SLINT)_[A-Za-z0-9_]*)=.*/\1/p'); do SCRUB+=(-u "$v"); done
exec env ${SCRUB[@]+"${SCRUB[@]}"} "$EXE" --snapshot "$CACHE/$SNAP_NAME" --diff "$CACHE/probe-20k.diff"
