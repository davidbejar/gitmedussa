#!/bin/sh
# Regenerates gitmedussa.icns and gitmedussa.ico from the approved logo in docs/design/logo/.
# Run on a Mac with the Xcode command line tools: it uses swiftc (AppKit draws the SVG on a
# transparent background), iconutil and python3. The results are committed, so CI needs no SVG rasteriser.
#
#   sh packaging/icons/make-icons.sh
#
# Each size is drawn from the logo version meant for it (full mark from 128 px up, the 64 px
# version at 64 px, the 32 px version below) on the app-icon tile colour #20242b with rounded
# corners, because the marks are drawn for a dark background.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
logo="$here/../../docs/design/logo"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# The rasteriser: draws an SVG at <pixels> x <pixels> on a transparent background. (qlmanage was
# tried first: it adds a white background and mis-scales sizes below 512 px.)
cat > "$work/raster.swift" <<'SWIFT'
import AppKit
let a = CommandLine.arguments
guard a.count == 4, let px = Int(a[2]), let img = NSImage(contentsOf: URL(fileURLWithPath: a[1])) else { exit(1) }
let rep = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: px, pixelsHigh: px, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
rep.size = NSSize(width: px, height: px)
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
NSGraphicsContext.current?.imageInterpolation = .high
NSColor.clear.set()
NSRect(x: 0, y: 0, width: px, height: px).fill(using: .copy)
img.draw(in: NSRect(x: 0, y: 0, width: px, height: px))
NSGraphicsContext.restoreGraphicsState()
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: a[3]))
SWIFT
swiftc -O "$work/raster.swift" -o "$work/raster"

# inner <source> <variant>: the drawing elements of a logo SVG, without its <svg> wrapper.
inner() { sed -e '/<svg /d' -e '/<\/svg>/d' -e '/<title>/d' "$1"; }

# render <pixels> <source svg> <output png>: tile + mark, rasterised by the program above.
# macOS icons keep a margin around the tile (Apple icon grid); Windows icons fill the canvas.
render() {
  px=$1; src=$2; out=$3; margin=${4:-0}
  svg="$work/s$px-$margin.svg"
  {
    echo "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"$px\" height=\"$px\" viewBox=\"0 0 1024 1024\">"
    # tile: 824 px square with the macOS corner radius, or the full canvas
    if [ "$margin" = 1 ]; then echo '<rect x="100" y="100" width="824" height="824" rx="185" fill="#20242b"/>'
    else echo '<rect width="1024" height="1024" rx="224" fill="#20242b"/>'; fi
    # the mark sits in the middle 60 % of the tile, shifted down a little (its art is top heavy)
    echo '<g transform="translate(212 236) scale(5.1)" fill="none" stroke-linecap="round" stroke-linejoin="round">'
    inner "$src"
    echo '</g></svg>'
  } > "$svg"
  "$work/raster" "$svg" "$px" "$out"
}

pick() { # pick <pixels>: which logo version to draw from
  if [ "$1" -ge 128 ]; then echo "$logo/gitmedussa-mark.svg"
  elif [ "$1" -ge 64 ]; then echo "$logo/gitmedussa-icon-64.svg"
  else echo "$logo/gitmedussa-icon-32.svg"; fi
}

# macOS: an iconset, turned into .icns by iconutil
set_dir="$work/gitmedussa.iconset"; mkdir "$set_dir"
for px in 16 32 64 128 256 512 1024; do
  render "$px" "$(pick "$px")" "$work/m$px.png" 1
done
cp "$work/m16.png"   "$set_dir/icon_16x16.png"
cp "$work/m32.png"   "$set_dir/icon_16x16@2x.png"
cp "$work/m32.png"   "$set_dir/icon_32x32.png"
cp "$work/m64.png"   "$set_dir/icon_32x32@2x.png"
cp "$work/m128.png"  "$set_dir/icon_128x128.png"
cp "$work/m256.png"  "$set_dir/icon_128x128@2x.png"
cp "$work/m256.png"  "$set_dir/icon_256x256.png"
cp "$work/m512.png"  "$set_dir/icon_256x256@2x.png"
cp "$work/m512.png"  "$set_dir/icon_512x512.png"
cp "$work/m1024.png" "$set_dir/icon_512x512@2x.png"
iconutil -c icns "$set_dir" -o "$here/gitmedussa.icns"

# Windows: an .ico holding PNG images at 16, 24, 32, 48, 64, 128 and 256 px
for px in 16 24 32 48 64 128 256; do
  render "$px" "$(pick "$px")" "$work/w$px.png" 0
done
python3 - "$work" "$here/gitmedussa.ico" <<'PY'
import struct, sys
work, out = sys.argv[1], sys.argv[2]
sizes = [16, 24, 32, 48, 64, 128, 256]
images = [open(f"{work}/w{s}.png", "rb").read() for s in sizes]
head = struct.pack("<HHH", 0, 1, len(sizes))
offset = 6 + 16 * len(sizes)
entries = b""
for s, data in zip(sizes, images):
    entries += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(data), offset)
    offset += len(data)
open(out, "wb").write(head + entries + b"".join(images))
PY
ls -l "$here/gitmedussa.icns" "$here/gitmedussa.ico"
