//! Session tracking: what the player gathered, looted and earned, from decoded messages.
//! Only the player's own actions count: the player's object id comes from the Join response
//! (and changes on every zone change); nearby players send the same events.

use crate::codes::*;
use crate::gamedata::{GameData, Zone};
use crate::photon::{Kind, Message, Value};
use crate::prices::Prices;
use crate::profit::{self, Plan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How far the zone suggestion looks, in map changes.
pub const NEARBY_HOPS: u8 = 3;

/// A gap this long without game traffic starts a new session.
pub const IDLE_SPLIT_SECS: f64 = 30.0 * 60.0;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Session {
    pub player: Option<String>,
    #[serde(skip)]
    own_id: Option<i64>,
    /// Harvests seen before the own id is known (the first swing's HarvestFinished comes before
    /// the fame update that tells who we are): counted once the id is adopted, if they are ours.
    #[serde(skip)]
    pending_harvests: Vec<(f64, Message)>,
    pub zone: Option<String>,
    /// Zones in visit order (consecutive repeats collapsed).
    pub zones: Vec<String>,
    /// Item index -> amount gathered (standard + gathering bonus + premium bonus).
    pub gathered: BTreeMap<i64, i64>,
    /// Item index -> units the premium bonus added (HarvestFinished param 7).
    #[serde(default)]
    pub premium_gathered: BTreeMap<i64, i64>,
    /// Item index -> amount picked up from loot.
    pub looted: BTreeMap<i64, i64>,
    pub looted_silver: f64,
    pub fame: f64,
    pub silver_start: Option<f64>,
    pub silver_now: Option<f64>,
    pub first_ts: Option<f64>,
    pub last_ts: Option<f64>,
    /// Premium expiry, epoch seconds (from Join).
    #[serde(default)]
    pub premium_until: Option<i64>,
    /// Focus left and when the game said so (CraftingFocusUpdate, only when focus changes).
    #[serde(default)]
    pub focus: Option<(f64, f64)>,
    /// Focus spent: (epoch seconds, on your island, amount). Watering vs refining.
    #[serde(default)]
    pub focus_spent: Vec<(f64, bool, f64)>,
    /// Destiny Board nodes the game lists (indexes into GameData.destiny) and their levels
    /// (same order), from the last map change.
    #[serde(default)]
    pub destiny: Vec<i64>,
    #[serde(default)]
    pub destiny_levels: Vec<i64>,
    /// Destiny Board nodes in progress: (node index, share of the level done, fame in it).
    #[serde(default)]
    pub destiny_progress: Vec<(i64, f64, f64)>,
    /// Every own harvest with where it happened.
    #[serde(default)]
    pub harvests: Vec<Harvest>,
    /// Zone entries with their time, for time spent per zone.
    #[serde(default)]
    pub visits: Vec<Visit>,
    /// Fame per zone id.
    #[serde(default)]
    pub fame_by_zone: BTreeMap<String, f64>,
    /// Zone id -> fame from kills (UpdateFame carrying param 3; gathering fame never does).
    #[serde(default)]
    pub kill_fame_by_zone: BTreeMap<String, f64>,
    /// Zone id -> own kills there.
    #[serde(default)]
    pub kills_by_zone: BTreeMap<String, u32>,
    /// Zone id -> item index -> amount looted there.
    #[serde(default)]
    pub loot_by_zone: BTreeMap<String, BTreeMap<i64, i64>>,
    /// Zone id -> silver looted there.
    #[serde(default)]
    pub loot_silver_by_zone: BTreeMap<String, f64>,
    /// Own position in the current zone (Join, then the client's Move requests).
    #[serde(skip)]
    pos: Option<(f32, f32)>,
    /// The real bag, rebuilt from the game on every map change.
    #[serde(skip)]
    pub inventory: Inventory,
    /// Nodes the client knows about in this zone. Only the one being harvested is ever shown.
    #[serde(skip)]
    nodes: std::collections::HashMap<i64, Node>,
    /// Node the player is harvesting (own HarvestStart request).
    #[serde(skip)]
    node: Option<i64>,
    /// Own swings and units, for the expected yield per charge.
    #[serde(default)]
    pub swings: i64,
}

#[derive(Debug, Clone, Default)]
struct Node {
    kind: Option<&'static str>,
    tier: u8,
    enchant: u8,
    charges: i64,
    /// Exact item once a swing on it finished.
    item: Option<i64>,
}

/// Harvestable type -> resource kind. From community tables; checked in the 2026-11-26 capture
/// for 0 (wood), 14 (fiber), 20 (hide). After the first swing the exact item replaces it.
fn node_kind(t: i64) -> Option<&'static str> {
    Some(match t {
        0..=5 => "WOOD",
        6..=10 => "ROCK",
        11..=15 => "FIBER",
        16..=22 => "HIDE",
        23..=27 => "ORE",
        _ => return None,
    })
}

/// A list field that the game sends as bytes when every value is small, else as an array.
fn ints(v: Option<&Value>) -> Vec<i64> {
    match v {
        Some(Value::Bytes(b)) => b.iter().map(|x| *x as i64).collect(),
        Some(Value::Array(a)) => a.iter().filter_map(Value::int).collect(),
        _ => vec![],
    }
}

#[derive(Debug, Serialize, Clone)]
pub struct NodeCard {
    pub kind: String, // fiber
    pub tier: u8,
    pub enchant: u8,
    pub charges: i64,
    pub item: String,
    pub name: Option<String>,
    /// Average units per swing this session (premium and gathering bonus included).
    pub per_swing: Option<f64>,
    pub units_left: Option<i64>,
    pub city: Option<String>,
    pub price: Option<u64>,
    pub value_left: Option<i64>,
}

/// The player's main inventory as the game sends it: every simple item arrives as
/// NewSimpleItem (object id, item, quantity) before the Join response, which then names the
/// bag container and its slots. Stacks update by a new NewSimpleItem with the same object id;
/// a new stack enters the bag by InventoryPutItem; selling, using or moving it away removes it.
#[derive(Debug, Default, Clone)]
pub struct Inventory {
    objects: std::collections::HashMap<i64, (i64, i64)>, // object -> (item index, quantity)
    container: Option<Vec<u8>>,
    bag: std::collections::HashSet<i64>,
    /// Joins in a row whose bag (3+ slots) matched no NewSimpleItem: the event codes probably
    /// moved with a game patch (tools are equipment items, so one miss is normal).
    pub join_misses: u32,
}

impl Inventory {
    /// Item index of an object in the bag, if it was seen.
    pub fn item_of(&self, object: i64) -> Option<i64> {
        self.objects.get(&object).map(|x| x.0)
    }

    /// Known once a Join has named the bag.
    pub fn known(&self) -> bool {
        self.container.is_some()
    }

    /// Item index -> quantity in the bag.
    pub fn contents(&self) -> BTreeMap<i64, i64> {
        let mut out = BTreeMap::new();
        for o in &self.bag {
            if let Some((item, n)) = self.objects.get(o) {
                *out.entry(*item).or_default() += n;
            }
        }
        out
    }

    /// Returns true when the bag changed.
    fn apply(&mut self, m: &Message) -> bool {
        match (m.kind, m.code) {
            (Kind::Response, Some(OP_JOIN)) => {
                let Some(Value::Bytes(c)) = m.params.get(&JOIN_BAG_CONTAINER) else { return false };
                self.container = Some(c.clone());
                self.bag = match m.params.get(&JOIN_BAG_SLOTS) {
                    Some(Value::Array(a)) => a.iter().filter_map(Value::int).filter(|o| *o > 0).collect(),
                    _ => Default::default(),
                };
                // object ids are per zone: keep only what this zone's bag holds
                let bag = &self.bag;
                self.objects.retain(|o, _| bag.contains(o));
                self.join_misses = if self.bag.len() >= 3 && self.objects.is_empty() { self.join_misses + 1 } else { 0 };
                true
            }
            (Kind::Event, Some(c)) if c == EV_NEW_SIMPLE_ITEM || EV_NEW_OTHER_ITEMS.contains(&c) => match (m.int(0), m.int(1), m.int(2).or(Some(1))) {
                (Some(o), Some(item), Some(n)) => {
                    self.objects.insert(o, (item, n));
                    self.bag.contains(&o)
                }
                _ => false,
            },
            (Kind::Event, Some(EV_INVENTORY_PUT_ITEM)) => {
                let (Some(o), Some(Value::Bytes(c))) = (m.int(0), m.params.get(&2)) else { return false };
                if self.container.as_ref() == Some(c) { self.bag.insert(o) } else { self.bag.remove(&o) }
            }
            (Kind::Event, Some(EV_INVENTORY_DELETE_ITEM)) => {
                let Some(o) = m.int(0) else { return false };
                self.objects.remove(&o);
                self.bag.remove(&o)
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Harvest {
    pub zone: String,
    pub x: f32,
    pub y: f32,
    pub item: i64,
    pub amount: i64,
    pub ts: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Visit {
    pub zone: String,
    pub from: f64,
    /// Wallet on entering (Join silver), for where the silver went; absent in old sessions.
    #[serde(default)]
    pub silver: Option<f64>,
    /// Bag on entering (item index -> count), when the bag was known: with the wallet it gives
    /// what a town visit really earned (unsold cloth still counts).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bag: Option<BTreeMap<i64, i64>>,
}

fn position(v: Option<&Value>) -> Option<(f32, f32)> {
    match v? {
        Value::Array(a) if a.len() >= 2 => match (&a[0], &a[1]) {
            (Value::Float(x), Value::Float(y)) if x.abs() < 1e5 && y.abs() < 1e5 => Some((*x as f32, *y as f32)),
            _ => None,
        },
        _ => None,
    }
}

#[derive(Debug, Serialize, Clone)]
pub struct Suggestion {
    pub item: String, // T3_FIBER
    pub kind: String, // fiber
    pub tier: u8,
    /// Share of the zone's most abundant resource, 0..1.
    pub abundance: f64,
    pub city: String,
    pub price: u64,
}

impl Session {
    /// Applies one message. Returns true when the state shown to the player changed.
    pub fn apply(&mut self, ts: f64, m: &Message) -> bool {
        self.first_ts.get_or_insert(ts);
        self.last_ts = Some(ts);
        let bag_changed = self.inventory.apply(m);
        bag_changed | self.apply_session(ts, m)
    }

    fn apply_session(&mut self, ts: f64, m: &Message) -> bool {
        if self.apply_nodes(m) {
            return true;
        }
        if self.own_id.is_none() && m.kind == Kind::Event && m.code == Some(EV_HARVEST_FINISHED) {
            if self.pending_harvests.len() < 20 {
                self.pending_harvests.push((ts, m.clone()));
            }
            return false;
        }
        match (m.kind, m.code) {
            (Kind::Response, Some(OP_JOIN)) => {
                self.own_id = m.int(0);
                // a new map: harvests from before it are not ours to count
                self.pending_harvests.clear();
                if let Some(name) = m.str(2) {
                    self.player = Some(name.to_string());
                }
                self.pos = position(m.params.get(&JOIN_POSITION));
                if let Some(zone) = m.str(8) {
                    self.zone = Some(zone.to_string());
                    if self.zones.last().map(String::as_str) != Some(zone) {
                        self.zones.push(zone.to_string());
                    }
                    let silver = m.int(JOIN_SILVER).map(|r| r as f64 / FIXED).or(self.silver_now);
                    let bag = self.inventory.known().then(|| self.inventory.contents());
                    self.visits.push(Visit { zone: zone.to_string(), from: ts, silver, bag });
                }
                if let Some(raw) = m.int(JOIN_SILVER) {
                    self.set_silver(raw);
                }
                if let Some(ticks) = m.int(JOIN_PREMIUM_UNTIL) {
                    self.premium_until = Some((ticks - 621_355_968_000_000_000) / 10_000_000);
                }
                true
            }
            (Kind::Event, Some(EV_HARVEST_FINISHED)) if self.is_me(m) => {
                let amount: i64 = [5, 6, 7].iter().map(|k| m.int(*k).unwrap_or(0).max(0)).sum();
                match (m.int(4), amount > 0) {
                    (Some(item), true) => {
                        *self.gathered.entry(item).or_default() += amount;
                        let bonus = m.int(7).unwrap_or(0).max(0);
                        if bonus > 0 {
                            *self.premium_gathered.entry(item).or_default() += bonus;
                        }
                        self.swings += 1;
                        if let Some(n) = m.int(3) {
                            self.node = Some(n);
                            self.nodes.entry(n).or_default().item = Some(item);
                        }
                        if let (Some(zone), Some((x, y))) = (self.zone.clone(), self.pos) {
                            self.harvests.push(Harvest { zone, x, y, item, amount, ts });
                        }
                        true
                    }
                    _ => false,
                }
            }
            (Kind::Event, Some(EV_UPDATE_FAME)) => {
                self.adopt(m);
                if !self.is_me(m) {
                    return false;
                }
                let gained = m.int(2).unwrap_or(0) as f64 / FIXED;
                self.fame += gained;
                if let Some(z) = &self.zone {
                    *self.fame_by_zone.entry(z.clone()).or_default() += gained;
                    if m.params.contains_key(&FAME_KILL) {
                        *self.kill_fame_by_zone.entry(z.clone()).or_default() += gained;
                        *self.kills_by_zone.entry(z.clone()).or_default() += 1;
                    }
                }
                true
            }
            (Kind::Event, Some(EV_DESTINY_PROGRESS)) => {
                let ids = ints(m.params.get(&1));
                let share = |i: usize| match m.params.get(&3) {
                    Some(Value::Array(a)) => match a.get(i) { Some(Value::Float(f)) => *f, Some(Value::Int(n)) => *n as f64, _ => 0.0 },
                    _ => 0.0,
                };
                let fame = |i: usize| match m.params.get(&4) {
                    Some(Value::Array(a)) => a.get(i).and_then(Value::str).map_or(0.0, |s| s.trim_matches(|c: char| !c.is_ascii_digit()).parse::<f64>().unwrap_or(0.0) / 10_000.0),
                    _ => 0.0,
                };
                let v: Vec<(i64, f64, f64)> = ids.iter().enumerate().map(|(i, id)| (*id, share(i), fame(i))).collect();
                let changed = !v.is_empty() && v != self.destiny_progress;
                if changed {
                    self.destiny_progress = v;
                }
                changed
            }
            (Kind::Event, Some(EV_DESTINY)) => {
                // sent only to its owner; the actor id is not checked (it differs from the object id)
                let v = ints(m.params.get(&DESTINY_UNLOCKED));
                let lv = ints(m.params.get(&DESTINY_LEVELS));
                let changed = !v.is_empty() && (v != self.destiny || lv != self.destiny_levels);
                if changed {
                    self.destiny = v;
                    self.destiny_levels = lv;
                }
                changed
            }
            (Kind::Event, Some(EV_FOCUS_UPDATE)) => {
                let left = match m.params.get(&FOCUS_LEFT) {
                    Some(Value::Float(f)) => Some(*f),
                    Some(Value::Int(i)) => Some(*i as f64),
                    _ => None,
                };
                match (self.is_me(m), left) {
                    (true, Some(f)) if f >= 0.0 => {
                        let delta = match m.params.get(&2) {
                            Some(Value::Float(d)) => *d,
                            Some(Value::Int(d)) => *d as f64,
                            _ => 0.0,
                        };
                        if delta < 0.0 {
                            let island = self.zone.as_deref().is_some_and(|z| z.starts_with("@ISLAND@"));
                            self.focus_spent.push((ts, island, -delta));
                        }
                        self.focus = Some((f, ts));
                        true
                    }
                    _ => false,
                }
            }
            (Kind::Event, Some(EV_UPDATE_MONEY)) => {
                self.adopt(m);
                match (self.is_me(m), m.int(1)) {
                    (true, Some(raw)) => {
                        self.set_silver(raw);
                        true
                    }
                    _ => false,
                }
            }
            (Kind::Request, Some(OP_MOVE)) => {
                if let Some(p) = position(m.params.get(&1)) {
                    self.pos = Some(p);
                }
                false
            }
            (Kind::Event, Some(EV_OTHER_GRABBED_LOOT)) => {
                // param 0 is the looter's object id (2026-11-27 capture), 2 the name
                let by_name = self.player.is_some() && m.str(2) == self.player.as_deref();
                if !by_name && !self.is_me(m) {
                    return false;
                }
                let amount = m.int(5).unwrap_or(0);
                let zone = self.zone.clone().unwrap_or_default();
                if m.params.get(&3).and_then(Value::bool) == Some(true) {
                    self.looted_silver += amount as f64 / FIXED;
                    *self.loot_silver_by_zone.entry(zone).or_default() += amount as f64 / FIXED;
                } else if let Some(item) = m.int(4) {
                    *self.looted.entry(item).or_default() += amount;
                    *self.loot_by_zone.entry(zone).or_default().entry(item).or_default() += amount;
                }
                true
            }
            _ => false,
        }
    }

    /// Node bookkeeping. Returns true when the card of the node being harvested changed.
    fn apply_nodes(&mut self, m: &Message) -> bool {
        match (m.kind, m.code) {
            (Kind::Response, Some(OP_JOIN)) => {
                self.nodes.clear();
                self.node = None;
                false
            }
            (Kind::Request, Some(OP_HARVEST_START)) => {
                self.node = m.int(1);
                true
            }
            (Kind::Event, Some(EV_HARVESTABLE_LIST)) => {
                let (ids, types, tiers, charges) =
                    (ints(m.params.get(&0)), ints(m.params.get(&1)), ints(m.params.get(&2)), ints(m.params.get(&4)));
                for (i, id) in ids.iter().enumerate() {
                    let n = self.nodes.entry(*id).or_default();
                    n.kind = types.get(i).and_then(|t| node_kind(*t)).or(n.kind);
                    n.tier = tiers.get(i).map_or(n.tier, |t| *t as u8);
                    n.charges = charges.get(i).copied().unwrap_or(n.charges);
                }
                false
            }
            (Kind::Event, Some(EV_HARVESTABLE)) => {
                if let Some(id) = m.int(0) {
                    let n = self.nodes.entry(id).or_default();
                    n.kind = m.int(5).and_then(node_kind).or(n.kind);
                    n.tier = m.int(7).map_or(n.tier, |t| t as u8);
                    n.charges = m.int(10).unwrap_or(n.charges);
                    n.enchant = m.int(11).map_or(n.enchant, |e| e as u8);
                }
                false
            }
            (Kind::Event, Some(EV_HARVESTABLE_CHANGE)) => {
                let Some(id) = m.int(0) else { return false };
                if let Some(n) = self.nodes.get_mut(&id) {
                    n.charges = m.int(1).unwrap_or(n.charges);
                    n.enchant = m.int(2).map_or(n.enchant, |e| e as u8);
                }
                self.node == Some(id)
            }
            _ => false,
        }
    }

    fn node_card(&self, data: &GameData, prices: Option<&Prices>) -> Option<NodeCard> {
        let n = self.nodes.get(&self.node?)?;
        let exact = n.item.and_then(|i| data.items.get(&i));
        let id = match exact {
            Some(it) => it.id.clone(),
            None => {
                let base = profit::raw_id(n.tier, n.kind?);
                if n.enchant > 0 { format!("{base}_LEVEL{0}@{0}", n.enchant) } else { base }
            }
        };
        let raw = profit::raw(&id)?;
        // this resource's own swings (one Harvest per swing): yields differ a lot by tier
        let own: Vec<i64> = self.harvests.iter().filter(|h| data.items.get(&h.item).is_some_and(|i| i.id == id)).map(|h| h.amount).collect();
        let units: i64 = self.gathered.values().sum();
        let per_swing = if own.is_empty() {
            (self.swings > 0).then(|| units as f64 / self.swings as f64)
        } else {
            Some(own.iter().sum::<i64>() as f64 / own.len() as f64)
        };
        let units_left = per_swing.map(|p| (p * n.charges as f64).round() as i64);
        let best = prices.and_then(|p| p.best(&id));
        Some(NodeCard {
            kind: raw.kind.to_lowercase(),
            tier: raw.tier,
            enchant: raw.enchant,
            charges: n.charges,
            name: exact.map(|i| i.name.clone()),
            item: id,
            per_swing,
            units_left,
            city: best.map(|(c, _)| c.to_string()),
            price: best.map(|(_, q)| q.sell_min),
            value_left: match (units_left, best) {
                (Some(u), Some((_, q))) => Some(u * q.sell_min as i64),
                _ => None,
            },
        })
    }

    /// Fame and money updates go only to their owner, so before the first map change
    /// (the app started mid-game) their actor id is the player's own id.
    fn adopt(&mut self, m: &Message) {
        if self.own_id.is_none() {
            self.own_id = m.int(0);
            for (ts, h) in std::mem::take(&mut self.pending_harvests) {
                if self.is_me(&h) {
                    self.apply_session(ts, &h);
                }
            }
        }
    }

    fn set_silver(&mut self, raw: i64) {
        let silver = raw as f64 / FIXED;
        self.silver_start.get_or_insert(silver);
        self.silver_now = Some(silver);
    }

    fn is_me(&self, m: &Message) -> bool {
        self.own_id.is_some() && m.int(0) == self.own_id
    }

    /// The player is known (own id seen), so gathering counts.
    pub fn tracking(&self) -> bool {
        self.own_id.is_some()
    }

    /// Starts over, keeping who and where the player is.
    pub fn restart(&mut self) {
        *self = Session {
            player: self.player.take(),
            own_id: self.own_id,
            zone: self.zone.clone(),
            premium_until: self.premium_until,
            pos: self.pos,
            inventory: std::mem::take(&mut self.inventory),
            nodes: std::mem::take(&mut self.nodes),
            node: self.node,
            ..Default::default()
        };
        self.zones.extend(self.zone.clone());
        if let (Some(z), Some(t)) = (self.zone.clone(), self.last_ts) {
            self.visits.push(Visit { zone: z, from: t, silver: self.silver_now, bag: None });
        }
    }

    /// After a restart of the app or a long pause the player may be elsewhere (and have a new
    /// object id): show no zone until the next Join.
    /// Keeps the zone but not the object id (it is learnt again from the next fame or loot).
    pub fn forget_player(&mut self) {
        self.own_id = None;
    }

    pub fn forget_zone(&mut self) {
        self.zone = None;
        self.own_id = None;
        self.pos = None;
    }

    /// Seconds spent per zone, from the visit list (the last visit runs to `last_ts`).
    fn seconds_by_zone(&self) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        for (i, v) in self.visits.iter().enumerate() {
            let end = self.visits.get(i + 1).map(|n| n.from).or(self.last_ts).unwrap_or(v.from);
            *out.entry(v.zone.clone()).or_default() += (end - v.from).max(0.0);
        }
        out
    }

    pub fn hours(&self) -> f64 {
        match (self.first_ts, self.last_ts) {
            (Some(a), Some(b)) if b > a => (b - a) / 3600.0,
            _ => 0.0,
        }
    }

    pub fn silver_delta(&self) -> Option<f64> {
        Some(self.silver_now? - self.silver_start?)
    }

    /// Item ids whose prices the current view needs: the zone's raw resources and every
    /// gathered raw resource with its refining inputs.
    pub fn wanted_prices(&self, data: &GameData) -> Vec<String> {
        let mut v: Vec<String> = self
            .zone
            .as_ref()
            .and_then(|z| data.zones.get(z))
            .map(|z| z.resources.iter().map(|r| profit::raw_id(r.tier, &r.kind)).collect())
            .unwrap_or_default();
        for index in self.bag_items().keys() {
            if let Some(item) = data.items.get(index) {
                v.extend(profit::wanted(&item.id, &data.recipes));
            }
        }
        if let Some(card) = self.node_card(data, None) {
            v.push(card.item);
        }
        if let Some(z) = &self.zone {
            for (n, _) in data.nearby(z, NEARBY_HOPS) {
                v.extend(data.zones[&n].resources.iter().map(|r| profit::raw_id(r.tier, &r.kind)));
            }
        }
        v.extend(self.loot_to_sell().keys().filter_map(|i| data.items.get(i)).map(|i| i.id.clone()));
        // trade goods always: the agent does not know the app's focus, and a stable list keeps
        // the price refresh quiet
        v.extend(data.goods.iter().map(|g| g.0.clone()));
        v.sort();
        v.dedup();
        v
    }

    /// PvE per zone: (zone, seconds, kill fame, looted items, looted silver, kills), zones with kills or loot.
    fn pve_totals(&self) -> Vec<PveTotals> {
        let secs = self.seconds_by_zone();
        let mut zones: Vec<&String> = self.kill_fame_by_zone.keys().chain(self.loot_by_zone.keys()).chain(self.loot_silver_by_zone.keys()).collect();
        zones.sort();
        zones.dedup();
        zones
            .into_iter()
            .filter(|z| !z.is_empty())
            .map(|z| {
                (
                    z.clone(),
                    secs.get(z).copied().unwrap_or(0.0),
                    self.kill_fame_by_zone.get(z).copied().unwrap_or(0.0),
                    self.loot_by_zone.get(z).cloned().unwrap_or_default(),
                    self.loot_silver_by_zone.get(z).copied().unwrap_or(0.0),
                    self.kills_by_zone.get(z).copied().unwrap_or(0),
                    (self.fame_by_zone.get(z).copied().unwrap_or(0.0) - self.kill_fame_by_zone.get(z).copied().unwrap_or(0.0)).max(0.0),
                )
            })
            .collect()
    }

    /// Looted things to sell: the real bag minus raw resources (those have their own plans),
    /// or this session's loot while the bag is not known.
    fn loot_to_sell(&self) -> BTreeMap<i64, i64> {
        if self.inventory.known() {
            let looted: std::collections::BTreeSet<&i64> = self.loot_by_zone.values().flat_map(|m| m.keys()).collect();
            self.inventory.contents().into_iter().filter(|(i, _)| looted.contains(i)).collect()
        } else {
            self.looted.clone()
        }
    }

    /// City whose market window the player can open: the royal cities and Caerleon (the Black
    /// Market sits there; market.rs tells its orders apart). Only the live market uses this.
    pub fn city(&self, data: &GameData) -> Option<String> {
        let name = data.zone_name(self.zone.as_ref()?);
        let name = name.trim_end_matches(" Market");
        (crate::prices::CITIES.contains(&name) || name == "Caerleon").then(|| name.to_string())
    }

    /// Where the session's time went: open world, towns (and their markets), instances
    /// (dungeons, Mists, island), other; plus minutes spent harvesting (swings under a minute
    /// apart) and the fame earned in towns (refining/crafting lumps, origin not decoded).
    fn time_split(&self, data: &GameData) -> TimeSplit {
        let town = |z: &str| is_town(data, z);
        let mut t = TimeSplit::default();
        for (z, secs) in self.seconds_by_zone() {
            let s = secs.round() as u64;
            if town(&z) {
                t.town += s;
                t.town_fame += self.fame_by_zone.get(&z).copied().unwrap_or(0.0).round() as i64;
            } else if z.starts_with('@') {
                t.instance += s;
            } else if data.zones.contains_key(&z) {
                t.field += s;
            } else {
                t.other += s;
            }
        }
        // wallet change while in each kind of place: town = sales minus buys and fees
        for (i, v) in self.visits.iter().enumerate() {
            let end = self.visits.get(i + 1).map_or(self.silver_now, |n| n.silver);
            let Some(d) = v.silver.zip(end).map(|(a, b)| (b - a).round() as i64) else { continue };
            if town(&v.zone) {
                t.town_wallet += d;
            } else if v.zone.starts_with('@') {
                t.instance_wallet += d;
            } else {
                t.field_wallet += d;
            }
        }
        let mut ts: Vec<f64> = self.harvests.iter().map(|h| h.ts).collect();
        ts.sort_by(f64::total_cmp);
        t.harvesting = ts.windows(2).map(|w| w[1] - w[0]).filter(|d| *d < 60.0).sum::<f64>().round() as u64;
        t
    }

    /// A game patch shows as (a) bags that never match their items (event codes moved) or
    /// (b) harvests of something that is not a raw resource (item indexes moved: refresh the
    /// game data). Either makes every number on screen wrong without any error.
    fn patch_warning(&self, data: &GameData) -> Option<String> {
        let odd = self.gathered.keys().any(|i| data.items.get(i).and_then(|it| profit::raw(&it.id)).is_none());
        if self.inventory.join_misses >= 2 {
            Some("The game may have been patched: the bag cannot be read (event codes may have moved). Update the app.".into())
        } else if odd {
            Some("The game may have been patched: a harvest is not a resource (game data is stale). Update the app.".into())
        } else {
            None
        }
    }

    /// Today's (local day from `day_start`) gathering, town wallet, island visits and dungeon
    /// runs over this session and the earlier ones: what the daily checklist ticks by itself.
    pub fn today(&self, past: &[Session], data: &GameData, prices: Option<&Prices>, day_start: f64, resource: &str) -> Today {
        let mut t = Today { silver: self.silver_now.map(|s| s.round() as i64), ..Default::default() };
        let mut items: BTreeMap<i64, i64> = BTreeMap::new();
        let mut runs = std::collections::HashSet::new();
        let mut island_visits: Vec<BTreeMap<i64, i64>> = Vec::new();
        for s in past.iter().chain(std::iter::once(self)).filter(|s| s.last_ts.is_some_and(|l| l >= day_start)) {
            for h in s.harvests.iter().filter(|h| h.ts >= day_start) {
                *items.entry(h.item).or_default() += h.amount;
            }
            for (i, v) in s.visits.iter().enumerate() {
                let next = s.visits.get(i + 1);
                let end = next.map(|n| n.from).or(s.last_ts).unwrap_or(v.from);
                if end < day_start {
                    continue;
                }
                if data.zone_name(&v.zone).starts_with("Bank of") {
                    // the profile resource into the bank today: bag on entering minus bag on leaving
                    let live = std::ptr::eq(s, self) && next.is_none() && self.inventory.known();
                    let end = next.and_then(|n| n.bag.clone()).or_else(|| live.then(|| self.inventory.contents()));
                    if let (Some(a), Some(b)) = (&v.bag, end) {
                        let fiber = |m: &BTreeMap<i64, i64>, tier: u8| -> i64 {
                            m.iter().filter(|(i, _)| data.items.get(i).and_then(|it| profit::raw(&it.id)).is_some_and(|r| r.kind == resource && r.tier >= tier)).map(|(_, n)| *n).sum()
                        };
                        t.banked += fiber(a, 4) - fiber(&b, 4);
                    }
                }
                if is_town(data, &v.zone) {
                    let name = data.zone_name(&v.zone).trim_end_matches(" Market").to_string();
                    if !t.towns.contains(&name) {
                        t.towns.push(name.clone());
                    }
                    let after = next.map_or(s.silver_now, |n| n.silver);
                    let wallet = v.silver.zip(after).map_or(0, |(a, b)| (b - a).round() as i64);
                    t.town_gain += wallet;
                    if wallet > 0 { t.market_in += wallet } else { t.market_out -= wallet }
                    // the bag on leaving: the next entry's, or the live bag for the visit going on
                    let live = std::ptr::eq(s, self) && next.is_none() && self.inventory.known();
                    let end = next.and_then(|n| n.bag.clone()).or_else(|| live.then(|| self.inventory.contents()));
                    let bag = match (prices, &v.bag, &end) {
                        (Some(p), Some(a), Some(b)) => Some(value_known(data, p, b) - value_known(data, p, a)),
                        _ => None,
                    };
                    let row = match t.town_visits.iter_mut().find(|r| r.name == name) {
                        Some(r) => r,
                        None => {
                            t.town_visits.push(TownDay { name, ..Default::default() });
                            t.town_visits.last_mut().unwrap()
                        }
                    };
                    row.wallet += wallet;
                    if let Some(b) = bag {
                        row.bag = Some(row.bag.unwrap_or(0) + b);
                    }
                } else if v.zone.starts_with("@ISLAND@") {
                    let after = next.map_or(s.silver_now, |n| n.silver);
                    t.island_wallet += v.silver.zip(after).map_or(0, |(a, b)| (b - a).round() as i64);
                    let live = std::ptr::eq(s, self) && next.is_none() && self.inventory.known();
                    let bag_end = next.and_then(|n| n.bag.clone()).or_else(|| live.then(|| self.inventory.contents()));
                    if let (Some(a), Some(b)) = (&v.bag, bag_end) {
                        let mut island = BTreeMap::new();
                        for i in a.keys().chain(b.keys()) {
                            island.insert(*i, b.get(i).copied().unwrap_or(0) - a.get(i).copied().unwrap_or(0));
                        }
                        island_visits.push(island);
                    }
                    t.island_visits += 1;
                    t.island_minutes += ((end - v.from.max(day_start)).max(0.0) / 60.0).round() as u64;
                } else if v.zone.starts_with("@RANDOMDUNGEON@") {
                    runs.insert(v.zone.clone());
                }
            }
        }
        t.runs = runs.len();
        let mut net: BTreeMap<i64, i64> = BTreeMap::new();
        for m in &island_visits {
            for (i, n) in m {
                *net.entry(*i).or_default() += n;
            }
        }
        for (index, n) in net.into_iter().filter(|(_, n)| *n != 0) {
            let it = data.items.get(&index);
            t.island_bag.push(ItemCount {
                id: it.map_or_else(|| format!("#{index}"), |i| i.id.clone()),
                name: it.map_or_else(|| format!("item #{index}"), |i| i.name.clone()),
                tier: it.and_then(|i| i.tier()),
                count: n,
            });
        }
        for (index, n) in &items {
            let it = data.items.get(index);
            if it.and_then(|i| profit::raw(&i.id)).is_some_and(|r| r.kind == resource) {
                t.units += n;
            }
            t.gathered.push(ItemCount {
                id: it.map_or_else(|| format!("#{index}"), |i| i.id.clone()),
                name: it.map_or_else(|| format!("item #{index}"), |i| i.name.clone()),
                tier: it.and_then(|i| i.tier()),
                count: *n,
            });
        }
        t
    }

    /// Chill-zone candidates: blue zones (players cannot attack you) within 6 map changes whose
    /// main resource is yours (profile), nearest first. The player marks real chill zones
    /// by hand in the app; mob pressure is not measured yet.
    pub fn chill_candidates(&self, data: &GameData, resource: &str) -> Vec<ZoneRef> {
        let Some(here) = self.zone.as_ref() else { return vec![] };
        let kind = resource.to_lowercase();
        let mut out: Vec<(u8, ZoneRef)> = data
            .nearby(here, 6)
            .into_iter()
            .chain(std::iter::once((here.clone(), 0)))
            .filter_map(|(z, hops)| {
                let p = data.zones.get(&z)?;
                let top = p.resources.iter().max_by_key(|r| r.amount)?;
                (p.safety == "blue" && top.kind == kind).then(|| (hops, ZoneRef { id: z.clone(), name: data.zone_name(&z), tier: p.tier, hops }))
            })
            .collect();
        out.sort_by_key(|(h, z)| (*h, std::cmp::Reverse(z.tier)));
        out.into_iter().map(|(_, z)| z).take(5).collect()
    }

    /// The blue walk between home and the resource's bonus city for carrying it: towards the bonus city until
    /// it was visited today (`been`), then back home. Markets count as their city. None while
    /// the zone is unknown.
    /// The haul walk between home and the bonus city (back home once you have been there):
    /// the safe leg (blue only) and, when it is shorter, the fast leg (up to `risk`).
    pub fn walk(&self, data: &GameData, home: &str, bonus: &str, been: bool, risk: &str) -> Option<Walk> {
        let id = |name: &str| crate::gamedata::CITY_IDS.iter().find(|c| c.0 == name).map(|c| c.1.to_string());
        if home == bonus {
            return None;
        }
        let (from, to) = if been { (bonus, home) } else { (home, bonus) };
        let (a, b) = (id(from)?, id(to)?);
        let here = self.zone.as_ref().map(|z| {
            let name = data.zone_name(z);
            id(name.trim_end_matches(" Market")).unwrap_or_else(|| z.clone())
        });
        let leg = |path: Vec<String>| {
            let at = here.as_ref().and_then(|h| path.iter().position(|z| z == h));
            let steps: Vec<WalkStep> = path
                .iter()
                .map(|z| WalkStep { name: data.zone_name(z), safety: data.zones.get(z).map_or("city".into(), |p| p.safety.clone()) })
                .collect();
            Leg { next: at.and_then(|i| steps.get(i + 1)).map(|s| s.name.clone()), at, steps }
        };
        let safe = data.blue_path(&a, &b).map(leg);
        let fast = data.path(&a, &b, risk).filter(|f| safe.as_ref().is_none_or(|s| f.len() < s.steps.len())).map(leg);
        if safe.is_none() && fast.is_none() {
            return None;
        }
        Some(Walk { to: to.into(), safe, fast })
    }

    /// This session's dungeon and Mists runs, one per instance id.
    fn runs(&self, data: &GameData) -> Vec<Run> {
        let secs = self.seconds_by_zone();
        let mut out: Vec<Run> = Vec::new();
        let mut seen: std::collections::HashMap<String, usize> = Default::default();
        for (i, v) in self.visits.iter().enumerate() {
            let z = &v.zone;
            if !(z.starts_with("@RANDOMDUNGEON@") || z.starts_with("@MISTS@")) {
                continue;
            }
            let end = self.visits.get(i + 1).map_or(self.silver_now, |n| n.silver);
            let wallet = v.silver.zip(end).map(|(a, b)| (b - a).round() as i64);
            if let Some(&at) = seen.get(z) {
                // the same instance again (back from a sub-zone): add to its row
                if let Some(w) = wallet {
                    out[at].wallet = Some(out[at].wallet.unwrap_or(0) + w);
                }
                continue;
            }
            seen.insert(z.clone(), out.len());
            let kf = self.kill_fame_by_zone.get(z).copied().unwrap_or(0.0);
            out.push(Run {
                name: data.zone_name(z),
                start: v.from as i64,
                seconds: secs.get(z).copied().unwrap_or(0.0).round() as u64,
                kills: self.kills_by_zone.get(z).copied().unwrap_or(0),
                kill_fame: kf.round() as i64,
                other_fame: (self.fame_by_zone.get(z).copied().unwrap_or(0.0) - kf).max(0.0).round() as i64,
                loot_silver: self.loot_silver_by_zone.get(z).copied().unwrap_or(0.0).round() as i64,
                wallet,
            });
        }
        out
    }

    /// One line of the session list: what was done, what it is worth now, what the wallet did.
    fn row(&self, data: &GameData, prices: Option<&Prices>) -> SessionRow {
        let kill_fame: f64 = self.kill_fame_by_zone.values().sum();
        let gathered_value = prices.map(|p| value_known(data, p, &self.gathered));
        SessionRow {
            start: self.first_ts.unwrap_or(0.0) as i64,
            seconds: (self.hours() * 3600.0).round() as u64,
            field: self.time_split(data).field,
            units: self.gathered.values().sum(),
            gathered_value,
            kill_fame: kill_fame.round() as i64,
            fame: self.fame.round() as i64,
            looted_silver: self.looted_silver.round() as i64,
            estimated: gathered_value.map(|v| v + self.looted_silver.round() as i64),
            wallet: self.silver_delta().map(|s| s.round() as i64),
            premium: self.premium_until.zip(self.first_ts).is_some_and(|(u, f)| u as f64 > f),
        }
    }

    /// Royal city fewest map changes away from the current zone (any zone colour): where the bag
    /// is taken first, the start of its teleports.
    fn nearest_city(&self, data: &GameData) -> Option<String> {
        let mut seen = std::collections::HashSet::from([self.zone.clone()?]);
        let mut queue = std::collections::VecDeque::from([self.zone.clone()?]);
        while let Some(z) = queue.pop_front() {
            if let Some((name, _)) = crate::gamedata::CITY_IDS.iter().find(|c| c.1 == z) {
                return Some(name.to_string());
            }
            for n in data.links.get(&z).into_iter().flatten() {
                if seen.insert(n.clone()) {
                    queue.push_back(n.clone());
                }
            }
        }
        None
    }

    /// What the bag advice works on: the real bag when known, else this session's harvest.
    fn bag_items(&self) -> BTreeMap<i64, i64> {
        if self.inventory.known() { self.inventory.contents() } else { self.gathered.clone() }
    }

    /// Resource value of a zone: sum of abundance x best price over its resources.
    /// Comparable between zones (same scale), not silver per hour.
    fn zone_value(data: &GameData, prices: &Prices, zone: &str) -> Option<(f64, Option<(String, u8)>)> {
        let z = data.zones.get(zone)?;
        let mut total = 0.0;
        let mut top: Option<(f64, String, u8)> = None;
        for r in &z.resources {
            let Some((_, q)) = prices.best(&profit::raw_id(r.tier, &r.kind)) else { continue };
            let v = r.amount as f64 * q.sell_min as f64;
            total += v;
            if top.as_ref().is_none_or(|t| v > t.0) {
                top = Some((v, r.kind.clone(), r.tier));
            }
        }
        (total > 0.0).then(|| (total, top.map(|(_, k, t)| (k, t))))
    }

    /// Better zones within NEARBY_HOPS, best first.
    fn nearby(&self, data: &GameData, prices: &Prices, past: &[Session]) -> Vec<NearbyZone> {
        let Some(here) = &self.zone else { return vec![] };
        let here_value = Self::zone_value(data, prices, here).map(|v| v.0);
        let mut out: Vec<NearbyZone> = data
            .nearby(here, NEARBY_HOPS)
            .into_iter()
            .filter_map(|(id, hops)| {
                let (value, top) = Self::zone_value(data, prices, &id)?;
                let z = &data.zones[&id];
                let own = {
                    let (mut secs, mut items) = (0.0, BTreeMap::new());
                    for (_, s2, _, i2) in past.iter().chain(std::iter::once(self)).flat_map(|p| p.zone_totals(Some(&id))) {
                        secs += s2;
                        for (k, v) in i2 {
                            *items.entry(k).or_default() += v;
                        }
                    }
                    value_of(data, prices, &items).filter(|_| secs > 180.0).map(|v| (v as f64 / (secs / 3600.0)).round() as i64)
                };
                Some(NearbyZone {
                    name: data.zone_name(&id),
                    id,
                    hops,
                    tier: z.tier,
                    biome: z.biome.clone(),
                    safety: z.safety.clone(),
                    top: top.map(|(kind, tier)| NearbyResource { kind, tier }),
                    value,
                    vs_here: here_value.map(|h| value / h),
                    own_per_hour: own,
                })
            })
            .collect();
        out.sort_by(|a, b| b.value.total_cmp(&a.value));
        out.truncate(12);
        out
    }

    /// Most valuable resource of the zone: abundance x best royal-city price.
    fn suggestion(&self, data: &GameData, prices: &Prices) -> Option<Suggestion> {
        let zone = data.zones.get(self.zone.as_ref()?)?;
        let top = zone.resources.iter().map(|r| r.amount).max()? as f64;
        zone.resources
            .iter()
            .filter_map(|r| {
                let item = profit::raw_id(r.tier, &r.kind);
                let (city, q) = prices.best(&item)?;
                let abundance = r.amount as f64 / top;
                Some((abundance * q.sell_min as f64, Suggestion { item, kind: r.kind.clone(), tier: r.tier, abundance, city: city.into(), price: q.sell_min }))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, s)| s)
    }

    /// What the app shows: names resolved, rates computed.
    /// Time, fame and harvests per zone. `only`: one zone.
    fn zone_totals(&self, only: Option<&str>) -> Vec<(String, f64, f64, BTreeMap<i64, i64>)> {
        let secs = self.seconds_by_zone();
        let mut zones: Vec<String> = secs.keys().cloned().collect();
        for h in &self.harvests {
            if !zones.contains(&h.zone) {
                zones.push(h.zone.clone());
            }
        }
        zones
            .into_iter()
            .filter(|z| only.is_none_or(|o| o == z))
            .map(|z| {
                let mut items = BTreeMap::new();
                for h in self.harvests.iter().filter(|h| h.zone == z) {
                    *items.entry(h.item).or_default() += h.amount;
                }
                let fame = self.fame_by_zone.get(&z).copied().unwrap_or(0.0);
                (z.clone(), secs.get(&z).copied().unwrap_or(0.0), fame, items)
            })
            .collect()
    }

    pub fn view(&self, data: &GameData, capture: &str, prices: Option<&Prices>, now: i64) -> View {
        self.view_with_history(data, capture, prices, now, &[], 0)
    }

    /// `past`: archived sessions, for "last time in this zone".
    /// `station_price`: refining station price per 100 nutrition (0 = fee not counted).
    pub fn view_with_history(&self, data: &GameData, capture: &str, prices: Option<&Prices>, now: i64, past: &[Session], station_price: u64) -> View {
        let item = |(index, n): (&i64, &i64)| {
            let it = data.items.get(index);
            ItemCount {
                id: it.map_or_else(|| format!("#{index}"), |i| i.id.clone()),
                name: it.map_or_else(|| format!("item #{index}"), |i| i.name.clone()),
                tier: it.and_then(|i| i.tier()),
                count: *n,
            }
        };
        let hours = self.hours();
        View {
            capture: capture.to_string(),
            tracking: self.tracking(),
            player: self.player.clone(),
            zone: self.zone.as_ref().map(|id| ZoneView {
                id: id.clone(),
                name: data.zone_name(id),
                profile: data.zones.get(id).cloned(),
            }),
            route: self.zones.iter().map(|z| data.zone_name(z)).collect(),
            seconds: (hours * 3600.0).round() as u64,
            fame: self.fame.round() as i64,
            fame_per_hour: if hours > 0.05 { Some((self.fame / hours).round() as i64) } else { None },
            silver_delta: self.silver_delta().map(|s| s.round() as i64),
            looted_silver: self.looted_silver.round() as i64,
            gathered: self.gathered.iter().map(item).collect(),
            looted: self.looted.iter().map(item).collect(),
            warning: self.patch_warning(data),
            chill_candidates: Vec::new(),
            advice: None,
            premium_gathered: self.premium_gathered.iter().map(item).collect(),
            premium_gathered_value: prices.map(|p| value_known(data, p, &self.premium_gathered)),
            time_split: self.time_split(data),
            runs: {
                let mut r: Vec<Run> = past.iter().chain(std::iter::once(self)).flat_map(|s| s.runs(data)).collect();
                r.sort_by_key(|x| std::cmp::Reverse(x.start));
                r.truncate(10);
                r
            },
            history: std::iter::once(self)
                .chain(past.iter().rev().filter(|s| s.hours() >= 10.0 / 60.0))
                .take(11)
                .map(|s| s.row(data, prices))
                .collect(),
            premium: self.premium_until.map(|u| u > now),
            suggestion: prices.and_then(|p| self.suggestion(data, p)),
            plans: prices.map_or_else(Vec::new, |p| {
                let opt = profit::Options { premium: self.premium_until.is_some_and(|u| u > now), station_price, focus_mult: data.focus_mult };
                // standing in a city (or its market): selling right here is a path too
                let here = self.zone.as_ref().map(|z| data.zone_name(z));
                let here = here.as_deref().map(|n| n.trim_end_matches(" Market"));
                let start = self.city(data).or_else(|| self.nearest_city(data));
                let fee = |id: &str, n: u64, a: &str, b: &str| crate::travel::fee(data, id, n, a, b).unwrap_or(0);
                self.bag_items()
                    .iter()
                    .filter_map(|(index, n)| {
                        let it = data.items.get(index)?;
                        let mut plan = profit::plan(&it.id, *n as u64, p, &data.recipes, opt, here, start.as_deref(), &fee, now)?;
                        plan.item = it.name.clone();
                        Some(PlanView { id: it.id.clone(), tier: it.tier(), plan })
                    })
                    .collect()
            }),
            prices_age_min: prices.map(|p| (now - p.fetched) / 60),
            station_price,
            price_error: None,
            recording: None,
            record_armed: false,
            zones_summary: self
                .zone_totals(None)
                .into_iter()
                .filter(|(z, secs, fame, items)| data.zones.contains_key(z) && (*secs > 30.0 || *fame > 0.0 || !items.is_empty()))
                .map(|(z, secs, fame, items)| zone_summary(data, prices, &z, secs, fame, &items, 1))
                .collect(),
            here_before: self.zone.as_ref().filter(|z| data.zones.contains_key(*z)).and_then(|z| {
                let mut secs = 0.0;
                let mut fame = 0.0;
                let mut items: BTreeMap<i64, i64> = BTreeMap::new();
                let mut visits = 0;
                for (_, s2, f2, i2) in past.iter().flat_map(|p| p.zone_totals(Some(z))) {
                    secs += s2;
                    fame += f2;
                    for (k, v) in i2 {
                        *items.entry(k).or_default() += v;
                    }
                    visits += 1;
                }
                (visits > 0).then(|| zone_summary(data, prices, z, secs, fame, &items, visits))
            }),
            here_visits: self.zone.as_ref().map_or_else(Vec::new, |z| visit_rows(past.iter().chain(std::iter::once(self)), data, prices, z)),
            bag: None,
            node: self.node_card(data, prices),
            nearby: prices.map_or_else(Vec::new, |p| self.nearby(data, p, past)),
            city: self.city(data),
            pve: self.pve_totals().into_iter().map(|t| pve_zone(data, prices, t, 1)).collect(),
            pve_best: {
                // instances fold by kind (each dungeon run has its own id); visits = sessions for an
                // open-world zone, runs for an instance kind
                let mut by: BTreeMap<String, (PveTotals, std::collections::BTreeSet<(usize, String)>)> = BTreeMap::new();
                for (i, t) in past.iter().chain(std::iter::once(self)).enumerate().flat_map(|(i, s)| s.pve_totals().into_iter().map(move |t| (i, t))) {
                    let key = crate::gamedata::activity_key(&t.0).to_string();
                    let e = by.entry(key.clone()).or_insert_with(|| ((key, 0.0, 0.0, BTreeMap::new(), 0.0, 0, 0.0), Default::default()));
                    e.0 .1 += t.1;
                    e.0 .2 += t.2;
                    for (k, v) in t.3 {
                        *e.0 .3.entry(k).or_default() += v;
                    }
                    e.0 .4 += t.4;
                    e.0 .5 += t.5;
                    e.0 .6 += t.6;
                    e.1.insert((i, t.0));
                }
                let mut v: Vec<PveZone> = by
                    .into_values()
                    .filter(|(t, _)| t.1 >= PVE_MIN_SECS && t.5 > 0)
                    .map(|(t, visits)| pve_zone(data, prices, t, visits.len()))
                    .collect();
                v.sort_by(|a, b| b.fame_per_hour.cmp(&a.fame_per_hour));
                v.truncate(8);
                v
            },
            loot_sale: prices.map_or_else(Vec::new, |p| {
                let mut v: Vec<LootSale> = self
                    .loot_to_sell()
                    .iter()
                    .filter_map(|(index, n)| {
                        let it = data.items.get(index)?;
                        let (city, q) = p.best(&it.id)?;
                        Some(LootSale { id: it.id.clone(), name: it.name.clone(), tier: it.tier(), count: *n, city: city.into(), price: q.sell_min, total: q.sell_min as i64 * n, age_min: (now - q.seen) / 60 })
                    })
                    .collect();
                v.sort_by(|a, b| b.total.cmp(&a.total));
                v
            }),
            trades: prices.map_or_else(Vec::new, |p| {
                crate::trade::routes(data, p, self.premium_until.is_some_and(|u| u > now), now, self.city(data).as_deref())
            }),
            premium_info: None,
            journals: Vec::new(),
            market: Vec::new(),
            my_orders: Vec::new(),
            today: None,
            walk: None,
            periods: None,
            bank: None,
            bank_value: None,
            bank_kg: 0.0,
            bank_plans: Vec::new(),
            focus: None,
            refine_max: None,
            unlocks: Vec::new(),
            focus_today: (0.0, 0.0),
            farm: Vec::new(),
            bag_source: if self.inventory.known() { "inventory" } else { "session" }.into(),
            inventory: self.inventory.known().then(|| self.inventory.contents().iter().map(item).collect()),
            map: self.zone.as_ref().and_then(|z| {
                let bounds = data.zones.get(z)?.bounds?;
                let points = past
                    .iter()
                    .flat_map(|p| p.harvests.iter().map(|h| (h, false)))
                    .chain(self.harvests.iter().map(|h| (h, true)))
                    .filter(|(h, _)| &h.zone == z)
                    .filter_map(|(h, now)| {
                        let it = data.items.get(&h.item)?;
                        let r = profit::raw(&it.id)?;
                        Some(MapPoint { x: h.x, y: h.y, kind: r.kind.to_lowercase(), tier: r.tier, enchant: r.enchant, amount: h.amount, now })
                    })
                    .collect();
                Some(MapView { bounds, me: self.pos.map(|(x, y)| [x, y]), points })
            }),
        }
        .with_bag()
    }
}

/// (zone, seconds, kill fame, looted items, looted silver, kills)
/// (zone, seconds, kill fame, looted items, looted silver, kills, other fame)
type PveTotals = (String, f64, f64, BTreeMap<i64, i64>, f64, u32, f64);

/// A zone counts in the PvE ranking after this much time there (shorter is a walk-through).
pub const PVE_MIN_SECS: f64 = 300.0;

#[derive(Debug, Serialize)]
pub struct PveZone {
    pub id: String,
    pub name: String,
    /// None for dungeons and other clusters outside the open world.
    pub tier: Option<u8>,
    pub safety: Option<String>,
    pub visits: usize,
    pub seconds: u64,
    /// Fame from kills only (gathering fame left out).
    pub fame: i64,
    pub fame_per_hour: Option<i64>,
    pub kills: u32,
    /// Fame that is not from kills (gathering; in a dungeon a lump of unknown origin, maybe the
    /// chest), kept out of fame_per_hour.
    pub other_fame: i64,
    pub fame_per_kill: Option<i64>,
    pub loot_silver: i64,
    /// Looted items at best royal prices (None without quotes for all of them).
    pub loot_value: Option<i64>,
    /// (loot silver + loot value) per hour.
    pub loot_per_hour: Option<i64>,
}

/// Seconds per kind of place (see Session::time_split).
#[derive(Debug, Serialize, Default)]
pub struct TimeSplit {
    pub field: u64,
    pub town: u64,
    pub instance: u64,
    pub other: u64,
    pub harvesting: u64,
    pub town_fame: i64,
    /// Wallet change during town / open-world / instance visits (visits that recorded it).
    pub town_wallet: i64,
    pub field_wallet: i64,
    pub instance_wallet: i64,
}

/// What went into (positive) or came out of (negative) the banks: the bag on entering a bank
/// minus the bag on leaving it, over every recorded bank visit (bag snapshots exist from
/// 2026-11-27 on, so older deposits are not in it). Per item index.
pub fn bank_ledger(all: &[&Session], data: &GameData) -> BTreeMap<i64, i64> {
    let mut out: BTreeMap<i64, i64> = BTreeMap::new();
    for (k, s) in all.iter().enumerate() {
        for (i, v) in s.visits.iter().enumerate() {
            if !data.zone_name(&v.zone).starts_with("Bank of") {
                continue;
            }
            let live = k + 1 == all.len() && i + 1 == s.visits.len() && s.inventory.known();
            let end = s.visits.get(i + 1).and_then(|n| n.bag.clone()).or_else(|| live.then(|| s.inventory.contents()));
            let (Some(a), Some(b)) = (&v.bag, end) else { continue };
            for (item, n) in a {
                *out.entry(*item).or_default() += n - b.get(item).copied().unwrap_or(0);
            }
            for (item, n) in &b {
                if !a.contains_key(item) {
                    *out.entry(*item).or_default() -= n;
                }
            }
        }
    }
    out.retain(|_, n| *n != 0);
    out
}

/// Totals over `since`..now across sessions, for the Earnings period picker (this session /
/// today / this week). Gathering and the wallet are exact (per harvest, per visit); fame and
/// mob silver are per session and are pro-rated by the share of the session after `since`.
pub fn period(all: &[&Session], data: &GameData, prices: Option<&Prices>, since: f64) -> Period {
    let mut p = Period::default();
    let mut items: BTreeMap<i64, i64> = BTreeMap::new();
    let (mut secs, mut fame, mut kill, mut loot) = (0.0, 0.0, 0.0, 0.0);
    for s in all {
        let (Some(first), Some(last)) = (s.first_ts, s.last_ts) else { continue };
        if last < since {
            continue;
        }
        p.sessions += 1;
        let inside = last - first.max(since);
        let share = if last > first { inside / (last - first) } else { 1.0 };
        secs += inside.max(0.0);
        fame += s.fame * share;
        kill += s.kill_fame_by_zone.values().sum::<f64>() * share;
        loot += s.looted_silver * share;
        for h in s.harvests.iter().filter(|h| h.ts >= since) {
            *items.entry(h.item).or_default() += h.amount;
        }
        for (i, v) in s.visits.iter().enumerate() {
            if v.from < since {
                continue;
            }
            let after = s.visits.get(i + 1).map_or(s.silver_now, |n| n.silver);
            p.wallet += v.silver.zip(after).map_or(0, |(a, b)| (b - a).round() as i64);
        }
    }
    p.seconds = secs.round() as u64;
    p.units = items.values().sum();
    p.value = prices.map(|pr| value_known(data, pr, &items));
    p.fame = fame.round() as i64;
    p.kill_fame = kill.round() as i64;
    p.looted_silver = loot.round() as i64;
    let hours = secs / 3600.0;
    p.per_hour = (hours > 0.05).then(|| ((p.value.unwrap_or(0) + p.looted_silver) as f64 / hours).round() as i64);
    p.fame_per_hour = (hours > 0.05).then(|| (fame / hours).round() as i64);
    p
}

#[derive(Debug, Serialize, Default)]
pub struct Period {
    pub sessions: usize,
    pub seconds: u64,
    /// Units gathered and their worth at today's best prices.
    pub units: i64,
    pub value: Option<i64>,
    pub fame: i64,
    pub kill_fame: i64,
    pub looted_silver: i64,
    /// (gathered value + mob silver) per hour played.
    pub per_hour: Option<i64>,
    pub fame_per_hour: Option<i64>,
    /// Wallet change over the visits in the period.
    pub wallet: i64,
}

#[derive(Debug, Serialize, Default)]
pub struct Periods {
    pub session: Period,
    pub today: Period,
    pub week: Period,
}

/// A royal city, Caerleon, Brecilien or one of their markets.
fn is_town(data: &GameData, z: &str) -> bool {
    let n = data.zone_name(z);
    let base = n.trim_end_matches(" Market");
    crate::prices::CITIES.contains(&base) || base == "Caerleon" || base == "Brecilien"
}

/// Today so far, for the daily checklist (Session::today).
#[derive(Debug, Serialize, Default)]
pub struct Today {
    pub gathered: Vec<ItemCount>,
    /// The profile resource gathered today.
    pub units: i64,
    /// Wallet change during town visits today: sales minus buys and fees.
    pub town_gain: i64,
    /// T4+ of the profile resource put into a bank today (negative: taken out).
    pub banked: i64,
    /// Towns visited today ("Lymhurst", markets folded in).
    pub towns: Vec<String>,
    /// Per town today: wallet change and bag value change (at today's best prices).
    pub town_visits: Vec<TownDay>,
    pub island_visits: usize,
    pub island_minutes: u64,
    /// Wallet change on the island today (seeds, animals bought there: negative).
    pub island_wallet: i64,
    /// Bag change over the island visits today: harvest in (+), seeds and animals put down (-).
    pub island_bag: Vec<ItemCount>,
    /// Town visits that ended with more silver (sales, collected orders) and with less
    /// (purchases, buy orders, fees), each summed.
    pub market_in: i64,
    pub market_out: i64,
    pub runs: usize,
    /// Wallet now.
    pub silver: Option<i64>,
}

/// What a town earned today: wallet change plus the change in the bag's value (cloth not yet
/// sold, fiber left over), so buying fiber, refining and selling show as one number.
#[derive(Debug, Serialize, Default)]
pub struct TownDay {
    pub name: String,
    pub wallet: i64,
    /// None when the bag was not known on entering or leaving.
    pub bag: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ZoneRef {
    pub id: String,
    pub name: String,
    pub tier: u8,
    pub hops: u8,
}

/// Where you are on the blue walk (Session::walk). `at` None = off the route.
#[derive(Debug, Serialize)]
pub struct Walk {
    pub to: String,
    /// Blue zones only.
    pub safe: Option<Leg>,
    /// Fewer map changes through yellow (red only when the profile allows it); only when shorter.
    pub fast: Option<Leg>,
}

#[derive(Debug, Serialize)]
pub struct Leg {
    pub steps: Vec<WalkStep>,
    /// Where you are on it, when you are on it.
    pub at: Option<usize>,
    pub next: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct WalkStep {
    pub name: String,
    pub safety: String,
}

/// One dungeon or Mists run (one instance id).
#[derive(Debug, Serialize)]
pub struct Run {
    pub name: String,
    pub start: i64,
    pub seconds: u64,
    pub kills: u32,
    pub kill_fame: i64,
    /// Fame not from kills (in a dungeon: a lump, maybe the chest).
    pub other_fame: i64,
    pub loot_silver: i64,
    /// Wallet change inside the run, when recorded.
    pub wallet: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct SessionRow {
    /// Unix seconds.
    pub start: i64,
    pub seconds: u64,
    pub field: u64,
    pub units: i64,
    /// Gathered at today's best royal prices (not the prices of that day).
    pub gathered_value: Option<i64>,
    pub kill_fame: i64,
    pub fame: i64,
    pub looted_silver: i64,
    /// gathered_value + looted silver: what the session should be worth.
    pub estimated: Option<i64>,
    /// Wallet change over the session: realised sales minus spending (repairs, food, fees, buys).
    pub wallet: Option<i64>,
    pub premium: bool,
}

#[derive(Debug, Serialize)]
pub struct LootSale {
    pub id: String,
    pub name: String,
    pub tier: Option<u8>,
    pub count: i64,
    pub city: String,
    pub price: u64,
    pub total: i64,
    pub age_min: i64,
}

fn pve_zone(data: &GameData, prices: Option<&Prices>, (z, secs, fame, items, silver, kills, other): PveTotals, visits: usize) -> PveZone {
    let hours = secs / 3600.0;
    let per_hour = |v: f64| (hours > 0.05).then(|| (v / hours).round() as i64);
    let loot_value = prices.and_then(|p| value_of(data, p, &items));
    PveZone {
        name: data.zone_name(&z),
        tier: data.zones.get(&z).map(|p| p.tier),
        safety: data.zones.get(&z).map(|p| p.safety.clone()),
        visits,
        seconds: secs.round() as u64,
        fame: fame.round() as i64,
        fame_per_hour: per_hour(fame),
        kills,
        other_fame: other.round() as i64,
        fame_per_kill: (kills > 0).then(|| (fame / kills as f64).round() as i64),
        loot_silver: silver.round() as i64,
        loot_value,
        loot_per_hour: if items.is_empty() { per_hour(silver) } else { loot_value.and_then(|v| per_hour(v as f64 + silver)) },
        id: z,
    }
}

/// Silver value of a stack at the best royal-city price, None without a quote.
fn value_of(data: &GameData, prices: &Prices, items: &BTreeMap<i64, i64>) -> Option<i64> {
    let p = prices;
    let mut total = 0i64;
    for (index, n) in items {
        let id = &data.items.get(index)?.id;
        total += p.best(id)?.1.sell_min as i64 * n;
    }
    Some(total)
}

/// Like `value_of`, but items without a quote count as 0 (island logs and stone have none):
/// for totals that should not vanish over one unpriced stack.
#[derive(Debug, Serialize, PartialEq)]
pub struct VisitRow {
    /// Unix seconds of the entry.
    pub from: i64,
    pub seconds: u64,
    pub units: i64,
    /// Harvest worth at today's best prices (None without prices).
    pub value: Option<i64>,
    pub per_hour: Option<i64>,
    /// The visit going on now.
    pub live: bool,
}

/// Each entry into `zone` over the sessions given (oldest first), newest 12 first: from the entry
/// to the next zone change (or the session's last packet), with what was harvested there meanwhile.
pub fn visit_rows<'a>(all: impl Iterator<Item = &'a Session>, data: &GameData, prices: Option<&Prices>, zone: &str) -> Vec<VisitRow> {
    let all: Vec<&Session> = all.collect();
    let mut out = Vec::new();
    for (k, s) in all.iter().enumerate() {
        for (i, v) in s.visits.iter().enumerate().filter(|(_, v)| v.zone == zone) {
            let next = s.visits.get(i + 1).map(|n| n.from);
            let end = next.or(s.last_ts).unwrap_or(v.from);
            let mut items: BTreeMap<i64, i64> = BTreeMap::new();
            for h in s.harvests.iter().filter(|h| h.zone == zone && h.ts >= v.from && h.ts <= end) {
                *items.entry(h.item).or_default() += h.amount;
            }
            let seconds = (end - v.from).max(0.0);
            let value = prices.map(|p| value_known(data, p, &items));
            out.push(VisitRow {
                from: v.from as i64,
                seconds: seconds as u64,
                units: items.values().sum(),
                value,
                per_hour: value.filter(|_| seconds >= 120.0).map(|x| (x as f64 * 3600.0 / seconds).round() as i64),
                live: k + 1 == all.len() && next.is_none(),
            });
        }
    }
    out.reverse();
    out.truncate(12);
    out
}

fn value_known(data: &GameData, prices: &Prices, items: &BTreeMap<i64, i64>) -> i64 {
    items.iter().filter_map(|(index, n)| Some(prices.best(&data.items.get(index)?.id)?.1.sell_min as i64 * n)).sum()
}

fn zone_summary(data: &GameData, prices: Option<&Prices>, z: &str, secs: f64, fame: f64, items: &BTreeMap<i64, i64>, visits: usize) -> ZoneSummary {
    let silver = prices.and_then(|p| value_of(data, p, items));
    let hours = secs / 3600.0;
    ZoneSummary {
        id: z.to_string(),
        name: data.zone_name(z),
        tier: data.zones.get(z).map(|p| p.tier),
        visits,
        seconds: secs.round() as u64,
        fame: fame.round() as i64,
        silver,
        silver_per_hour: silver.filter(|_| hours > 0.05).map(|v| (v as f64 / hours).round() as i64),
        gathered: items
            .iter()
            .map(|(index, n)| {
                let it = data.items.get(index);
                ItemCount {
                    id: it.map_or_else(|| format!("#{index}"), |i| i.id.clone()),
                    name: it.map_or_else(|| format!("item #{index}"), |i| i.name.clone()),
                    tier: it.and_then(|i| i.tier()),
                    count: *n,
                }
            })
            .collect(),
    }
}

impl View {
    /// One answer for the whole bag: each stack's best path, and the gain over selling all raw.
    fn with_bag(mut self) -> View {
        if self.plans.is_empty() {
            return self;
        }
        let mut steps = Vec::new();
        let (mut best_total, mut raw_total) = (0i64, 0i64);
        for pv in &self.plans {
            let Some(best) = pv.plan.paths.iter().find(|p| p.best) else { continue };
            let raw = pv.plan.paths.iter().filter(|p| p.kind.starts_with("raw")).map(|p| p.net).max().unwrap_or(0);
            best_total += best.net;
            raw_total += raw;
            steps.push(BagStep {
                item: pv.plan.item.clone(),
                tier: pv.tier,
                action: best.kind.clone(),
                city: best.refine_city.clone().unwrap_or_else(|| best.sell_city.clone()),
                sell_city: best.sell_city.clone(),
                net: best.net,
                gain: best.net - raw,
            });
        }
        self.bag = Some(Bag { total: best_total, raw_total, steps });
        self
    }
}

/// Own harvests in the current zone, in zone coordinates (the app rotates them like the game's minimap).
#[derive(Debug, Serialize)]
pub struct MapView {
    pub bounds: [f32; 4],
    /// The player's own position.
    pub me: Option<[f32; 2]>,
    pub points: Vec<MapPoint>,
}

#[derive(Debug, Serialize)]
pub struct MapPoint {
    pub x: f32,
    pub y: f32,
    pub kind: String, // fiber
    pub tier: u8,
    pub enchant: u8,
    pub amount: i64,
    /// From this session (else an earlier one).
    pub now: bool,
}

#[derive(Debug, Serialize)]
pub struct ZoneSummary {
    pub id: String,
    pub name: String,
    pub tier: Option<u8>,
    /// Sessions this covers (1 for the current one).
    pub visits: usize,
    pub seconds: u64,
    pub fame: i64,
    /// Gathered value at best royal prices.
    pub silver: Option<i64>,
    pub silver_per_hour: Option<i64>,
    pub gathered: Vec<ItemCount>,
}

#[derive(Debug, Serialize)]
pub struct BagStep {
    pub item: String,
    pub tier: Option<u8>,
    /// "refine" | "raw" | "raw-here"
    pub action: String,
    /// Where to go: the refining city, or where to sell raw.
    pub city: String,
    pub sell_city: String,
    pub net: i64,
    /// Over the best raw sale (0 when raw is best).
    pub gain: i64,
}

#[derive(Debug, Serialize)]
pub struct Bag {
    pub total: i64,
    pub raw_total: i64,
    pub steps: Vec<BagStep>,
}

#[derive(Debug, Serialize)]
pub struct PlanView {
    pub id: String,
    pub tier: Option<u8>,
    #[serde(flatten)]
    pub plan: Plan,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct ItemCount {
    pub id: String,
    pub name: String,
    pub tier: Option<u8>,
    pub count: i64,
}

#[derive(Debug, Serialize)]
pub struct ZoneView {
    pub id: String,
    pub name: String,
    /// None for cities and other non open-world clusters.
    pub profile: Option<Zone>,
}

/// The next tier of a gathering or refining node still to open.
#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct Unlock {
    /// "gather" or "refine".
    pub kind: &'static str,
    pub tier: u8,
    pub fame: f64,
    pub needed: f64,
}

/// One JSON line per change, read by the Swift app.
#[derive(Debug, Serialize)]
pub struct View {
    /// "live", "replay", "no-capture" (albion-capture not running), "error: ..."
    pub capture: String,
    /// False until the player's own id is known (started mid-game: change map once).
    pub tracking: bool,
    pub player: Option<String>,
    pub zone: Option<ZoneView>,
    pub route: Vec<String>,
    pub seconds: u64,
    pub fame: i64,
    pub fame_per_hour: Option<i64>,
    pub silver_delta: Option<i64>,
    pub looted_silver: i64,
    pub gathered: Vec<ItemCount>,
    pub looted: Vec<ItemCount>,
    /// The premium bonus units of this session's gathering (HarvestFinished param 7), measured.
    pub premium_gathered: Vec<ItemCount>,
    pub premium_gathered_value: Option<i64>,
    /// Signs that a game patch moved the codes or item indexes (see Session::patch_warning).
    pub warning: Option<String>,
    /// Blue zones nearby whose main resource is yours (set by the agent from the profile).
    pub chill_candidates: Vec<ZoneRef>,
    /// Set by the agent: advice from the player's profile.
    pub advice: Option<crate::profile::Advice>,
    pub time_split: TimeSplit,
    /// Last 10 dungeon / Mists runs over all sessions, newest first.
    pub runs: Vec<Run>,
    /// This session first, then up to 10 earlier ones (10+ minutes).
    pub history: Vec<SessionRow>,
    pub premium: Option<bool>,
    /// What to gather in this zone, by abundance x price (None until prices arrive).
    pub suggestion: Option<Suggestion>,
    /// Sell raw vs refine, per gathered resource.
    pub plans: Vec<PlanView>,
    /// Minutes since the last price fetch.
    pub prices_age_min: Option<i64>,
    /// Station price used for the fee (0 = not counted).
    pub station_price: u64,
    /// Last price fetch failure (set by the agent).
    pub price_error: Option<String>,
    /// Pcap file the agent is recording to (set by the agent).
    pub recording: Option<String>,
    /// The next dungeon / island visit will be recorded by itself (agent `record arm`).
    pub record_armed: bool,
    /// This session, per open-world zone.
    pub zones_summary: Vec<ZoneSummary>,
    /// Earlier sessions in the current zone.
    pub here_before: Option<ZoneSummary>,
    /// Each entry into the current zone, newest first (the one going on included): time and harvest.
    pub here_visits: Vec<VisitRow>,
    /// What to do with everything gathered.
    pub bag: Option<Bag>,
    /// Mini map of the current zone with own harvests.
    pub map: Option<MapView>,
    /// "inventory": plans and bag advice cover the real bag; "session": the bag is not known
    /// yet (no map change since the app started), so they cover this session's harvest.
    pub bag_source: String,
    /// Everything in the real bag (None until known).
    pub inventory: Option<Vec<ItemCount>>,
    /// The node being harvested.
    pub node: Option<NodeCard>,
    /// Open-world zones within NEARBY_HOPS, most valuable first (the app filters by safety).
    pub nearby: Vec<NearbyZone>,
    /// Royal city the player stands in.
    pub city: Option<String>,
    /// This session per zone with fame or loot (dungeons included).
    pub pve: Vec<PveZone>,
    /// All sessions per zone (PVE_MIN_SECS or more spent), best fame per hour first.
    pub pve_best: Vec<PveZone>,
    /// Looted items in the bag with their best royal-city price, most valuable first.
    pub loot_sale: Vec<LootSale>,
    /// City-to-city resource trades, best silver per kg first (routes from `city` first).
    pub trades: Vec<crate::trade::Trade>,
    /// Premium screen (filled by the agent, which knows the gold setting).
    pub premium_info: Option<crate::premium::PremiumInfo>,
    /// Set by the agent (it knows the profile's resource): labourer journals per tier.
    pub journals: Vec<crate::journal::Journal>,
    /// Set by the agent: what the game's market window showed, newest first.
    pub market: Vec<crate::market::LiveQuote>,
    /// Set by the agent: the player's own market orders, by city.
    pub my_orders: Vec<crate::market::MyOrder>,
    /// Set by the agent (it knows the local day).
    pub today: Option<Today>,
    /// Set by the agent: the Thetford <-> Lymhurst blue walk and where you are on it.
    pub walk: Option<Walk>,
    /// Set by the agent: this session / today / this week.
    pub periods: Option<Periods>,
    /// Set by the agent: what the bank holds by the bag ledger (bank_ledger), and its worth.
    pub bank: Option<Vec<ItemCount>>,
    pub bank_value: Option<i64>,
    /// Set by the agent: kg of what is in the bank (items with a known weight), for the haul.
    pub bank_kg: f64,
    /// Set by the agent: what to do with each raw stack in the bank (as `plans` for the bag).
    pub bank_plans: Vec<PlanView>,
    /// Set by the agent: the newest (focus left, epoch seconds) the game sent, any session.
    pub focus: Option<(f64, f64)>,
    /// Set by the agent: highest tier of the profile's resource you can refine (Destiny Board),
    /// None until the game sent the board (one map change).
    pub refine_max: Option<u8>,
    /// Set by the agent: the next gathering and refining tier of the profile's resource still to
    /// open, with the fame done and needed (Destiny Board progress).
    pub unlocks: Vec<Unlock>,
    /// Set by the agent: focus spent today on your island (watering) and elsewhere (refining).
    pub focus_today: (f64, f64),
    /// Set by the agent: island crops and herbs, what one plant brings per harvest.
    pub farm: Vec<crate::farm::Crop>,
}

#[derive(Debug, Serialize)]
pub struct NearbyResource {
    pub kind: String,
    pub tier: u8,
}

#[derive(Debug, Serialize)]
pub struct NearbyZone {
    pub id: String,
    pub name: String,
    pub hops: u8,
    pub tier: u8,
    pub biome: String,
    pub safety: String,
    /// The resource that carries most of the value.
    pub top: Option<NearbyResource>,
    /// Abundance x price index (comparable between zones, not silver).
    pub value: f64,
    /// value / the current zone's value (None in a city).
    pub vs_here: Option<f64>,
    /// Own gathered value per hour there, from earlier sessions (3+ minutes spent).
    pub own_per_hour: Option<i64>,
}

#[cfg(test)]
mod visit_tests {
    use super::*;

    #[test]
    fn one_row_per_entry_with_its_harvest() {
        let mut s = Session::default();
        let v = |zone: &str, from: f64| Visit { zone: zone.into(), from, silver: None, bag: None };
        let h = |ts: f64, amount: i64| Harvest { zone: "SWAMP".into(), x: 0.0, y: 0.0, item: 12, amount, ts };
        s.visits = vec![v("SWAMP", 0.0), v("TOWN", 600.0), v("SWAMP", 900.0)];
        s.harvests = vec![h(100.0, 5), h(500.0, 3), h(1000.0, 7)];
        s.last_ts = Some(1500.0);
        let r = visit_rows(std::iter::once(&s), &GameData::default(), None, "SWAMP");
        assert_eq!(r.len(), 2);
        assert_eq!((r[0].from, r[0].seconds, r[0].units, r[0].live), (900, 600, 7, true));
        assert_eq!((r[1].seconds, r[1].units, r[1].live), (600, 8, false));
    }
}
