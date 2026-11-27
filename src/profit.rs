//! Sell raw or refine first? Compares the paths for a stack of raw resources with live prices.
//! Recipes come from the game's items.xml (data/recipes.tsv, tools/build_recipes.py).
//! Game rules used (stable for years, re-check after big patches):
//! - resource return rate in the resource's bonus city: 36.7% without focus, 53.9% with focus
//! - selling by sell order: 2.5% setup fee + 4% sales tax with premium, 8% without
//! - station usage fee: item value x 0.1125 nutrition per craft, at the station's price per
//!   100 nutrition (the player sets it in the app; 0 = not counted)
//! - focus per craft = the recipe's craftingfocus, before the player's spec reductions

use crate::prices::{Prices, CITIES};
use serde::Serialize;
use std::collections::HashMap;

pub const RRR_BONUS: f64 = 0.367;
pub const RRR_BONUS_FOCUS: f64 = 0.539;
/// Any other royal city (18% base production bonus; 77% with focus).
pub const RRR_CITY: f64 = 0.152;
pub const RRR_CITY_FOCUS: f64 = 0.435;
pub const SETUP_FEE: f64 = 0.025;
pub const NUTRITION_PER_VALUE: f64 = 0.1125;

/// (raw id part, refined id part, bonus refining city)
const KINDS: [(&str, &str, &str); 5] = [
    ("FIBER", "CLOTH", "Lymhurst"),
    ("HIDE", "LEATHER", "Martlock"),
    ("WOOD", "PLANKS", "Fort Sterling"),
    ("ORE", "METALBAR", "Thetford"),
    ("ROCK", "STONEBLOCK", "Bridgewatch"),
];

#[derive(Debug, Clone, PartialEq)]
pub struct Raw {
    pub tier: u8,
    pub kind: &'static str, // FIBER
    pub enchant: u8,
}

/// "T3_FIBER" / "T4_FIBER_LEVEL1@1" -> raw resource; None for anything else.
pub fn raw(id: &str) -> Option<Raw> {
    let (base, enchant) = match id.split_once('@') {
        Some((b, e)) => (b.split("_LEVEL").next()?, e.parse().ok()?),
        None => (id, 0),
    };
    let (t, k) = base.strip_prefix('T')?.split_once('_')?;
    let kind = KINDS.iter().find(|(r, _, _)| *r == k)?.0;
    Some(Raw { tier: t.parse().ok()?, kind, enchant })
}

pub fn raw_id(tier: u8, kind: &str) -> String {
    format!("T{tier}_{}", kind.to_uppercase())
}

/// The refining bonus city of a raw kind (FIBER -> Lymhurst); Lymhurst for an unknown kind.
pub fn bonus_city(kind: &str) -> &'static str {
    KINDS.iter().find(|(r, _, _)| *r == kind).map_or("Lymhurst", |k| k.2)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    pub refined: String,
    pub item_value: u64,
    pub raw_count: u32,
    pub lower: Option<(String, u32)>,
    pub focus: u64,
}

/// data/recipes.tsv -> raw id -> recipe.
pub fn parse_recipes(tsv: &str) -> HashMap<String, Recipe> {
    tsv.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let lower = (!f.get(4)?.is_empty()).then(|| Some((f[4].to_string(), f[5].parse().ok()?))).flatten();
            Some((
                f[2].to_string(),
                Recipe { refined: f[0].into(), item_value: f[1].parse().ok()?, raw_count: f[3].parse().ok()?, lower, focus: f[6].parse().ok()? },
            ))
        })
        .collect()
}

/// Item ids whose prices a stack of `id` needs.
pub fn wanted(id: &str, recipes: &HashMap<String, Recipe>) -> Vec<String> {
    if raw(id).is_none() {
        return vec![];
    }
    let mut v = vec![id.to_string()];
    if let Some(r) = recipes.get(id) {
        v.push(r.refined.clone());
        v.extend(r.lower.as_ref().map(|(l, _)| l.clone()));
    }
    v
}

#[derive(Debug, Serialize, Clone)]
pub struct Path {
    /// "raw" | "raw-here" | "refine" | "refine-focus"
    pub kind: String,
    pub sell_city: String,
    pub refine_city: Option<String>,
    /// Units sold (refined units for the refine paths).
    pub units: u64,
    pub unit_price: u64,
    /// "order" (sell order) or "instant" (into the highest buy order), see `sale`.
    pub how: String,
    /// The listing was far above the week's average: priced at the average instead.
    pub spike: bool,
    /// Units traded per day in the selling city (7-day mean), when known.
    pub volume: Option<u64>,
    /// Lower-tier refined bought for the recipe.
    pub bought: u64,
    pub bought_price: u64,
    /// Station usage fee paid (0 when the station price is not set).
    pub fee: u64,
    /// Focus spent (refine-focus only), before spec reductions.
    pub focus: u64,
    /// Resource return rate used (refine paths).
    pub return_rate: f64,
    /// Teleport fees on the way (start city -> refining city -> selling city), in `net` already.
    pub travel: u64,
    /// Silver after fees, purchases and teleports.
    pub net: i64,
    pub best: bool,
}

#[derive(Debug, Serialize, Clone)]
pub struct Plan {
    pub item: String,
    pub count: u64,
    pub paths: Vec<Path>,
    /// Prices we needed and did not have.
    pub missing: Vec<String>,
    /// Oldest quote used, minutes.
    pub age_min: Option<i64>,
}

#[derive(Debug, Clone, Copy)]
pub struct Options {
    pub premium: bool,
    /// Station price, silver per 100 nutrition (0 = fee not counted).
    pub station_price: u64,
    /// Actual focus cost / recipe focus: the player's specialisation reduction, read once in game
    /// (Settings; 1 = no reduction).
    pub focus_mult: f64,
}

impl Default for Options {
    fn default() -> Self {
        Options { premium: false, station_price: 0, focus_mult: 1.0 }
    }
}

impl Options {
    /// Focus one craft of `rec` really costs (never 0).
    pub fn focus(&self, rec: &Recipe) -> u64 {
        let m = if self.focus_mult > 0.0 { self.focus_mult } else { 1.0 };
        ((rec.focus as f64 * m).round() as u64).max(1)
    }
}

/// Teleport fee: (item, quantity, from city, to city) -> silver (crate::travel::fee).
pub type Fee<'a> = &'a dyn Fn(&str, u64, &str, &str) -> u64;

/// How one unit sells in a city: into the highest buy order now ("instant", tax only) or as a
/// sell order at the cheapest listing ("order", setup fee + tax), whichever leaves more. A listing
/// far above the week's average (prices::SPIKE) is priced at that average instead and flagged.
#[derive(Debug, Clone, Copy)]
pub struct Sale {
    pub how: &'static str,
    /// Silver per unit after fees.
    pub per_unit: f64,
    /// The price used (listing, buy order, or the week's average for a spike).
    pub price: u64,
    pub seen: i64,
    pub spike: bool,
}

pub fn sale(prices: &Prices, item: &str, city: &str, premium: bool) -> Option<Sale> {
    let tax = if premium { 0.04 } else { 0.08 };
    let order = prices.get(item, city).map(|q| {
        let spike = prices.spike(item, city, q.sell_min);
        let price = if spike { prices.volume(item, city).map_or(q.sell_min, |v| v.avg_price) } else { q.sell_min };
        Sale { how: "order", per_unit: price as f64 * (1.0 - SETUP_FEE - tax), price, seen: q.seen, spike }
    });
    let instant = prices.bid(item, city).map(|q| Sale { how: "instant", per_unit: q.sell_min as f64 * (1.0 - tax), price: q.sell_min, seen: q.seen, spike: false });
    [order, instant].into_iter().flatten().max_by(|a, b| a.per_unit.total_cmp(&b.per_unit))
}

/// The royal city where `item` sells best (see `sale`), seen after `since`.
pub fn best_sale(prices: &Prices, item: &str, premium: bool, since: i64) -> Option<(&'static str, Sale)> {
    CITIES.iter().filter_map(|c| Some((*c, sale(prices, item, c, premium).filter(|s| s.seen >= since)?))).max_by(|a, b| a.1.per_unit.total_cmp(&b.1.per_unit))
}

/// `here`: the city the player stands in, if any. `start`: the city the bag starts from (here,
/// else the nearest one); without it teleports are not counted.
#[allow(clippy::too_many_arguments)]
pub fn plan(id: &str, count: u64, prices: &Prices, recipes: &HashMap<String, Recipe>, opt: Options, here: Option<&str>, start: Option<&str>, fee_of: Fee, now: i64) -> Option<Plan> {
    let r = raw(id)?;
    let mut paths = Vec::new();
    let mut missing = Vec::new();
    let mut oldest: Option<i64> = None;
    let mut seen = |t: i64| oldest = Some(oldest.map_or(t, |o: i64| o.min(t)));
    let go = |item: &str, n: u64, a: &str, b: &str| start.map_or(0, |_| fee_of(item, n, a, b));
    let from = start.unwrap_or("");
    let raw_path = |kind: &str, city: &str, s: Sale| {
        let travel = go(id, count, from, city);
        Path {
            kind: kind.into(),
            sell_city: city.into(),
            refine_city: None,
            units: count,
            unit_price: s.price,
            how: s.how.into(),
            spike: s.spike,
            volume: prices.volume(id, city).map(|v| v.per_day),
            bought: 0,
            bought_price: 0,
            fee: 0,
            focus: 0,
            return_rate: 0.0,
            travel,
            net: (count as f64 * s.per_unit).round() as i64 - travel as i64,
            best: false,
        }
    };

    match best_sale(prices, id, opt.premium, 0) {
        Some((city, q)) => {
            seen(q.seen);
            paths.push(raw_path("raw", city, q));
        }
        None => missing.push(id.to_string()),
    }
    // the city you stand in, else the one the bag is walked to first: selling there needs no teleport
    if let Some(city) = here.filter(|c| CITIES.contains(c)).or(start) {
        if let Some(q) = sale(prices, id, city, opt.premium).filter(|_| paths.first().is_some_and(|p| p.sell_city != city)) {
            seen(q.seen);
            paths.push(raw_path("raw-here", city, q));
        }
    }
    if let Some(rec) = recipes.get(id) {
        let bonus = bonus_city(r.kind);
        // refine in `at`, sell the refined at `sell`; the lower-tier refined is bought in `at`
        let mut refine = |prefix: &str, at: &str, sell: Option<(&str, Sale)>, missing: &mut Vec<String>| {
            let buy = rec.lower.as_ref().map(|(l, _)| prices.get(l, at));
            let (Some((city, q)), None | Some(Some(_))) = (sell, buy) else {
                if sell.is_none() {
                    missing.push(rec.refined.clone());
                }
                if let (Some(None), Some((l, _))) = (buy, &rec.lower) {
                    missing.push(format!("{l} @ {at}"));
                }
                return;
            };
            seen(q.seen);
            let bought_price = buy.flatten().map_or(0, |b| {
                seen(b.seen);
                b.sell_min
            });
            let (plain, focused) = if at == bonus { (RRR_BONUS, RRR_BONUS_FOCUS) } else { (RRR_CITY, RRR_CITY_FOCUS) };
            for (kind, rrr) in [(prefix.to_string(), plain), (format!("{prefix}-focus"), focused)] {
                // Each craft returns RRR of its inputs, so on average one refined unit costs
                // raw_count * (1 - RRR) raw and the same share of the lower-tier refined.
                let units = (count as f64 / (rec.raw_count as f64 * (1.0 - rrr))).floor() as u64;
                if units == 0 {
                    continue;
                }
                let bought = rec.lower.as_ref().map_or(0, |(_, n)| (units as f64 * *n as f64 * (1.0 - rrr)).ceil() as u64);
                let fee = (units as f64 * rec.item_value as f64 * NUTRITION_PER_VALUE * opt.station_price as f64 / 100.0).round() as u64;
                let travel = go(id, count, from, at) + go(&rec.refined, units, at, city);
                let net = units as f64 * q.per_unit - (bought * bought_price) as f64 - fee as f64 - travel as f64;
                paths.push(Path {
                    focus: if kind.ends_with("focus") { units * opt.focus(rec) } else { 0 },
                    kind,
                    sell_city: city.into(),
                    refine_city: Some(at.into()),
                    units,
                    unit_price: q.price,
                    how: q.how.into(),
                    spike: q.spike,
                    volume: prices.volume(&rec.refined, city).map(|v| v.per_day),
                    bought,
                    bought_price,
                    fee,
                    return_rate: rrr,
                    travel,
                    net: net.round() as i64,
                    best: false,
                });
            }
        };
        refine("refine", bonus, best_sale(prices, &rec.refined, opt.premium, 0), &mut missing);
        // refine and sell where the bag is: no teleport at all
        if let Some(c) = start.filter(|c| CITIES.contains(c)) {
            let mut quiet = Vec::new();
            refine("refine-here", c, sale(prices, &rec.refined, c, opt.premium).map(|q| (c, q)), &mut quiet);
        }
    }
    // Focus is a daily budget, not silver: the best silver path without it is the advice;
    // the focus path is shown next to it.
    if let Some(top) = paths.iter_mut().filter(|p| !p.kind.ends_with("focus")).max_by_key(|p| p.net) {
        top.best = true;
    }
    paths.sort_by_key(|p| std::cmp::Reverse(p.net));
    Some(Plan { item: id.into(), count, paths, missing, age_min: oldest.map(|o| (now - o) / 60) })
}

/// One way to spend focus: buy the raw (and the lower-tier refined) where cheapest, refine it
/// with focus in the bonus city, sell the refined where it sells highest.
#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct FocusUse {
    pub raw: String,
    pub refined: String,
    pub name: String,
    pub tier: u8,
    pub enchant: u8,
    pub buy_city: String,
    pub raw_price: u64,
    pub lower: Option<String>,
    pub lower_city: Option<String>,
    pub lower_price: u64,
    pub refine_city: String,
    pub sell_city: String,
    pub sell_price: u64,
    /// "order" or "instant", see `sale`.
    pub how: String,
    pub spike: bool,
    /// Refined units traded per day in the selling city (7-day mean), when known.
    pub volume: Option<u64>,
    pub focus_per_craft: u64,
    /// Silver one focus point adds over refining the same raw without focus
    /// (or over not refining, when that loses money).
    pub silver_per_focus: f64,
    /// For the budget asked: crafts, raw and lower-tier refined to buy, silver after everything.
    pub crafts: u64,
    pub raw_needed: u64,
    pub lower_needed: u64,
    pub cost: i64,
    /// Teleport fees: raw and lower-tier refined to the refining city, refined to the selling city.
    pub travel: i64,
    /// Silver after everything, teleports included.
    pub profit: i64,
    /// What the focus itself adds for the budget (crafts x silver per focus x focus per craft):
    /// refining without focus is open to everyone, so only this part is premium's.
    pub focus_gain: i64,
    pub age_min: i64,
}

/// Best uses of `budget` focus, most silver per focus first (top `limit`). Quotes older than
/// `max_age` seconds are skipped. Teleports are counted, spec focus reductions are not.
/// `max_tier`: raw tiers above it are left out (what the player can refine and afford).
#[allow(clippy::too_many_arguments)]
pub fn focus_uses(prices: &Prices, recipes: &HashMap<String, Recipe>, names: &HashMap<String, String>, opt: Options, fee_of: Fee, budget: u64, now: i64, max_age: i64, limit: usize, max_tier: u8) -> Vec<FocusUse> {
    let since = now - max_age;
    let mut out: Vec<FocusUse> = recipes
        .iter()
        .filter_map(|(raw_id, rec)| {
            let r = raw(raw_id)?;
            if rec.focus == 0 || r.tier > max_tier {
                return None;
            }
            let (buy_city, rq) = prices.cheapest(raw_id, since)?;
            let (sell_city, sq) = best_sale(prices, &rec.refined, opt.premium, since)?;
            let lower = match &rec.lower {
                Some((l, n)) => Some((l.clone(), *n, prices.cheapest(l, since)?)),
                None => None,
            };
            let fee = rec.item_value as f64 * NUTRITION_PER_VALUE * opt.station_price as f64 / 100.0;
            // per refined unit: each craft returns `rrr` of its inputs
            let per_unit = |rrr: f64| {
                let inputs = rec.raw_count as f64 * (1.0 - rrr) * rq.sell_min as f64
                    + lower.as_ref().map_or(0.0, |(_, n, (_, q))| *n as f64 * (1.0 - rrr) * q.sell_min as f64);
                sq.per_unit - inputs - fee
            };
            let with = per_unit(RRR_BONUS_FOCUS);
            let gain = with - per_unit(RRR_BONUS).max(0.0);
            if with <= 0.0 || gain <= 0.0 {
                return None;
            }
            let crafts = budget / opt.focus(rec);
            let raw_needed = (crafts as f64 * rec.raw_count as f64 * (1.0 - RRR_BONUS_FOCUS)).ceil() as u64;
            let lower_needed = lower.as_ref().map_or(0, |(_, n, _)| (crafts as f64 * *n as f64 * (1.0 - RRR_BONUS_FOCUS)).ceil() as u64);
            let cost = raw_needed * rq.sell_min + lower.as_ref().map_or(0, |(_, _, (_, q))| lower_needed * q.sell_min);
            let bonus = bonus_city(r.kind);
            let travel = fee_of(raw_id, raw_needed, buy_city, bonus)
                + lower.as_ref().map_or(0, |(l, _, (c, _))| fee_of(l, lower_needed, c, bonus))
                + fee_of(&rec.refined, crafts, bonus, sell_city);
            let profit = (crafts as f64 * with).round() as i64 - travel as i64;
            if profit <= 0 {
                return None;
            }
            let oldest = [Some(rq.seen), Some(sq.seen), lower.as_ref().map(|(_, _, (_, q))| q.seen)].into_iter().flatten().min()?;
            Some(FocusUse {
                raw: raw_id.clone(),
                refined: rec.refined.clone(),
                name: names.get(&rec.refined).cloned().unwrap_or_else(|| rec.refined.clone()),
                tier: r.tier,
                enchant: r.enchant,
                buy_city: buy_city.into(),
                raw_price: rq.sell_min,
                lower: lower.as_ref().map(|(l, _, _)| l.clone()),
                lower_city: lower.as_ref().map(|(_, _, (c, _))| c.to_string()),
                lower_price: lower.as_ref().map_or(0, |(_, _, (_, q))| q.sell_min),
                refine_city: bonus.into(),
                sell_city: sell_city.into(),
                sell_price: sq.price,
                how: sq.how.into(),
                spike: sq.spike,
                volume: prices.volume(&rec.refined, sell_city).map(|v| v.per_day),
                focus_per_craft: opt.focus(rec),
                silver_per_focus: gain / opt.focus(rec) as f64,
                crafts,
                raw_needed,
                lower_needed,
                cost: cost as i64,
                travel: travel as i64,
                profit,
                focus_gain: (crafts as f64 * gain).round() as i64,
                age_min: (now - oldest) / 60,
            })
        })
        .collect();
    out.sort_by(|a, b| b.silver_per_focus.total_cmp(&a.silver_per_focus).then_with(|| a.raw.cmp(&b.raw)));
    out.truncate(limit);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::Quote;

    fn prices(rows: &[(&str, &str, u64)]) -> Prices {
        let mut p = Prices::default();
        for (i, c, v) in rows {
            p.quotes.insert((i.to_string(), c.to_string()), Quote { sell_min: *v, seen: 0 });
        }
        p
    }

    fn recipes() -> HashMap<String, Recipe> {
        parse_recipes(&std::fs::read_to_string("data/recipes.tsv").unwrap())
    }

    #[test]
    fn parses_raw_ids_and_recipes() {
        assert_eq!(raw("T3_FIBER"), Some(Raw { tier: 3, kind: "FIBER", enchant: 0 }));
        assert_eq!(raw("T4_HIDE_LEVEL1@1"), Some(Raw { tier: 4, kind: "HIDE", enchant: 1 }));
        assert_eq!(raw("T3_MEAL_PIE"), None);
        let r = recipes();
        assert_eq!(wanted("T3_HIDE", &r), ["T3_HIDE", "T3_LEATHER", "T2_LEATHER"]);
        // enchanted: T4.1 takes plain T3 cloth, T5.2 takes T4.2 cloth (game data, not a rule of thumb)
        assert_eq!(r["T4_FIBER_LEVEL1@1"].lower, Some(("T3_CLOTH".into(), 1)));
        assert_eq!(r["T5_FIBER_LEVEL2@2"].lower, Some(("T4_CLOTH_LEVEL2@2".into(), 1)));
        assert_eq!(r["T5_FIBER_LEVEL2@2"].raw_count, 3);
        assert_eq!(r["T2_FIBER"].lower, None);
    }

    #[test]
    fn sixteen_thin_hide() {
        // 26 Nov 2026 quotes; T2 leather price made up for the test
        let p = prices(&[
            ("T3_HIDE", "Martlock", 139),
            ("T3_HIDE", "Thetford", 124),
            ("T3_LEATHER", "Lymhurst", 289),
            ("T3_LEATHER", "Martlock", 235),
            ("T2_LEATHER", "Martlock", 60),
        ]);
        let opt = Options { premium: true, station_price: 0, ..Default::default() };
        let plan = plan("T3_HIDE", 16, &p, &recipes(), opt, Some("Thetford"), None, &|_, _, _, _| 0, 0).unwrap();
        let by = |k: &str| plan.paths.iter().find(|x| x.kind == k).unwrap().clone();
        let raw = by("raw");
        assert_eq!((raw.sell_city.as_str(), raw.net), ("Martlock", 2079)); // 2224 * 0.935
        assert_eq!(by("raw-here").net, 1855);
        let refine = by("refine");
        // 16 / (2 * 0.633) = 12.6 -> 12 leather; T2 leather bought: ceil(12 * 0.633) = 8
        assert_eq!((refine.units, refine.bought, refine.fee), (12, 8, 0));
        assert_eq!(refine.net, (12.0 * 289.0 * 0.935 - 8.0 * 60.0_f64).round() as i64);
        assert!(refine.best && plan.missing.is_empty());
        let focus = by("refine-focus");
        // 16 / (2 * 0.461) = 17.3 -> 17 leather, 31 focus each
        assert_eq!((focus.units, focus.focus), (17, 17 * 31));
        assert!(!focus.best && focus.net > refine.net);

        // from Thetford, 1 silver per unit per leg: raw Thetford -> Martlock (16),
        // refine Thetford -> Martlock (16 hide) -> Lymhurst (12 leather)
        let fee = |_: &str, n: u64, a: &str, b: &str| if a == b { 0 } else { n };
        let far = super::plan("T3_HIDE", 16, &p, &recipes(), opt, Some("Thetford"), Some("Thetford"), &fee, 0).unwrap();
        let by = |k: &str| far.paths.iter().find(|x| x.kind == k).unwrap().clone();
        assert_eq!((by("raw").travel, by("raw").net), (16, 2079 - 16));
        assert_eq!((by("raw-here").travel, by("refine").travel), (0, 28));
        assert_eq!(by("refine").net, refine.net - 28);
    }

    #[test]
    fn station_fee_and_enchanted() {
        let p = prices(&[("T4_FIBER_LEVEL1@1", "Lymhurst", 300), ("T4_CLOTH_LEVEL1@1", "Lymhurst", 900), ("T3_CLOTH", "Lymhurst", 170)]);
        let opt = Options { premium: false, station_price: 400, ..Default::default() };
        let plan = plan("T4_FIBER_LEVEL1@1", 20, &p, &recipes(), opt, None, None, &|_, _, _, _| 0, 0).unwrap();
        let refine = plan.paths.iter().find(|x| x.kind == "refine").unwrap();
        // 20 / (2 * 0.633) = 15.8 -> 15 cloth; fee = 15 * 32 * 0.1125 * 400 / 100 = 216
        assert_eq!((refine.units, refine.fee), (15, 216));
    }

    #[test]
    fn focus_use_counts_the_raw_purchase() {
        // T3 hide: 2 raw + 1 T2 leather per craft, 31 focus (recipes.tsv)
        let p = prices(&[
            ("T3_HIDE", "Thetford", 120),
            ("T3_HIDE", "Martlock", 139),
            ("T3_LEATHER", "Lymhurst", 400),
            ("T2_LEATHER", "Martlock", 60),
            ("T2_LEATHER", "Bridgewatch", 50),
        ]);
        let opt = Options { premium: true, station_price: 0, ..Default::default() };
        let uses = focus_uses(&p, &recipes(), &HashMap::new(), opt, &|_, _, _, _| 0, 10_000, 0, 3600, 10, 8);
        let u = uses.iter().find(|u| u.raw == "T3_HIDE").unwrap();
        assert_eq!((u.buy_city.as_str(), u.lower_city.as_deref(), u.refine_city.as_str(), u.sell_city.as_str()), ("Thetford", Some("Bridgewatch"), "Martlock", "Lymhurst"));
        // per unit: 400 * 0.935 - 2 * 0.461 * 120 - 0.461 * 50 = 240.3 with focus,
        // 400 * 0.935 - 2 * 0.633 * 120 - 0.633 * 50 = 190.4 without
        assert_eq!(u.crafts, 10_000 / 31);
        assert!((u.silver_per_focus - (240.31 - 190.43) / 31.0).abs() < 0.01, "{}", u.silver_per_focus);
        assert_eq!(u.raw_needed, (322.0_f64 * 2.0 * 0.461).ceil() as u64);
        assert_eq!(u.profit, (322.0 * 240.31_f64).round() as i64);
        assert_eq!(u.focus_gain, (322.0 * (240.31 - 190.43_f64)).round() as i64);
        // a 50% spec reduction: 31 -> 16 focus a craft, so twice the crafts for the same budget
        let cut = Options { focus_mult: 0.5, ..opt };
        let half = focus_uses(&p, &recipes(), &HashMap::new(), cut, &|_, _, _, _| 0, 10_000, 0, 3600, 10, 8);
        let h = half.iter().find(|u| u.raw == "T3_HIDE").unwrap();
        assert_eq!((h.focus_per_craft, h.crafts), (16, 10_000 / 16));
        // a stale quote drops the use
        assert!(focus_uses(&p, &recipes(), &HashMap::new(), opt, &|_, _, _, _| 0, 10_000, 7200, 3600, 10, 8).is_empty());
        assert!(focus_uses(&p, &recipes(), &HashMap::new(), opt, &|_, _, _, _| 0, 10_000, 0, 3600, 10, 2).is_empty());
    }

    #[test]
    fn refine_and_sell_where_the_bag_is() {
        let p = prices(&[("T3_HIDE", "Martlock", 139), ("T3_LEATHER", "Lymhurst", 289), ("T2_LEATHER", "Lymhurst", 60), ("T2_LEATHER", "Martlock", 60)]);
        let opt = Options { premium: true, station_price: 0, ..Default::default() };
        let fee = |_: &str, n: u64, a: &str, b: &str| if a == b { 0 } else { 100 * n };
        let plan = plan("T3_HIDE", 16, &p, &recipes(), opt, None, Some("Lymhurst"), &fee, 0).unwrap();
        let here = plan.paths.iter().find(|x| x.kind == "refine-here").unwrap();
        // Lymhurst is not the hide city: 15.2% back; 16 / (2 * 0.848) = 9.4 -> 9, T2 bought ceil(9 * 0.848) = 8
        assert_eq!((here.units, here.bought, here.travel, here.refine_city.as_deref(), here.sell_city.as_str()), (9, 8, 0, Some("Lymhurst"), "Lymhurst"));
        assert_eq!(here.net, (9.0 * 289.0 * 0.935 - 8.0 * 60.0_f64).round() as i64);
        assert!(here.best, "{:?}", plan.paths); // the teleporting paths pay 100 a unit per leg
        assert!(plan.paths.iter().any(|x| x.kind == "refine-here-focus" && x.return_rate == RRR_CITY_FOCUS));
    }

    #[test]
    fn instant_beats_order_and_spikes_fall_to_the_average() {
        let mut p = prices(&[("T4_CLOTH", "Thetford", 300)]);
        // order 300 x 0.935 = 280.5; a buy order of 295 x 0.96 = 283.2 wins
        p.bids.insert(("T4_CLOTH".into(), "Thetford".into()), Quote { sell_min: 295, seen: 0 });
        let s = sale(&p, "T4_CLOTH", "Thetford", true).unwrap();
        assert_eq!((s.how, s.price, s.spike), ("instant", 295, false));
        // a 700 listing against a 280 weekly average is priced at 280 (and still loses to the bid)
        p.quotes.insert(("T4_CLOTH".into(), "Thetford".into()), Quote { sell_min: 700, seen: 0 });
        p.history.insert(("T4_CLOTH".into(), "Thetford".into()), crate::prices::Volume { per_day: 40_000, avg_price: 280 });
        p.bids.clear();
        let s = sale(&p, "T4_CLOTH", "Thetford", true).unwrap();
        assert_eq!((s.how, s.price, s.spike), ("order", 280, true));
    }

    #[test]
    fn missing_lower_tier_price_is_reported() {
        let p = prices(&[("T3_HIDE", "Martlock", 139), ("T3_LEATHER", "Lymhurst", 289)]);
        let plan = plan("T3_HIDE", 16, &p, &recipes(), Options::default(), None, None, &|_, _, _, _| 0, 0).unwrap();
        assert_eq!(plan.paths.len(), 1);
        assert_eq!(plan.missing, ["T2_LEATHER @ Martlock"]);
    }
}
