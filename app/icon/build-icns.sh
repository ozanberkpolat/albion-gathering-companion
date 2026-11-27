#!/bin/sh
# Run ON THE MAC from the repo root: draws the icon (app/icon/make-icon.swift) and builds
# app/icon/AppIcon.icns. Original artwork (no game logo or art).
set -eu
T=$(mktemp -d)
swift app/icon/make-icon.swift "$T/icon.png"
mkdir "$T/AppIcon.iconset"
for s in 16 32 128 256 512; do
  sips -z $s $s "$T/icon.png" --out "$T/AppIcon.iconset/icon_${s}x${s}.png" >/dev/null
  sips -z $((s * 2)) $((s * 2)) "$T/icon.png" --out "$T/AppIcon.iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$T/AppIcon.iconset" -o app/icon/AppIcon.icns
cp "$T/icon.png" app/icon/icon-1024.png
rm -rf "$T"
