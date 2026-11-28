"""Writes data/destiny.txt: Destiny Board node index -> node id, in the order of the game's
achievements.xml (ao-bin-dumps). The game's FullAchievementInfo event (code 150) lists the
unlocked nodes by this index (checked 2026-11-28: CRAFT_REFINE_FIBER_T4 = 505).
Usage: python3 -I tools/build_destiny.py data
"""
import re, sys

d = sys.argv[1]
s = open(f"{d}/achievements.xml", encoding="utf-8-sig").read()
ids = []
for m in re.finditer(r"<(achievement|templateachievement)\s([^>]*?)(/?)>", s):
    i = re.search(r'\bid="([^"]+)"', m.group(2))
    if m.group(3) != "/" and i:
        ids.append(i.group(1))
assert ids[505] == "CRAFT_REFINE_FIBER_T4", "node order changed: check event 150 again"
open(f"{d}/destiny.txt", "w").write("".join(f"{n}\t{x}\n" for n, x in enumerate(ids)))
print(len(ids), "destiny nodes")
