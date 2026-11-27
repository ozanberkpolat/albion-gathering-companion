//! The player's profile (Settings): what they gather, how, from where, how much risk. It drives
//! the advice: where to gather, where to refine, the daily tasks (in the app) and the tier ladder.

use crate::gamedata::{GameData, CITY_IDS};
use crate::prices::Prices;
use crate::profit::{self, Fee, Options};
use crate::session::{Session, ZoneRef};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
}

impl Default for Profile {
    fn default() -> Self {
        Profile { resource: "FIBER".into(), style: "sell".into(), home: "Thetford".into(), server: "europe".into(), risk: "yellow".into() }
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
    /// Silver to buy the raw and lower-tier refined for those crafts.
    pub capital: i64,
    /// Silver left after selling, fees and teleports.
    pub gain: i64,
}

/// Focus pool cap: what a ladder rung spends.
pub const FOCUS_CAP: u64 = 30_000;

pub fn advice(profile: &Profile, s: &Session, data: &GameData, prices: Option<&Prices>, opt: Options, fee_of: Fee, now: i64) -> Advice {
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
    let names: HashMap<String, String> = data.goods.iter().map(|(id, name, _)| (id.clone(), name.clone())).collect();
    let mut ladder: Vec<Rung> = prices
        .map(|p| profit::focus_uses(p, &data.recipes, &names, opt, fee_of, FOCUS_CAP, now, crate::trade::MAX_AGE_SECS, 64, 8))
        .unwrap_or_default()
        .into_iter()
        .filter(|f| f.enchant == 0 && profit::raw(&f.raw).is_some_and(|r| r.kind == profile.resource))
        .map(|f| Rung { tier: f.tier, refined: f.name.clone(), crafts: f.crafts, capital: f.cost, gain: f.profit })
        .collect();
    ladder.sort_by_key(|r| r.tier);
    Advice { resource: profile.resource.clone(), style: profile.style.clone(), home: profile.home.clone(), bonus_city: profile.bonus_city().into(), zones, ladder }
}
