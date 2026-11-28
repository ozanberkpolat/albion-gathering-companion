//! Labourer journals: an empty journal in the bag fills with the fame of its gathering kind;
//! a full one sells. Per tier: what an empty one costs, what a full one brings after tax,
//! and the profit per 1,000 fame, so the app can say what a session's gathering fame was worth.

use crate::prices::Prices;
use crate::profit::SETUP_FEE;
use serde::Serialize;

#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct Journal {
    pub tier: u8,
    /// Fame to fill it (items.xml `maxfame`).
    pub fame: u64,
    pub empty: u64,
    pub empty_city: &'static str,
    pub full: u64,
    pub full_city: &'static str,
    /// Full journal after tax and listing fee, minus the empty one.
    pub profit: i64,
    pub per_kfame: i64,
}

/// Journal name part for a profile resource (FIBER, WOOD, ORE, HIDE, ROCK).
fn kind(resource: &str) -> &str {
    if resource == "ROCK" { "STONE" } else { resource }
}

/// ponytail: maxfame doubles per tier from 450 at T2 (checked against items.xml T2..T8, 2026-11-28).
fn max_fame(tier: u8) -> u64 {
    450 << (tier - 2)
}

pub fn ids(resource: &str) -> Vec<String> {
    (2..=8).flat_map(|t| ["EMPTY", "FULL"].map(|s| format!("T{t}_JOURNAL_{}_{s}", kind(resource)))).collect()
}

pub fn journals(resource: &str, p: &Prices, premium: bool, since: i64) -> Vec<Journal> {
    let tax = if premium { 0.04 } else { 0.08 };
    (2..=8u8)
        .filter_map(|t| {
            let id = |s: &str| format!("T{t}_JOURNAL_{}_{s}", kind(resource));
            let (empty_city, e) = p.cheapest(&id("EMPTY"), since)?;
            let (full_city, f) = p.best(&id("FULL")).filter(|(_, q)| q.seen >= since)?;
            let profit = (f.sell_min as f64 * (1.0 - SETUP_FEE - tax)).round() as i64 - e.sell_min as i64;
            let fame = max_fame(t);
            Some(Journal { tier: t, fame, empty: e.sell_min, empty_city, full: f.sell_min, full_city, profit, per_kfame: profit * 1000 / fame as i64 })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::Quote;

    #[test]
    fn profit_is_full_after_tax_minus_empty() {
        let mut p = Prices::default();
        p.quotes.insert(("T4_JOURNAL_FIBER_EMPTY".into(), "Lymhurst".into()), Quote { sell_min: 1000, seen: 10 });
        p.quotes.insert(("T4_JOURNAL_FIBER_FULL".into(), "Martlock".into()), Quote { sell_min: 10_000, seen: 10 });
        let j = journals("FIBER", &p, true, 0);
        assert_eq!(j.len(), 1);
        assert_eq!((j[0].tier, j[0].fame, j[0].profit, j[0].per_kfame), (4, 1800, 8350, 4638));
        assert_eq!(max_fame(8), 28800);
        assert!(ids("ROCK").contains(&"T5_JOURNAL_STONE_FULL".to_string()));
    }
}
