//! Is premium worth it, and what to do with the focus it brings. From your own sessions
//! of the last 30 days and live prices.
//! Premium rates used (community guides, no official page found 2026-11-27): +50% gathering
//! yield, +50% fame, +50% silver from mobs, market tax 4% instead of 8%, 10,000 focus a day.
//! Measured when the session had premium (HarvestFinished param 7 = the premium bonus units);
//! estimated as +50% of what was gathered / looted / earned when it did not.

use crate::gamedata::GameData;
use crate::prices::Prices;
use crate::profit::{self, FocusUse};
use crate::session::Session;
use serde::Serialize;
use std::collections::HashMap;

pub const WINDOW_SECS: i64 = 30 * 86400;
pub const FOCUS_PER_DAY: u64 = 10_000;
/// Gold for 30 days of premium. Unverified (a forum post); the player sets it in Settings.
pub const DEFAULT_GOLD_COST: u64 = 3750;
const BONUS: f64 = 0.5;
const TAX_SAVED: f64 = 0.04;

#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct PremiumInfo {
    pub active: bool,
    pub days_left: Option<i64>,
    pub gold_price: Option<u64>,
    pub gold_cost: u64,
    pub cost_silver: Option<i64>,
    /// Played in the last 30 days.
    pub hours: f64,
    pub sessions: usize,
    /// True when every counted session had premium (figures measured, not estimated).
    pub measured: bool,
    /// Silver: premium's share of gathering, of mob silver, and the tax saved if all of it
    /// (gathered + looted items) is sold by sell order.
    pub gather_bonus: i64,
    pub loot_bonus: i64,
    pub tax_bonus: i64,
    pub fame_bonus: i64,
    pub per_hour: Option<i64>,
    pub focus_budget: u64,
    /// Highest raw tier the planner uses (setting, or the highest tier gathered).
    pub focus_max_tier: u8,
    pub focus_tier_auto: bool,
    /// Silver one day's focus adds on the best use, over refining it without focus.
    pub focus_daily: Option<i64>,
    /// Played 30 days like the last 30, plus the daily focus every day.
    pub month_value: Option<i64>,
    /// Hours of play (at this pace) until premium pays for itself, after the month's focus.
    pub break_even_hours: Option<i64>,
    pub focus: Vec<FocusUse>,
}

/// `focus_tier`: highest raw tier the focus planner may use (0 = the highest tier gathered in
/// the last 30 days, T4 when nothing was).
pub fn info(current: &Session, past: &[Session], data: &GameData, prices: Option<&Prices>, gold_cost: u64, station_price: u64, focus_tier: u8, now: i64) -> PremiumInfo {
    let until = current.premium_until.or_else(|| past.iter().rev().find_map(|s| s.premium_until));
    let active = until.is_some_and(|u| u > now);
    let price = |index: &i64| -> f64 {
        let Some(p) = prices else { return 0.0 };
        data.items.get(index).and_then(|i| p.best(&i.id)).map_or(0.0, |(_, q)| q.sell_min as f64)
    };
    let (mut hours, mut sessions, mut measured, mut top_tier) = (0.0, 0, true, 0u8);
    let (mut gather, mut loot, mut sold, mut fame) = (0.0, 0.0, 0.0, 0.0);
    for s in past.iter().chain(std::iter::once(current)) {
        if s.last_ts.is_none_or(|t| (t as i64) < now - WINDOW_SECS) || s.hours() <= 0.0 {
            continue;
        }
        sessions += 1;
        hours += s.hours();
        let had = s.premium_until.zip(s.first_ts).is_some_and(|(u, f)| u as f64 > f);
        measured &= had;
        for (index, n) in &s.gathered {
            top_tier = top_tier.max(data.items.get(index).and_then(|i| i.tier()).unwrap_or(0));
            let p = price(index);
            sold += *n as f64 * p;
            gather += p * if had {
                s.premium_gathered.get(index).map_or(*n as f64 / 3.0, |b| *b as f64)
            } else {
                *n as f64 * BONUS
            };
        }
        sold += s.looted.iter().map(|(i, n)| *n as f64 * price(i)).sum::<f64>();
        // with premium the totals already hold the +50%: its share is a third
        let share = if had { 1.0 / 3.0 } else { BONUS };
        loot += s.looted_silver * share;
        fame += s.fame * share;
    }
    let tax = sold * TAX_SAVED;
    let per_hour = (hours > 0.1).then(|| ((gather + loot + tax) / hours).round() as i64);
    let names: HashMap<String, String> = data.goods.iter().map(|(id, name, _)| (id.clone(), name.clone())).collect();
    let focus_max_tier = if focus_tier > 0 { focus_tier } else if top_tier > 0 { top_tier } else { 4 };
    let focus = prices.map_or_else(Vec::new, |p| {
        let opt = profit::Options { premium: true, station_price, focus_mult: data.focus_mult };
        let fee = |id: &str, n: u64, a: &str, b: &str| crate::travel::fee(data, id, n, a, b).unwrap_or(0);
        profit::focus_uses(p, &data.recipes, &names, opt, &fee, FOCUS_PER_DAY, now, crate::trade::MAX_AGE_SECS, 8, focus_max_tier)
    });
    // only the focus' own share counts for premium: refining without focus is open to all
    let focus_daily = focus.first().map(|f| f.focus_gain);
    let cost_silver = prices.and_then(|p| p.gold).map(|g| (g * gold_cost) as i64);
    let play = per_hour.map(|h| h as f64 * hours);
    let month_value = play.map(|v| v.round() as i64 + focus_daily.unwrap_or(0) * 30);
    let break_even_hours = match (cost_silver, per_hour) {
        (Some(c), Some(h)) if h > 0 => Some(((c - focus_daily.unwrap_or(0) * 30).max(0) as f64 / h as f64).ceil() as i64),
        _ => None,
    };
    PremiumInfo {
        active,
        days_left: until.filter(|_| active).map(|u| (u - now) / 86400),
        gold_price: prices.and_then(|p| p.gold),
        gold_cost,
        cost_silver,
        hours: (hours * 10.0).round() / 10.0,
        sessions,
        measured: measured && sessions > 0,
        gather_bonus: gather.round() as i64,
        loot_bonus: loot.round() as i64,
        tax_bonus: tax.round() as i64,
        fame_bonus: fame.round() as i64,
        per_hour,
        focus_budget: FOCUS_PER_DAY,
        focus_max_tier,
        focus_tier_auto: focus_tier == 0,
        focus_daily,
        month_value,
        break_even_hours,
        focus,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamedata::Item;
    use crate::prices::Quote;

    #[test]
    fn estimates_without_premium_and_measures_with_it() {
        let mut data = GameData::default();
        data.items.insert(1054, Item { id: "T3_FIBER".into(), name: "Flax".into() });
        let mut p = Prices { gold: Some(10_000), ..Default::default() };
        p.quotes.insert(("T3_FIBER".into(), "Lymhurst".into()), Quote { sell_min: 100, seen: 0 });
        let now = 10_000_000;
        let mut s = Session::default();
        (s.first_ts, s.last_ts, s.looted_silver, s.fame) = (Some(now as f64 - 7200.0), Some(now as f64), 2000.0, 9000.0);
        s.gathered.insert(1054, 300);
        let i = info(&s, &[], &data, Some(&p), 3750, 0, 0, now);
        assert!(!i.active && !i.measured);
        assert_eq!(i.focus_max_tier, 3); // highest tier gathered
        // 300 fiber x 50% x 100; mob silver 2000 x 50%; tax 4% of 30,000 sold
        assert_eq!((i.gather_bonus, i.loot_bonus, i.tax_bonus, i.fame_bonus), (15_000, 1000, 1200, 4500));
        assert_eq!((i.cost_silver, i.per_hour), (Some(37_500_000), Some(8600)));
        assert_eq!(i.break_even_hours, Some((37_500_000.0_f64 / 8600.0).ceil() as i64));

        s.premium_until = Some(now + 5 * 86400);
        s.premium_gathered.insert(1054, 90);
        let i = info(&s, &[], &data, Some(&p), 3750, 0, 0, now);
        assert!(i.active && i.measured);
        assert_eq!((i.days_left, i.gather_bonus), (Some(5), 9000));

        // older than 30 days: not counted
        let mut old = Session::default();
        (old.first_ts, old.last_ts) = (Some(0.0), Some(10.0));
        assert_eq!(info(&old, &[], &data, None, 3750, 0, 0, now).sessions, 0);
    }
}
