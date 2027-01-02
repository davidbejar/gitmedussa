#!/bin/bash
# Runs, on this Mac, the steps of the macOS arm64 jobs of CI (.github/workflows/ci.yml and
# package.yml), in CI's order, in the git checkout it is called from. Stops at the first failure.
#   usage: tools/ci-local.sh [--only <step>] [--skip-smoke] [--list] [--help]
#   --only <step>   run one step; steps: fmt clippy test orphans release bench-tools notices package smoke
#   --skip-smoke    skip the smoke test (it opens the application window for 6 seconds)
#   --list          print the steps and their commands
# The commands below are the same as CI's; tools/test_ci_local.py fails when they drift apart.
# GITMEDUSSA_BUILD_SLOT: path of an executable that wraps each cargo command (clippy, test and
# release; the build-slot wrapper of the agents). Unset: cargo runs plainly.
# Not run here: installing Rust, the cargo cache and the artifact upload (GitHub services), the
# package workflow's gate job, the Windows jobs, the Windows installer. The toolchain is the one
# `cargo` finds, not the pin of CI. Exit codes: 0 all passed, 1 a step failed, 2 not started.
set -u

TARGET=aarch64-apple-darwin
# The macOS minimum of package.yml (MACOSX_DEPLOYMENT_TARGET).
export MACOSX_DEPLOYMENT_TARGET=27.0

# One line per step: the command CI runs. $VERSION is the version in Cargo.toml.
CMD_fmt='cargo fmt --all --check'
CMD_clippy='cargo clippy --workspace --all-targets --locked --target aarch64-apple-darwin -- -D warnings'
CMD_test='cargo test --workspace --locked --target aarch64-apple-darwin'
CMD_orphans='tools/check-test-orphans.sh'
CMD_release='cargo build --release --locked --target aarch64-apple-darwin'
CMD_bench_tools="python3 -m unittest discover -s tools/bench -p 'test_*.py'"
CMD_notices='python3 packaging/notices/notices.py --target aarch64-apple-darwin --output target/notices/THIRD-PARTY-NOTICES.txt'
CMD_package='sh packaging/macos/build-dmg.sh "$VERSION" target/aarch64-apple-darwin/release/gitmedussa out/gitmedussa-$VERSION-macos-arm64.dmg target/notices/THIRD-PARTY-NOTICES.txt'
CMD_smoke='sh packaging/macos/smoke-test.sh out/gitmedussa-$VERSION-macos-arm64.dmg "$VERSION"'

STEPS="fmt clippy test orphans release bench-tools notices package smoke"

usage() { sed -n '2,15p' "$0"; }
die() { echo "ci-local: $*" >&2; exit 2; }

ONLY=""; SKIP_SMOKE=0
while [ $# -gt 0 ]; do
  case "$1" in
    --only) [ $# -ge 2 ] || die "--only needs a step name"; ONLY=$2; shift 2 ;;
    --skip-smoke) SKIP_SMOKE=1; shift ;;
    --list) for s in $STEPS; do v="CMD_${s//-/_}"; printf '%-12s %s\n' "$s" "${!v}"; done; exit 0 ;;
    -h|--help) usage; exit 0 ;;
    *) die "unknown option: $1 (see --help)" ;;
  esac
done
if [ -n "$ONLY" ]; then
  case " $STEPS " in *" $ONLY "*) ;; *) die "unknown step: $ONLY (steps: $STEPS)" ;; esac
fi

ROOT=$(git rev-parse --show-toplevel 2>/dev/null) || die "run it inside a git checkout"
cd "$ROOT" || die "cannot enter $ROOT"

# cargo is often not on PATH here; rustup's folder is the usual place.
if ! command -v cargo >/dev/null 2>&1; then
  PATH="/opt/homebrew/opt/rustup/bin:$PATH"
  command -v cargo >/dev/null 2>&1 || die "cargo not found (not on PATH, nor in /opt/homebrew/opt/rustup/bin)"
fi

# CI pins the toolchain (RUST_TOOLCHAIN in ci.yml); say which one this run uses, warn when it differs.
PIN=$(sed -n 's/^ *RUST_TOOLCHAIN: *"\(.*\)"/\1/p' .github/workflows/ci.yml 2>/dev/null | head -n 1)
HAVE=$(rustc --version 2>/dev/null | awk '{print $2}')
echo "ci-local: toolchain ${HAVE:-unknown} (CI pins ${PIN:-unknown})"
if [ -n "$PIN" ] && [ "$HAVE" != "$PIN" ]; then
  echo "ci-local: WARNING: the toolchain differs from CI's pin; results may differ from CI" >&2
fi

SLOT=${GITMEDUSSA_BUILD_SLOT:-}
if [ -n "$SLOT" ] && [ ! -x "$SLOT" ]; then
  die "GITMEDUSSA_BUILD_SLOT is not an executable: $SLOT"
fi

# The benchmark must not share the machine with a build.
if pgrep -f 'bench-mac\.sh' >/dev/null 2>&1; then
  die "a benchmark (bench-mac.sh) is running: a build would disturb its timings. Try again later."
fi

VERSION=$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version *= *"\(.*\)"/\1/p;}' Cargo.toml)
[ -n "$VERSION" ] || die "no version in Cargo.toml"

RESULTS=""
FAILED=""
record() { RESULTS="$RESULTS$1|$2|$3
"; }

run_step() {
  local s=$1 var cmd prefix="" start rc out
  var="CMD_${s//-/_}"; cmd=${!var}
  case "$s" in clippy|test|release) prefix=$SLOT ;; esac
  echo "==> $s: $cmd"
  start=$SECONDS
  if [ "$s" = smoke ]; then
    # Stricter than CI, which only notes a missing first frame: a Mac has a display.
    out=$(mktemp); eval "$cmd" 2>&1 | tee "$out"; rc=${PIPESTATUS[0]}
    if [ "$rc" -eq 0 ] && ! grep -q "OK: a first frame was presented" "$out"; then
      echo "ci-local: the smoke test never presented a first frame (a locked screen or no display draws none)" >&2; rc=1
    fi
    rm -f "$out"
  else
    eval "$prefix $cmd"; rc=$?
  fi
  if [ "$rc" -eq 0 ]; then record PASS "$s" "$((SECONDS - start))s"; return 0; fi
  record FAIL "$s" "$((SECONDS - start))s"
  echo "ci-local: step '$s' FAILED (exit $rc): $cmd" >&2
  return 1
}

for s in $STEPS; do
  if [ -n "$ONLY" ] && [ "$s" != "$ONLY" ]; then continue; fi
  if [ "$s" = smoke ] && [ "$SKIP_SMOKE" -eq 1 ]; then
    echo "==> smoke: skipped (--skip-smoke)"; record SKIP smoke "--skip-smoke"; continue
  fi
  if ! run_step "$s"; then FAILED=$s; break; fi
done

echo
echo "ci-local summary ($ROOT)"
printf '%s' "$RESULTS" | while IFS='|' read -r r n d; do
  [ -n "$r" ] && printf '  %-5s %-12s %s\n' "$r" "$n" "$d"
done
if [ -n "$FAILED" ]; then echo "FAILED at step: $FAILED"; exit 1; fi
echo "all steps passed"
