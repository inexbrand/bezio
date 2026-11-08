#!/usr/bin/env bash
# Regenerate the Bezio mark's raster files from assets/brand/bezio-mark.svg (the canonical artwork):
#
#   assets/brand/bezio-mark-128.png   in-app mark, web favicon
#   assets/brand/bezio-mark-256.png   window/taskbar icon, Linux theme icon, installer art
#   assets/brand/bezio-mark-512.png   macOS Dock icon, Linux theme icon, the .icns (packaging/macos/icns.sh)
#   assets/brand/bezio.ico            Windows icon, 16 to 256 px (apps/vectorcraft/build.rs, the MSI)
#
# Needs: resvg (brew install resvg / cargo install resvg). The outputs are committed, so building
# and packaging never need it. Packaging derives everything else from these files: the Linux theme
# icons (install_icons in env.sh) and the macOS .icns (packaging/macos/icns.sh, at package time).
#
#   packaging/icons.sh
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIR="$ROOT/assets/brand"
SVG="$DIR/bezio-mark.svg"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

command -v resvg >/dev/null || { echo "error: resvg not found (brew install resvg)" >&2; exit 1; }

render() { resvg -w "$2" -h "$2" "$1" "$3" </dev/null; }

for s in 128 256 512; do
  render "$SVG" "$s" "$DIR/bezio-mark-$s.png"
done

# Windows .ico.
ICO_PNGS=()
for s in 16 20 24 32 40 48 64 128 256; do
  render "$SVG" "$s" "$TMP/ico-$s.png"
  ICO_PNGS+=("$TMP/ico-$s.png")
done
(cd "$ROOT" && cargo run -q -p xtask -- ico "$DIR/bezio.ico" "${ICO_PNGS[@]}")
echo "icons written to $DIR"
