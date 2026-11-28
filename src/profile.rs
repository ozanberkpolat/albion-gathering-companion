//! The player's profile (Settings): what they gather, how, from where, how much risk. It drives
//! the advice: where to gather, where to refine, the daily tasks (in the app) and the tier ladder.

use crate::gamedata::{GameData, CITY_IDS};
use crate::prices::Prices;
use crate::profit::{self, Fee, Options};
use crate::session::{Session, ZoneRef};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Profile {
    /// FIBER, WOOD, HIDE, ORE or ROCK.
    pub resource: String,
    /// sell (gather and sell raw), refine (refine with focus), haul (bank and walk it to the
    /// bonus city), chill (quiet gathering in safe zones).
    pub style: String,
    /// Royal city you live in.
    pub home: String,
    /// europe, west (Americas) or east (Asia): the Albion Data Project host.
    pub server: String,
    /// Riskiest zone colour suggested: blue, yellow or red (never black).
    pub risk: String,
    /// Premium: Some(true/false) set by the player, None = as the game reports it. It changes
    /// taxes (4% vs 8%), focus (none without premium) and so every refining plan.
    pub premium: Option<bool>,
    /// You walk between cities (owner, 2026-11-28): city-to-city legs cost no teleport fee.
    pub walk: bool,
}

impl Default for Profile {
    fn default() -> Self {
        Profile { resource: "FIBER".into(), style: "sell".into(), home: "Thetford".into(), server: "europe".into(), risk: "yellow".into(), premium: None, walk: false }
    }
}

impl Profile {
    /// The resource's refining bonus city (36.7% return, 53.9% with focus).
    pub fn bonus_city(&self) -> &'static str {
        profit::bonus_city(&self.resource)
    }

    fn allowed(&self, safety: &str) -> bool {
        let rank = |s: &str| ["blue", "yellow", "red"].iter().position(|x| *x == s);
        matches!((rank(safety), rank(&self.risk)), (Some(a), Some(b)) if a <= b)
    }
}

#[derive(Debug, Serialize)]
pub struct Advice {
    pub resource: String,
    pub style: String,
    pub home: String,
    pub bonus_city: String,
    /// Zones whose main resource is yours, within the risk limit, nearest first.
    pub zones: Vec<ZoneRef>,
    /// One rung per tier: what a full 30,000 focus of buy-refine-sell needs and brings.
    pub ladder: Vec<Rung>,
}

#[derive(Debug, Serialize)]
pub struct Rung {
    pub tier: u8,
    pub refined: String,
    pub crafts: u64,
    /// Raw units and lower-tier refined units to buy for those crafts.
    pub raw_needed: u64,
    pub lower_needed: u64,
    /// Item ids and unit prices, so the app can take off what you already own (bank, bag).
    pub raw: String,
    pub raw_price: i64,
    pub lower: Option<String>,
    pub lower_price: i64,
    /// Silver to buy the raw and lower-tier refined for those crafts.
    pub capital: i64,
    /// Silver left after selling, fees and teleports.
    pub gain: i64,
    /// Per craft, so the app can size a run to the focus you have and to prices you type:
    /// focus (after spec reductions), raw and lower-tier units the recipe takes.
    pub focus_per_craft: u64,
    pub raw_count: u64,
    pub lower_count: u64,
    /// Return rate the run uses (0.539 with focus in the bonus city).
    pub return_rate: f64,
    /// The refined product's sale price and silver per unit after tax and listing fee.
    pub sell_price: u64,
    pub sell_net: f64,
    /// Station fee per craft.
    pub fee_per_craft: f64,
    /// Oldest quote the rung rests on (epoch seconds): the app shows its age.
    pub seen: i64,
}

/// Quotes older than this leave a tier out of the ladder.
pub const LADDER_MAX_AGE_SECS: i64 = 24 * 3600;

/// Focus pool cap: what a ladder rung spends.
pub const FOCUS_CAP: u64 = 30_000;

pub fn advice(profile: &Profile, s: &Session, data: &GameData, prices: Option<&Prices>, opt: Options, _fee_of: Fee, _now: i64) -> Advice {
    let kind = profile.resource.to_lowercase();
    // from where you are, else from home
    let home_id = CITY_IDS.iter().find(|c| c.0 == profile.home).map(|c| c.1.to_string());
    let start = s.zone.clone().filter(|z| data.zones.contains_key(z)).or(home_id);
    let mut zones: Vec<ZoneRef> = start
        .map(|st| {
            data.nearby(&st, 8)
                .into_iter()
                .chain(std::iter::once((st.clone(), 0)).filter(|(z, _)| data.zones.contains_key(z)))
                .filter_map(|(z, hops)| {
                    let p = data.zones.get(&z)?;
                    let top = p.resources.iter().max_by_key(|r| r.amount)?;
                    (profile.allowed(&p.safety) && top.kind == kind).then(|| ZoneRef { id: z.clone(), name: data.zone_name(&z), tier: p.tier, hops })
                })
                .collect()
        })
        .unwrap_or_default();
    zones.sort_by_key(|z| (z.hops, std::cmp::Reverse(z.tier)));
    zones.truncate(6);
    let ladder: Vec<Rung> = prices.map_or_else(Vec::new, |p| ladder(profile, data, p, opt, _now));
    Advice { resource: profile.resource.clone(), style: profile.style.clone(), home: profile.home.clone(), bonus_city: profile.bonus_city().into(), zones, ladder }
}

/// One rung per tier of your resource, all in the bonus city (no teleport): buy the raw and the
/// lower-tier refined there, refine with a full focus pool (53.9% return), sell the refined there
/// (instant or order, whichever leaves more). Tiers without prices there are left out.
pub fn ladder(profile: &Profile, data: &GameData, p: &Prices, opt: Options, now: i64) -> Vec<Rung> {
    let bonus = profile.bonus_city();
    // without premium there is no focus: a plain 500-craft batch at the bonus city's 36.7%
    let rrr = if opt.premium { profit::RRR_BONUS_FOCUS } else { profit::RRR_BONUS };
    (2..=8u8)
        .filter_map(|tier| {
            let raw = profit::raw_id(tier, &profile.resource);
            let rec = data.recipes.get(&raw)?;
            let fresh = |q: crate::prices::Quote| (now - q.seen <= LADDER_MAX_AGE_SECS).then_some(q);
            let raw_q = fresh(p.get(&raw, bonus)?)?;
            let raw_price = raw_q.sell_min as f64;
            let mut seen = raw_q.seen;
            let lower = match &rec.lower {
                Some((l, n)) => {
                    let q = fresh(p.get(l, bonus)?)?;
                    seen = seen.min(q.seen);
                    Some((*n as f64, q.sell_min as f64))
                }
                None => None,
            };
            let sale = profit::sale(p, &rec.refined, bonus, opt.premium)?;
            if now - sale.seen > LADDER_MAX_AGE_SECS {
                return None;
            }
            seen = seen.min(sale.seen);
            let crafts = if opt.premium { FOCUS_CAP / opt.focus(rec) } else { 500 };
            let c = crafts as f64;
            let raw_needed = (c * rec.raw_count as f64 * (1.0 - rrr)).ceil();
            let lower_needed = lower.map_or(0.0, |(n, _)| (c * n * (1.0 - rrr)).ceil());
            let raw_cost = raw_needed * raw_price;
            let lower_cost = lower.map_or(0.0, |(_, lp)| lower_needed * lp);
            let fee = c * rec.item_value as f64 * profit::NUTRITION_PER_VALUE * opt.station_price as f64 / 100.0;
            let capital = raw_cost + lower_cost;
            let name = data.goods.iter().find(|g| g.0 == rec.refined).map_or(rec.refined.clone(), |g| g.1.clone());
            Some(Rung { tier, refined: name, crafts, raw_needed: raw_needed as u64, lower_needed: lower_needed as u64,
                        raw: raw.clone(), raw_price: raw_price as i64, lower: rec.lower.as_ref().map(|l| l.0.clone()),
                        lower_price: lower.map_or(0, |(_, lp)| lp as i64), capital: capital.round() as i64, gain: (c * sale.per_unit - capital - fee).round() as i64,
                        focus_per_craft: opt.focus(rec), raw_count: rec.raw_count as u64, lower_count: lower.map_or(0, |(n, _)| n as u64),
                        return_rate: rrr, sell_price: sale.price, sell_net: sale.per_unit, fee_per_craft: fee / c.max(1.0), seen })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::Quote;
    use crate::profit::Recipe;

    #[test]
    fn ladder_buys_refines_and_sells_in_the_bonus_city() {
        let mut d = GameData::default();
        d.recipes.insert("T4_FIBER".into(), Recipe { refined: "T4_CLOTH".into(), item_value: 16, raw_count: 2, lower: Some(("T3_CLOTH".into(), 1)), focus: 54 });
        let mut p = Prices::default();
        for (i, v) in [("T4_FIBER", 118), ("T3_CLOTH", 137), ("T4_CLOTH", 248)] {
            p.quotes.insert((i.into(), "Lymhurst".into()), Quote { sell_min: v, seen: 0 });
        }
        let opt = Options { premium: true, ..Default::default() };
        let r = ladder(&Profile::default(), &d, &p, opt, 0);
        // 30,000 / 54 = 555 crafts; raw ceil(555 x 2 x 0.461) = 512 x 118, lower ceil(555 x 0.461) = 256 x 137
        assert_eq!((r.len(), r[0].tier, r[0].crafts, r[0].capital), (1, 4, 555, 512 * 118 + 256 * 137));
        assert_eq!(r[0].gain, (555.0 * 248.0 * 0.935 - (512 * 118 + 256 * 137) as f64).round() as i64);
        assert_eq!((r[0].focus_per_craft, r[0].raw_count, r[0].lower_count), (54, 2, 1));
        // a day-old quote drops the tier
        assert!(ladder(&Profile::default(), &d, &p, opt, LADDER_MAX_AGE_SECS + 1).is_empty());
    }
}
