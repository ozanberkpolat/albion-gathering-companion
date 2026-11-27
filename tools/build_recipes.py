"""Builds data/recipes.tsv and data/trade.tsv (raw + refined resources with weight).

data/recipes.tsv: every refined resource (cloth, leather, planks, metal bar, stone
block, enchantments included) with the game's own recipe, item value and focus cost.

Input: data/items.xml from ao-bin-dumps (not kept in git: 10 MB; scripts/fetch-data.sh fetches it).
The first craftingrequirements block is used (the second one in some items trades in a faction token).
Run: python3 -I tools/build_recipes.py data
"""
import sys, xml.etree.ElementTree as ET

REFINED = ('CLOTH', 'LEATHER', 'PLANKS', 'METALBAR', 'STONEBLOCK')

def recipe(node, enchant):
    req = node.find('craftingrequirements')
    if req is None:
        return None
    parts = [(r.get('uniquename'), int(r.get('count')), int(r.get('enchantmentlevel') or 0))
             for r in req.findall('craftresource')]
    raw = [p for p in parts if not any(k in p[0] for k in REFINED)]
    lower = [p for p in parts if any(k in p[0] for k in REFINED)]
    if len(raw) != 1 or len(lower) > 1:
        return None

    def name(uid, level):
        # market ids: T4_FIBER_LEVEL1@1 (items.xml names it T4_FIBER_LEVEL1 with enchantmentlevel 1)
        if not level:
            return uid
        return f'{uid}@{level}' if '_LEVEL' in uid else f'{uid}_LEVEL{level}@{level}'
    r = raw[0]
    lo = lower[0] if lower else None
    return (name(r[0], r[2] or enchant), r[1],
            name(lo[0], lo[2]) if lo else '', lo[1] if lo else 0,
            req.get('craftingfocus') or '0')

def main(d):
    root = ET.parse(f'{d}/items.xml').getroot()
    rows = []
    for item in root.iter('simpleitem'):
        uid = item.get('uniquename') or ''
        base = uid.split('_', 1)[-1].split('_LEVEL')[0]
        if not uid.startswith('T') or base not in REFINED:
            continue
        level = int(item.get('enchantmentlevel') or 0)
        r = recipe(item, level)
        if r:
            market = f'{uid}@{level}' if level else uid
            rows.append((market, item.get('itemvalue') or '0', *map(str, r)))
        for e in item.iter('enchantment'):
            level = int(e.get('enchantmentlevel'))
            r = recipe(e, level)
            if r:
                rows.append((f'{uid}_LEVEL{level}@{level}', e.get('itemvalue') or item.get('itemvalue') or '0', *map(str, r)))
    rows.sort()
    with open(f'{d}/recipes.tsv', 'w') as f:
        f.write('# refined\titem value\traw\traw count\tlower refined\tlower count\tfocus\n')
        for r in rows:
            f.write('\t'.join(r) + '\n')
    print(len(rows), 'recipes')
    # trade goods: every raw and refined resource with its weight (kg per unit)
    raws = ('FIBER', 'HIDE', 'WOOD', 'ORE', 'ROCK')
    goods = []
    for item in root.iter('simpleitem'):
        uid = item.get('uniquename') or ''
        base = uid.split('_', 1)[-1].split('_LEVEL')[0]
        if uid.startswith('T') and not uid.startswith('T1_') and (base in REFINED or base in raws) and item.get('weight'):
            level = int(item.get('enchantmentlevel') or 0)
            goods.append((f'{uid}@{level}' if level else uid, item.get('weight'), item.get('fasttravelfactor') or '1'))
    goods.sort()
    with open(f'{d}/trade.tsv', 'w') as f:
        f.write('# market id\tweight (kg)\tfast travel factor\n')
        for g in goods:
            f.write('\t'.join(g) + '\n')
    print(len(goods), 'trade goods')

if __name__ == '__main__':
    main(sys.argv[1])
