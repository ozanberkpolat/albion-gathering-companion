//! Static game data, pinned in `data/` (refresh after a game patch: `sh scripts/fetch-data.sh`):
//! - items.txt, world.txt: ao-bin-dumps (https://github.com/ao-data/ao-bin-dumps)
//! - zones.tsv: built by tools/build_zones.py (tier, biome, safety, resources per open-world zone)
//! - recipes.tsv, trade.tsv: built by tools/build_recipes.py from items.xml (refining recipes,
//!   raw + refined resources with weight)

use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct Item {
    pub id: String,   // T3_FIBER
    pub name: String, // Flax
}

impl Item {
    /// 3 for T3_FIBER, 4 for T4_FIBER@1.
    pub fn tier(&self) -> Option<u8> {
        self.id.strip_prefix('T')?.split('_').next()?.parse().ok()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Resource {
    pub kind: String, // fiber, wood, hide, ore, rock
    pub tier: u8,
    pub amount: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct Zone {
    pub tier: u8,
    pub biome: String,  // swamp
    pub safety: String, // blue, yellow, red, black
    pub resources: Vec<Resource>,
    /// Minimap rectangle in zone coordinates [min x, min y, max x, max y]. The game's minimap
    /// shows it rotated by -45 degrees (same as AFM's map images).
    pub bounds: Option<[f32; 4]>,
    /// The zone type's whole spawn table from the game files: every band (high/medium/low)
    /// with resources and mobs. Static design data, never live node counts (no radar).
    pub spawns: Vec<Spawn>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Spawn {
    pub band: String, // high, medium, low
    pub kind: String, // fiber ... rock, mobcamp, roamingmob
    pub tier: u8,
    pub amount: u32,
}

#[derive(Default)]
pub struct GameData {
    /// Item index as the game sends it (HarvestFinished param 4) -> item.
    pub items: HashMap<i64, Item>,
    /// Cluster id ("0204") -> display name ("Windripple Fen"), every cluster.
    pub names: HashMap<String, String>,
    /// Open-world zones only.
    pub zones: HashMap<String, Zone>,
    /// Cluster id -> neighbouring cluster ids (data/links.tsv).
    pub links: HashMap<String, Vec<String>>,
    /// Raw resource id -> refining recipe (data/recipes.tsv).
    pub recipes: HashMap<String, crate::profit::Recipe>,
    /// Trade goods (data/trade.tsv): market id, display name, kg per unit.
    pub goods: Vec<(String, String, f64)>,
    /// Market id -> (kg per unit, fast travel factor), for teleport fees (crate::travel).
    pub travel: HashMap<String, (f64, f64)>,
    /// Server-wide teleport fee multiplier (Settings; crate::travel::G_DEFAULT until set).
    pub teleport_g: f64,
    /// Actual / recipe focus cost (Settings `focusmult`; 1 until set): spec reductions.
    pub focus_mult: f64,
    /// (city, city) -> map changes on the shortest route through blue/yellow zones only.
    pub city_hops: HashMap<(String, String), u8>,
    /// Destiny Board node index -> id ("CRAFT_REFINE_FIBER_T4"), data/destiny.txt (may be empty).
    pub destiny: Vec<String>,
    /// Crop and herb seeds, data/seeds.tsv (may be empty).
    pub seeds: Vec<crate::farm::Seed>,
}

/// Instance clusters get a fresh id each time ("@RANDOMDUNGEON@<uuid>", "@MISTS@<uuid>",
/// "@ISLAND@<uuid>"): their kind ("@RANDOMDUNGEON@") groups them. Other ids are returned as is.
pub fn activity_key(id: &str) -> &str {
    match id.strip_prefix('@').and_then(|r| r.find('@')) {
        Some(i) => &id[..i + 2],
        None => id,
    }
}

/// Royal city -> cluster id (Caerleon is left out, see prices::CITIES).
pub const CITY_IDS: [(&str, &str); 5] =
    [("Thetford", "0000"), ("Lymhurst", "1000"), ("Martlock", "3004"), ("Fort Sterling", "4000"), ("Bridgewatch", "2000")];

/// Parses `formatted/*.txt` lines: `  1054: T3_FIBER     : Flax`.
fn rows(text: &str) -> impl Iterator<Item = (&str, &str, &str)> {
    text.lines().filter_map(|l| {
        let mut parts = l.splitn(3, ':').map(str::trim);
        let key = parts.next()?;
        let a = parts.next()?;
        Some((key, a, parts.next().unwrap_or("")))
    })
}

fn parse_zones(tsv: &str) -> HashMap<String, Zone> {
    tsv.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let resources = f.get(5)?
                .split(';')
                .filter_map(|r| {
                    let mut p = r.split(':');
                    Some(Resource { kind: p.next()?.into(), tier: p.next()?.parse().ok()?, amount: p.next()?.parse().ok()? })
                })
                .collect();
            let b: Vec<f32> = f.get(6..10).unwrap_or(&[]).iter().filter_map(|v| v.parse().ok()).collect();
            let bounds = (b.len() == 4 && b[2] > b[0] && b[3] > b[1]).then(|| [b[0], b[1], b[2], b[3]]);
            let spawns = f.get(10).unwrap_or(&"")
                .split(';')
                .filter_map(|r| {
                    let p: Vec<&str> = r.split(':').collect();
                    Some(Spawn { band: (*p.first()?).into(), kind: (*p.get(1)?).into(), tier: p.get(2)?.parse().ok()?, amount: p.get(3)?.parse().ok()? })
                })
                .collect();
            Some((f[0].to_string(), Zone { tier: f[2].parse().ok()?, biome: f[3].into(), safety: f[4].into(), resources, bounds, spawns }))
        })
        .collect()
}

impl GameData {
    pub fn parse(items_txt: &str, world_txt: &str, zones_tsv: &str) -> Self {
        let items = rows(items_txt)
            .filter_map(|(k, id, name)| Some((k.parse().ok()?, Item { id: id.into(), name: name.into() })))
            .collect();
        let names = rows(world_txt).map(|(k, name, _)| (k.to_string(), name.to_string())).collect();
        GameData { items, names, zones: parse_zones(zones_tsv), ..Default::default() }
    }

    pub fn load(dir: &std::path::Path) -> std::io::Result<Self> {
        let read = |f: &str| std::fs::read_to_string(dir.join(f));
        let mut d = Self::parse(&read("items.txt")?, &read("world.txt")?, &read("zones.tsv")?);
        d.recipes = crate::profit::parse_recipes(&read("recipes.tsv")?);
        d.links = read("links.tsv")?
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.split_once('\t'))
            .map(|(id, n)| (id.to_string(), n.split(',').map(String::from).collect()))
            .collect();
        let names: HashMap<&str, &str> = d.items.values().map(|i| (i.id.as_str(), i.name.as_str())).collect();
        d.goods = read("trade.tsv")?
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut f = l.split('\t');
                let (id, w) = (f.next()?, f.next()?);
                Some((id.to_string(), names.get(id).unwrap_or(&id).to_string(), w.parse().ok()?))
            })
            .collect();
        d.travel = read("trade.tsv")?
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let mut f = l.split('\t');
                Some((f.next()?.to_string(), (f.next()?.parse().ok()?, f.next()?.parse().ok()?)))
            })
            .collect();
        d.teleport_g = crate::travel::G_DEFAULT;
        d.focus_mult = 1.0;
        d.city_hops = d.safe_city_hops();
        d.seeds = crate::farm::parse(&read("seeds.tsv").unwrap_or_default());
        d.destiny = read("destiny.txt").unwrap_or_default().lines().filter_map(|l| Some(l.split_once('\t')?.1.to_string())).collect();
        Ok(d)
    }

    /// Shortest routes between royal cities that never enter a red or black zone
    /// (trade goods are full loot there).
    fn safe_city_hops(&self) -> HashMap<(String, String), u8> {
        let ok = |id: &str| CITY_IDS.iter().any(|c| c.1 == id) || self.zones.get(id).is_some_and(|z| z.safety == "blue" || z.safety == "yellow");
        let mut out = HashMap::new();
        for (a, aid) in CITY_IDS {
            let mut dist = HashMap::from([(aid.to_string(), 0u8)]);
            let mut queue = std::collections::VecDeque::from([aid.to_string()]);
            while let Some(z) = queue.pop_front() {
                for n in self.links.get(&z).into_iter().flatten() {
                    if !dist.contains_key(n) && ok(n) {
                        dist.insert(n.clone(), dist[&z] + 1);
                        queue.push_back(n.clone());
                    }
                }
            }
            for (b, bid) in CITY_IDS {
                if let (true, Some(h)) = (a != b, dist.get(bid)) {
                    out.insert((a.to_string(), b.to_string()), *h);
                }
            }
        }
        out
    }

    /// Highest tier of `resource` (FIBER, HIDE, ...) the Destiny Board lets you refine: T3 is
    /// open to all, T4+ needs CRAFT_REFINE_<RESOURCE>_T<n> at level 1 or more. None when unknown
    /// (no board yet, or a board saved before levels were kept).
    pub fn refine_max(&self, resource: &str, nodes: &[i64], levels: &[i64]) -> Option<u8> {
        if nodes.is_empty() || self.destiny.is_empty() || levels.len() != nodes.len() {
            return None;
        }
        let open: Vec<&str> = nodes.iter().zip(levels).filter(|(_, l)| **l >= 1).filter_map(|(i, _)| self.destiny.get(*i as usize)).map(String::as_str).collect();
        Some((4..=8).filter(|t| open.contains(&format!("CRAFT_REFINE_{resource}_T{t}").as_str())).max().unwrap_or(3))
    }

    /// The lowest gathering and refining tier of `resource` not open yet (listed at level 0),
    /// with the fame done toward it and the fame it needs.
    pub fn next_unlocks(&self, resource: &str, nodes: &[i64], levels: &[i64], progress: &[(i64, f64, f64)]) -> Vec<crate::session::Unlock> {
        let mut out = Vec::new();
        for (kind, prefix) in [("gather", "GATHER"), ("refine", "CRAFT_REFINE")] {
            let next = nodes.iter().zip(levels).filter(|(_, l)| **l == 0).filter_map(|(i, _)| {
                let name = self.destiny.get(*i as usize)?;
                let tier: u8 = name.strip_prefix(&format!("{prefix}_{resource}_T"))?.parse().ok()?;
                Some((*i, tier))
            }).min_by_key(|x| x.1);
            if let Some((i, tier)) = next {
                if let Some((_, share, fame)) = progress.iter().find(|p| p.0 == i) {
                    if *share > 0.0 {
                        out.push(crate::session::Unlock { kind, tier, fame: fame.round(), needed: (fame / share).round() });
                    }
                }
            }
        }
        out
    }

    /// Open-world zones within `max_hops` map changes of `from`, with their distance.
    /// Shortest walk from `a` to `b` through blue zones only (cities allowed): full-loot free,
    /// for carrying goods. Cluster ids, both ends included.
    pub fn blue_path(&self, a: &str, b: &str) -> Option<Vec<String>> {
        self.path(a, b, "blue")
    }

    /// Shortest walk from `a` to `b` through zones no riskier than `max` (blue, yellow or red;
    /// black never). Cluster ids, both ends included.
    pub fn path(&self, a: &str, b: &str, max: &str) -> Option<Vec<String>> {
        let rank = |s: &str| ["blue", "yellow", "red"].iter().position(|x| *x == s);
        let limit = rank(max)?;
        let ok = |id: &str| CITY_IDS.iter().any(|c| c.1 == id) || self.zones.get(id).and_then(|z| rank(&z.safety)).is_some_and(|r| r <= limit);
        let mut prev: HashMap<String, String> = HashMap::new();
        let mut queue = std::collections::VecDeque::from([a.to_string()]);
        prev.insert(a.to_string(), String::new());
        while let Some(z) = queue.pop_front() {
            if z == b {
                let mut path = vec![z.clone()];
                while let Some(p) = prev.get(path.last()?).filter(|p| !p.is_empty()) {
                    path.push(p.clone());
                }
                path.reverse();
                return Some(path);
            }
            for n in self.links.get(&z).into_iter().flatten() {
                if ok(n) && !prev.contains_key(n) {
                    prev.insert(n.clone(), z.clone());
                    queue.push_back(n.clone());
                }
            }
        }
        None
    }

    pub fn nearby(&self, from: &str, max_hops: u8) -> Vec<(String, u8)> {
        let mut seen = std::collections::HashMap::from([(from.to_string(), 0u8)]);
        let mut frontier = vec![from.to_string()];
        for hop in 1..=max_hops {
            let mut next = Vec::new();
            for z in &frontier {
                for n in self.links.get(z).into_iter().flatten() {
                    if !seen.contains_key(n) {
                        seen.insert(n.clone(), hop);
                        next.push(n.clone());
                    }
                }
            }
            frontier = next;
        }
        let mut out: Vec<(String, u8)> = seen.into_iter().filter(|(z, h)| *h > 0 && self.zones.contains_key(z)).collect();
        out.sort();
        out
    }

    pub fn zone_name(&self, id: &str) -> String {
        if let Some(n) = self.names.get(id) {
            return n.clone();
        }
        match activity_key(id) {
            "@RANDOMDUNGEON@" => "Solo dungeon".into(),
            "@MISTS@" => "Mists".into(),
            "@ISLAND@" => "Island".into(),
            k if k.starts_with('@') => k.trim_matches('@').to_lowercase(),
            _ => id.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn instances_group_by_kind() {
        use super::*;
        assert_eq!(activity_key("@RANDOMDUNGEON@4bcd832c-729c"), "@RANDOMDUNGEON@");
        assert_eq!(activity_key("@ISLAND@93c58dcd"), "@ISLAND@");
        assert_eq!(activity_key("0201"), "0201");
        let d = GameData::default();
        assert_eq!((d.zone_name("@RANDOMDUNGEON@x"), d.zone_name("@MISTS@y")), ("Solo dungeon".to_string(), "Mists".to_string()));
    }

    #[test]
    fn parses_rows() {
        let g = super::GameData::parse(
            "1054: T3_FIBER   : Flax\n",
            "0204: Windripple Fen   \n",
            "# header\n0204\tWindripple Fen\t4\tswamp\tblue\tfiber:3:200;hide:3:66\t-415\t-415\t415\t415\thigh:fiber:4:200;medium:mobcamp:4:12\n",
        );
        assert_eq!(g.items[&1054].tier(), Some(3));
        assert_eq!(g.zone_name("0204"), "Windripple Fen");
        let z = &g.zones["0204"];
        assert_eq!((z.tier, z.safety.as_str(), z.resources.len()), (4, "blue", 2));
        assert_eq!(z.bounds, Some([-415.0, -415.0, 415.0, 415.0]));
        assert_eq!((z.spawns.len(), z.spawns[1].kind.as_str(), z.spawns[1].amount), (2, "mobcamp", 12));
    }
}
