"""Writes data/convert.tsv from data/items.xml (ao-bin-dumps): one-step conversions to check
against market prices on the Trade page.
- salvage: an artifact at the repair station gives back part of the runes, souls, relics or
  shards it was made from. ponytail: a fifth of the 50 used to make it (10), the figure players
  report (2026-11-30); not in the game files, check one in game after a patch.
- salvage, hardcore expedition maps: level 2 -> a Master's Royal Sigil by chance, 4 of 7 (owner, 2026-11-30).
- combine: 5 solo dungeon maps make 1 group map, 5 group maps make 1 Avalonian (elite) map, per
  tier and map level. Only the D1-D4 maps trade now (the plain ones decayed into them).
Usage: python3 -I tools/build_convert.py data
"""
import re, sys

d = sys.argv[1]
s = open(f"{d}/items.xml", encoding="utf-8-sig").read()
rows = []
for m in re.finditer(r'<simpleitem uniquename="(T\d_ARTEFACT_[A-Z0-9_]+)"[^>]*shopcategory="artefacts"[^>]*>(.*?)</simpleitem>', s, re.S):
    art, body = m.groups()
    req = re.findall(r'<craftresource uniquename="(T\d_(?:RUNE|SOUL|RELIC|SHARD_AVALONIAN|SHARD_CRYSTAL))" count="50"', body)
    if len(req) == 1:
        rows.append(f"salvage\t{art}\t1\t{req[0]}\t10\n")
for m in re.finditer(r'<(\w+) uniquename="(T\d_RANDOM_DUNGEON_(?:ELITE_)?TOKEN_D(\d))"[^>]*>(.*?)</\1>', s, re.S):
    _, out, lvl, body = m.groups()
    src = re.search(r'<craftresource uniquename="(T\d_RANDOM_DUNGEON_(?:SOLO_)?TOKEN_D\d)"[^>]*count="5"', body)
    if src:
        rows.append(f"combine\t{src.group(1)}@{lvl}\t5\t{out}@{lvl}\t1\n")
# Hardcore expedition maps: a level 2 map (any of the ten) salvages into a Master's (T6) Royal
# Sigil only by chance: the owner's 7 Lumber Lunacy maps gave 4 (2026-11-30), so 0.57 per map,
# a small sample. Other levels: not known yet, left out.
for fam in sorted(set(re.findall(r'uniquename="QUESTITEM_EXP_TOKEN_D2_T6_EXP_HRD_([A-Z_]+)"', s))):
    rows.append(f"salvage\tQUESTITEM_EXP_TOKEN_D2_T6_EXP_HRD_{fam}\t1\tQUESTITEM_TOKEN_ROYAL_T6\t0.57\n")
assert "salvage\tT4_ARTEFACT_MAIN_SCIMITAR_MORGANA\t1\tT4_RUNE\t10\n" in rows, "artifact data changed"
assert "combine\tT5_RANDOM_DUNGEON_SOLO_TOKEN_D1@1\t5\tT5_RANDOM_DUNGEON_TOKEN_D1@1\t1\n" in rows, "map data changed"
open(f"{d}/convert.tsv", "w").write("# kind\tinput\tinput count\toutput\toutput count\n" + "".join(rows))
print(len(rows), "conversions")
