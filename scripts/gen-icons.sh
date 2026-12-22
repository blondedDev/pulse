#!/usr/bin/env bash
#
# Generate the application icons from web/public/pulse.svg.
#
# Outputs into crates/ui_resources/assets/app-icon/:
#   32x32.png 128x128.png 128x128@2x.png 256x256.png icon.png
# Also refresh the phone remote home-screen icons.
#
# Rasterization prefers rsvg-convert or ImageMagick if present. Downscaling
# prefers ImageMagick too.
#
# Re-run this whenever web/public/pulse.svg changes.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SVG="$ROOT/web/public/pulse.svg"
OUT="$ROOT/crates/ui_resources/assets/app-icon"
MASTER_SIZE=1024

mkdir -p "$OUT"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

master="$WORK/master.png"

# 1. Rasterize SVG -> master PNG at MASTER_SIZE.
if command -v rsvg-convert >/dev/null 2>&1; then
    rsvg-convert -w "$MASTER_SIZE" -h "$MASTER_SIZE" "$SVG" -o "$master"
elif command -v magick >/dev/null 2>&1; then
    magick -background none -density 384 "$SVG" -resize "${MASTER_SIZE}x${MASTER_SIZE}" "$master"
else
    echo "error: need rsvg-convert or magick to rasterize SVG" >&2
    exit 1
fi

# Downscale the master PNG to an arbitrary square size.
resize() { # <size> <dest>
    if command -v magick >/dev/null 2>&1; then
        magick "$master" -resize "${1}x${1}" "$2"
    elif command -v convert >/dev/null 2>&1; then
        convert "$master" -resize "${1}x${1}" "$2"
    else
        echo "error: need magick or convert to resize" >&2; exit 1
    fi
}

# 2. PNGs consumed directly by cargo-packager (pacman/deb).
resize 32   "$OUT/32x32.png"
resize 128  "$OUT/128x128.png"
resize 256  "$OUT/128x128@2x.png"
resize 256  "$OUT/256x256.png"
cp "$master" "$OUT/icon.png"

WEB="$ROOT/web/public"
resize 192 "$WEB/icon-192.png"
resize 512 "$WEB/icon-512.png"
magick "$master" -background '#1f2340' -alpha remove -alpha off -resize 180x180 "$WEB/apple-touch-icon.png"
magick "$master" -background '#1f2340' -alpha remove -alpha off -resize 512x512 "$WEB/icon-maskable-512.png"

echo "Icons written to $OUT:"
ls -1 "$OUT"
