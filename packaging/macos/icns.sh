#!/usr/bin/env bash
# Write the macOS app icon (.icns) from the Bezio mark (assets/brand/bezio-mark-512.png), with the
# macOS tools sips and iconutil. Used by package.sh and `cargo xtask bundle`; nothing is committed.
#
# Usage: packaging/macos/icns.sh <out.icns>
set -euo pipefail
OUT="${1:?usage: icns.sh <out.icns>}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SRC="$ROOT/assets/brand/bezio-mark-512.png"
for tool in sips iconutil; do
  command -v "$tool" >/dev/null || { echo "error: $tool not found (macOS only)" >&2; exit 1; }
done
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
SET="$TMP/Bezio.iconset"
mkdir -p "$SET"
# 16 to 512 px, with the @2x pairs up to 256@2x (= 512); the source is 512 px, so no 512@2x.
for s in 16 32 128 256 512; do
  sips -z "$s" "$s" "$SRC" --out "$SET/icon_${s}x${s}.png" >/dev/null
  if [ "$s" -le 256 ]; then
    sips -z $((s * 2)) $((s * 2)) "$SRC" --out "$SET/icon_${s}x${s}@2x.png" >/dev/null
  fi
done
mkdir -p "$(dirname "$OUT")"
iconutil -c icns -o "$OUT" "$SET"
echo "wrote $OUT"
