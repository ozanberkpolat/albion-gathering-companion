"""Builds data/zones.tsv: zone id -> name, tier, biome, safety colour, resources, minimap bounds.

Inputs (pinned snapshots, refreshed by scripts/fetch-data.sh):
- data/albionLocations.json: AFM's processed world data (https://cdn.albionfreemarket.com/AlbionWorld/albionLocations.json),
  used for tier/biome/safety because cluster file names repeat ids with different tiers.
- data/resourcedistpresets.xml: ao-bin-dumps, the game's resource amounts per tier/biome/continent.

Assumption: the "medium" quality block of a preset (the zone quality is not in the snapshot).
Run: python3 -I tools/build_zones.py data
"""
import json, sys, xml.etree.ElementTree as ET

RESOURCES = ('fiber', 'wood', 'hide', 'ore', 'rock')

def main(d):
    locs = json.load(open(f'{d}/albionLocations.json'))
    presets = list(ET.parse(f'{d}/resourcedistpresets.xml').getroot().iter('preset'))
    rows = []
    for l in locs:
        kind = l.get('type') or ''
        if not (kind.startswith('SAFEAREA') or kind.startswith('OPENPVP')) or not l.get('biome'):
            continue
        tier, biome = l['tier'], l['biome'].capitalize()
        continent = 'Outlands' if l.get('isOutlands') else 'Royal'
        res, spawns = '', ''
        for p in presets:  # first match wins, as in the game's own rule
            if (p.get('tier') == tier and biome in p.get('biome', '').split(',')
                    and p.get('type', 'World') == 'World' and continent in p.get('continent', continent)):
                block = p.find('medium')
                if block is not None:
                    res = ';'.join(f"{c.tag}:{c.get('tier')}:{c.get('amount')}"
                                   for c in block if c.tag in RESOURCES)
                # every band (high/medium/low) incl. mobs: the zone's full spawn table
                spawns = ';'.join(f"{b.tag}:{c.tag}:{c.get('tier')}:{c.get('amount')}"
                                  for b in p for c in b)
                break
        bmin, bmax = l.get('minimapBoundsMin') or ['', ''], l.get('minimapBoundsMax') or ['', '']
        rows.append((l['id'], l.get('displayName') or l['id'], tier, l['biome'], l.get('pvpCategory') or '', res,
                     *(str(v) for v in (*bmin, *bmax)), spawns))
    rows.sort()
    with open(f'{d}/zones.tsv', 'w') as f:
        f.write('# id\tname\ttier\tbiome\tsafety\tresources(kind:tier:amount;...)\tminimap bounds min x\tmin y\tmax x\tmax y\tspawns(band:kind:tier:amount;...)\n')
        for r in rows:
            f.write('\t'.join(r) + '\n')
    print(len(rows), 'zones')
    # walkable links between all clusters (cities included: routes pass through them)
    with open(f'{d}/links.tsv', 'w') as f:
        f.write('# id\tneighbour ids (comma separated)\n')
        for l in sorted(locs, key=lambda l: l['id']):
            n = [x for x in (l.get('neighbours') or []) if isinstance(x, str)]
            if n:
                f.write(f"{l['id']}\t{','.join(n)}\n")

    # the world map (drawn by the app, no game art): every cluster with a world map position,
    # plus position-less ones (halls) that routes pass through
    linked = {x for l in locs for x in (l.get('neighbours') or []) if isinstance(x, str)}
    with open(f'{d}/worldmap.tsv', 'w') as f:
        f.write('# id\tname\tx\ty\tsafety\tcity (1 = town)\n')
        for l in sorted(locs, key=lambda l: l['id']):
            pos = l.get('worldmapposition')
            if not pos and l['id'] not in linked:
                continue
            name = 'Caerleon' if l['id'] == '3003' else (l.get('displayName') or l['id'])
            x, y = (f'{pos[0]:.2f}', f'{pos[1]:.2f}') if pos else ('', '')
            city = '1' if (l.get('type') or '').startswith('PLAYERCITY') else '0'
            f.write(f"{l['id']}\t{name}\t{x}\t{y}\t{l.get('pvpCategory') or ''}\t{city}\n")

if __name__ == '__main__':
    main(sys.argv[1])
