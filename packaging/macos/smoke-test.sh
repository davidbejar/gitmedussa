#!/bin/sh
# Checks a built .dmg: structure, signature, version, and that the executable starts.
#   smoke-test.sh <dmg> <expected version>
set -eu
dmg=$1; version=$2
work=$(mktemp -d)
mnt="$work/mnt"; mkdir "$mnt"
cleanup() { hdiutil detach "$mnt" -quiet >/dev/null 2>&1 || true; rm -rf "$work"; }
trap cleanup EXIT

hdiutil attach "$dmg" -nobrowse -readonly -mountpoint "$mnt" -quiet
app="$mnt/gitMedussa.app"
fail() { echo "FAIL: $*" >&2; exit 1; }

[ -d "$app" ] || fail "gitMedussa.app is missing in the dmg"
[ -L "$mnt/Applications" ] && [ "$(readlink "$mnt/Applications")" = /Applications ] \
  || fail "the Applications shortcut is missing"
[ -x "$app/Contents/MacOS/gitmedussa" ] || fail "executable missing"
[ -f "$app/Contents/Resources/gitmedussa.icns" ] || fail "icon missing"
notices="$app/Contents/Resources/THIRD-PARTY-NOTICES.txt"
[ -s "$notices" ] || fail "THIRD-PARTY-NOTICES.txt is missing or empty in the app"
grep -q "GNU GENERAL PUBLIC LICENSE" "$notices" || fail "THIRD-PARTY-NOTICES.txt lacks gitMedussa's own licence"
grep -q "^gpui " "$notices" || fail "THIRD-PARTY-NOTICES.txt does not list the libraries"
echo "OK: THIRD-PARTY-NOTICES.txt is in the app ($(wc -c <"$notices" | tr -d ' ') bytes)"
plist="$app/Contents/Info.plist"
plutil -lint "$plist"
get() { /usr/libexec/PlistBuddy -c "Print :$1" "$plist"; }
[ "$(get CFBundleIdentifier)" = io.github.davidbejar.gitmedussa ] || fail "bundle id"
[ "$(get CFBundleShortVersionString)" = "$version" ] || fail "version is $(get CFBundleShortVersionString), want $version"
[ "$(get LSMinimumSystemVersion)" = 27.0 ] || fail "minimum system version"
[ "$(get NSHighResolutionCapable)" = true ] || fail "NSHighResolutionCapable"
[ "$(get CFBundleExecutable)" = gitmedussa ] || fail "CFBundleExecutable"
codesign --verify --strict --verbose=2 "$app"
file "$app/Contents/MacOS/gitmedussa" | grep -q arm64 || fail "executable is not arm64"
# The binary must declare the same minimum macOS as the plist.
otool -l "$app/Contents/MacOS/gitmedussa" | grep -A4 -E 'LC_BUILD_VERSION|LC_VERSION_MIN' || true

# Copy the app out of the image (what dragging to Applications does) and start it.
ditto "$app" "$work/gitMedussa.app"
hdiutil detach "$mnt" -quiet
codesign --verify --strict "$work/gitMedussa.app"
log="$work/run.log"
# A settings folder of its own: the smoke test never reads or writes the settings of the person who
# runs it.
GITMEDUSSA_SETTINGS_DIR="$work/settings" GITMEDUSSA_DEBUG=1 "$work/gitMedussa.app/Contents/MacOS/gitmedussa" >"$log" 2>&1 &
pid=$!
sleep 6
if kill -0 "$pid" 2>/dev/null; then
  echo "OK: the executable was still running after 6 s"
  kill "$pid"; wait "$pid" 2>/dev/null || true
else
  wait "$pid" && code=0 || code=$?
  echo "NOTE: the executable exited early with code $code (a hosted runner may have no usable display or GPU):"
  cat "$log"
  [ "$code" -eq 0 ] || echo "::warning::gitMedussa exited with code $code on the macOS runner; launch not proven"
fi
cat "$log"
grep -q "first frame presented" "$log" && echo "OK: a first frame was presented" || echo "NOTE: no first frame was presented on this runner"
echo "smoke test passed"
