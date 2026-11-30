#!/bin/sh
# Run ON THE MAC from the repo root: Rust agent + capture helper -> SwiftUI app -> ~/Applications.
# The root helper is NOT installed here (sudo step, scripts/install-capture.sh).
set -eu
cargo build --release --bin albion-agent --bin albion-capture
(cd app && swift build -c release)

APP="dist/Albion Gathering Companion.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources/data"
cp app/.build/release/AlbionCompanion "$APP/Contents/MacOS/"
cp app/Info.plist "$APP/Contents/"
# version from VERSION (the update check compares it with the repo's); build stamp for "updated"
/usr/libexec/PlistBuddy -c "Set :CFBundleShortVersionString $(cat VERSION)" "$APP/Contents/Info.plist" 2>/dev/null \
  || /usr/libexec/PlistBuddy -c "Add :CFBundleShortVersionString string $(cat VERSION)" "$APP/Contents/Info.plist"
/usr/libexec/PlistBuddy -c "Set :CFBundleVersion $(date +%Y%m%d%H%M)" "$APP/Contents/Info.plist" 2>/dev/null \
  || /usr/libexec/PlistBuddy -c "Add :CFBundleVersion string $(date +%Y%m%d%H%M)" "$APP/Contents/Info.plist"
cp target/release/albion-agent "$APP/Contents/Resources/"
cp data/items.txt data/world.txt data/zones.tsv data/recipes.tsv data/links.tsv data/worldmap.tsv data/trade.tsv data/guide.json data/destiny.txt data/seeds.tsv data/convert.tsv "$APP/Contents/Resources/data/"
mkdir -p "$APP/Contents/Resources/fonts" && cp app/fonts/* "$APP/Contents/Resources/fonts/"
cp app/icon/AppIcon.icns "$APP/Contents/Resources/"
codesign --force --deep -s - "$APP"
du -sh "$APP"

# the root capture helper is installed by hand (sudo): say so when its source moved on since.
# (The binaries always differ: the helper links the whole core library.)
STAMP="/Library/Application Support/AlbionCompanion/source.sha"
if [ -f "$STAMP" ] && [ "$(cat src/capture.rs src/bin/albion-capture.rs | shasum | cut -d' ' -f1)" != "$(cat "$STAMP")" ]; then
  echo "NOTE: capture helper changed, install it: sudo sh scripts/install-capture.sh"
fi
# the game may have started during the build: never restart the app under it
while [ -z "${NOW:-}" ] && pgrep -f 'Albion Online Clien[t]' >/dev/null; do
  echo "Albion started during the build; installing when it closes"
  sleep 60
done
pkill -x AlbionCompanion || true
mkdir -p "$HOME/Applications"
rm -rf "$HOME/Applications/Albion Gathering Companion.app" "$HOME/Applications/Albion Companion.app"  # the old name too
ditto "$APP" "$HOME/Applications/Albion Gathering Companion.app"
open "$HOME/Applications/Albion Gathering Companion.app"
