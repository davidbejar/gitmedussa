#!/bin/sh
# Builds gitMedussa.app from a release executable, ad-hoc signs it and wraps it in a .dmg.
#   build-dmg.sh <version> <path to gitmedussa executable> <output .dmg> <notices file>
# The notices file is made by packaging/notices/notices.py; without it nothing is built.
set -eu
[ $# -eq 4 ] || { echo "usage: build-dmg.sh <version> <executable> <output .dmg> <notices file>" >&2; exit 2; }
version=$1; exe=$2; dmg=$3; notices=$4
[ -s "$notices" ] || { echo "the notices file is missing or empty: $notices" >&2; exit 1; }
# PROPOSAL: the bundle identifier is not final.
bundle_id=${BUNDLE_ID:-io.github.davidbejar.gitmedussa}
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

app="$work/stage/gitMedussa.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$exe" "$app/Contents/MacOS/gitmedussa"
chmod 755 "$app/Contents/MacOS/gitmedussa"
cp "$here/../icons/gitmedussa.icns" "$app/Contents/Resources/gitmedussa.icns"
# The third-party notices (ADR-0134): the About window opens this file. In Resources, where data
# belongs, and before signing, so that the signature covers it.
cp "$notices" "$app/Contents/Resources/THIRD-PARTY-NOTICES.txt"
chmod 644 "$app/Contents/Resources/THIRD-PARTY-NOTICES.txt"
sed -e "s|@VERSION@|$version|g" -e "s|@BUNDLE_ID@|$bundle_id|g" \
  "$here/Info.plist.in" > "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"

# Apple Silicon refuses to run unsigned code, so the bundle gets an ad-hoc signature ("-": no
# identity). --deep is not needed: the bundle holds one executable and no nested code.
codesign --force --sign - --timestamp=none "$app"
codesign --verify --strict --verbose=2 "$app"

ln -s /Applications "$work/stage/Applications"
mkdir -p "$(dirname "$dmg")"
rm -f "$dmg"
# ULMO is LZMA-compressed; it needs macOS 10.15 or newer, and the app needs macOS 27.
hdiutil create -volname gitMedussa -srcfolder "$work/stage" -fs HFS+ -format ULMO -ov "$dmg"
ls -l "$dmg"
