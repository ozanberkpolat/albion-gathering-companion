"""Writes data/seeds.tsv from data/items.xml (ao-bin-dumps): every crop and herb seed with its
product, the share of seeds a harvest gives back, the extra share watering adds, and the island
seed merchant's price. Each plant yields 3-6 of its product (loot.xml, the same for all crops and
herbs, 2026-11-28), doubled with premium (in-game: "Premium +100% Product Yield").
Usage: python3 -I tools/build_seeds.py data
"""
import re, sys

d = sys.argv[1]
s = open(f"{d}/items.xml", encoding="utf-8-sig").read()
rows = []
for m in re.finditer(r'<farmableitem uniquename="(T(\d)_FARM_([A-Z]+)_SEED)"([^>]*)>(.*?)</farmableitem>', s, re.S):
    seed, tier, crop, attrs, body = m.groups()
    water = re.search(r'activefarmbonus="([^"]+)"', attrs)
    price = re.search(r'<craftingrequirements silver="(\d+)"', body)
    chance = re.search(r'<seed chance="([^"]+)"', body)
    if not (water and price and chance):
        continue
    rows.append(f"{seed}\tT{tier}_{crop}\t{tier}\t{chance.group(1)}\t{water.group(1)}\t{price.group(1)}\n")
assert any(r.startswith("T2_FARM_BEAN_SEED\tT2_BEAN\t2\t0.3333\t1.3333\t3000") for r in rows), "seed data changed"
open(f"{d}/seeds.tsv", "w").write("# seed\tproduct\ttier\tseed back\twatering adds\tmerchant price\n" + "".join(rows))
print(len(rows), "seeds")
