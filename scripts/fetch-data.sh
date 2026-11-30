#!/bin/sh
# Refresh the pinned game data in data/ from ao-bin-dumps after a game patch.
# Then run `cargo test`: item indexes shift between patches and the replay test catches it
# only for the items in the fixture.
set -eu
cd "$(dirname "$0")/../data"
base=https://raw.githubusercontent.com/ao-data/ao-bin-dumps/master
curl -fsSL -o items.txt "$base/formatted/items.txt"
curl -fsSL -o world.txt "$base/formatted/world.txt"
curl -fsSL -o resourcedistpresets.xml "$base/resourcedistpresets.xml"
curl -fsSL -o albionLocations.json https://cdn.albionfreemarket.com/AlbionWorld/albionLocations.json
curl -fsSL -o items.xml "$base/items.xml"   # 10 MB, gitignored
curl -fsSL -o achievements.xml "$base/achievements.xml"   # Destiny Board, gitignored
python3 -I ../tools/build_zones.py .
python3 -I ../tools/build_recipes.py .
python3 -I ../tools/build_destiny.py .
python3 -I ../tools/build_seeds.py .
python3 -I ../tools/build_convert.py .
git -C .. diff --stat -- data 2>/dev/null || true
