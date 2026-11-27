//! City-to-city resource trading: buy where a raw or refined resource is cheap, teleport it
//! (Travel Planner fee per unit, crate::travel), sell where it is dear.
//! Two ways to sell at the destination, never blended:
//! - "instant": into the highest buy order. Tax only, and the price is there now.
//! - "order": list against the cheapest sell order. 2.5% setup fee + tax, and it waits for a buyer.
//! The prices endpoint has no volumes: a spread says nothing about how many units it holds.

use crate::gamedata::GameData;
use crate::prices::{Prices, CITIES};
use crate::profit::SETUP_FEE;
use serde::Serialize;

/// A quote older than this does not make a route (crowd-sourced prices go stale fast).
pub const MAX_AGE_SECS: i64 = 4 * 3600;
pub const MAX_ROUTES: usize = 40;
/// Thinner margins than this are within the noise of crowd-sourced prices.
pub const MIN_ROI: f64 = 5.0;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Trade {
    pub id: String,
    pub name: String,
    pub tier: u8,
    pub enchant: u8,
    pub buy_city: String,
    /// What one unit costs (cheapest sell order at the buy city).
    pub buy: u64,
    pub sell_city: String,
    /// "instant" (buy order) or "order" (sell order); the better of the two.
    pub how: String,
    pub sell: u64,
    /// Silver left per unit after fees and tax.
    pub net: i64,
    /// net / buy, percent.
    pub roi: f64,
    pub net_per_kg: f64,
    pub kg: f64,
    /// Teleport fee per unit, already taken out of `net`.
    pub teleport: u64,
    /// Units traded per day at the selling city (7-day mean), when known.
    pub volume: Option<u64>,
    /// Map changes on the blue/yellow walking route, when there is one (shown, not costed).
    pub hops: Option<u8>,
    /// Map changes on the blue-only route (the app's profile sets `hops` to its risk limit).
    pub safe_hops: Option<u8>,
    /// Age of the older of the two quotes, minutes.
    pub age_min: i64,
}

fn tax(premium: bool) -> f64 {
    if premium { 0.04 } else { 0.08 }
}

/// Routes with at least MIN_ROI percent margin, best silver per kg first (a mount's load is the real limit).
/// With `from` (the city the player stands in) routes leaving it come first.
pub fn routes(data: &GameData, prices: &Prices, premium: bool, now: i64, from: Option<&str>) -> Vec<Trade> {
    let fresh = |seen: i64| now - seen <= MAX_AGE_SECS;
    let mut out = Vec::new();
    for (id, name, kg) in &data.goods {
        for a in CITIES {
            let Some(ask) = prices.get(id, a).filter(|q| fresh(q.seen)) else { continue };
            for b in CITIES {
                if a == b {
                    continue;
                }
                let hops = data.city_hops.get(&(a.to_string(), b.to_string())).copied();
                let teleport = crate::travel::fee(data, id, 1, a, b).unwrap_or(0);
                let instant = prices.bid(id, b).filter(|q| fresh(q.seen)).map(|q| ("instant", q, q.sell_min as f64 * (1.0 - tax(premium))));
                // a listing far above the week's average is not a price anyone pays
                let order = prices.get(id, b).filter(|q| fresh(q.seen) && !prices.spike(id, b, q.sell_min)).map(|q| ("order", q, q.sell_min as f64 * (1.0 - SETUP_FEE - tax(premium))));
                let Some((how, q, got)) = [instant, order].into_iter().flatten().max_by(|x, y| x.2.total_cmp(&y.2)) else { continue };
                let net = (got - ask.sell_min as f64 - teleport as f64).round() as i64;
                if (net as f64) < ask.sell_min as f64 * MIN_ROI / 100.0 || net <= 0 {
                    continue;
                }
                let (tier, enchant) = tier_enchant(id);
                out.push(Trade {
                    id: id.clone(),
                    name: name.clone(),
                    tier,
                    enchant,
                    buy_city: a.into(),
                    buy: ask.sell_min,
                    sell_city: b.into(),
                    how: how.into(),
                    sell: q.sell_min,
                    net,
                    roi: (net as f64 / ask.sell_min as f64 * 1000.0).round() / 10.0,
                    net_per_kg: (net as f64 / kg).round(),
                    kg: *kg,
                    teleport,
                    volume: prices.volume(id, b).map(|v| v.per_day),
                    hops,
                    safe_hops: None,
                    age_min: (now - ask.seen.min(q.seen)) / 60,
                });
            }
        }
    }
    // the app sorts by kg, % or per unit: keep the best MAX_ROUTES of each, routes from here too
    let mut keep: Vec<Trade> = Vec::new();
    let keys: [fn(&Trade) -> f64; 3] = [|t| t.net_per_kg, |t| t.roi, |t| t.net as f64];
    for key in keys {
        out.sort_by(|x, y| (Some(y.buy_city.as_str()) == from).cmp(&(Some(x.buy_city.as_str()) == from)).then(key(y).total_cmp(&key(x))));
        for t in out.iter().take(MAX_ROUTES) {
            if !keep.contains(t) {
                keep.push(t.clone());
            }
        }
    }
    keep.sort_by(|x, y| (Some(y.buy_city.as_str()) == from).cmp(&(Some(x.buy_city.as_str()) == from)).then(y.net_per_kg.total_cmp(&x.net_per_kg)));
    keep
}

/// "T5_LEATHER_LEVEL2@2" -> (5, 2).
fn tier_enchant(id: &str) -> (u8, u8) {
    let tier = id.strip_prefix('T').and_then(|t| t.split('_').next()?.parse().ok()).unwrap_or(0);
    (tier, id.split_once('@').and_then(|(_, e)| e.parse().ok()).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::Quote;

    fn data() -> GameData {
        let mut d = GameData::default();
        d.goods = vec![("T5_LEATHER_LEVEL1@1".into(), "Uncommon Cured Leather".into(), 0.76)];
        d.city_hops.insert(("Martlock".into(), "Lymhurst".into()), 7);
        d
    }

    fn q(p: &mut std::collections::HashMap<(String, String), Quote>, city: &str, price: u64, seen: i64) {
        p.insert(("T5_LEATHER_LEVEL1@1".into(), city.into()), Quote { sell_min: price, seen });
    }

    #[test]
    fn instant_vs_order_fees_and_freshness() {
        let now = 100_000;
        let mut p = Prices::default();
        q(&mut p.quotes, "Martlock", 1000, now - 60);
        q(&mut p.quotes, "Lymhurst", 1300, now - 120);
        q(&mut p.bids, "Lymhurst", 1200, now - 60);
        let r = routes(&data(), &p, true, now, None);
        assert_eq!(r.len(), 1);
        // order 1300 x (1 - 0.025 - 0.04) = 1215.5 beats instant 1200 x 0.96 = 1152
        assert_eq!((r[0].how.as_str(), r[0].net, r[0].hops, r[0].age_min), ("order", 216, Some(7), 2));
        assert_eq!(r[0].net_per_kg, 284.0);
        assert_eq!((r[0].tier, r[0].enchant), (5, 1));
        // without premium: order 1300 x 0.895 = 1163.5 vs instant 1200 x 0.92 = 1104
        assert_eq!(routes(&data(), &p, false, now, None)[0].net, 164);
        // a stale sell order leaves only the instant sale
        q(&mut p.quotes, "Lymhurst", 1300, now - MAX_AGE_SECS - 1);
        let r = routes(&data(), &p, true, now, None);
        assert_eq!((r[0].how.as_str(), r[0].net), ("instant", 152));
        // a stale buy leg drops the route
        q(&mut p.quotes, "Martlock", 1000, now - MAX_AGE_SECS - 1);
        assert!(routes(&data(), &p, true, now, None).is_empty());
    }

    #[test]
    fn cheap_high_margin_survives_the_cap() {
        let mut d = data();
        let mut p = Prices::default();
        for i in 0..MAX_ROUTES + 5 {
            let id = format!("T8_METALBAR_{i}");
            d.goods.push((id.clone(), id.clone(), 2.56));
            p.quotes.insert((id.clone(), "Martlock".into()), Quote { sell_min: 100_000, seen: 0 });
            p.bids.insert((id, "Lymhurst".into()), Quote { sell_min: 120_000, seen: 0 });
        }
        q(&mut p.quotes, "Martlock", 100, 0);
        q(&mut p.bids, "Lymhurst", 200, 0); // 92% margin, but only 116 silver per kg
        let r = routes(&d, &p, true, 0, None);
        assert!(r.iter().any(|t| t.id == "T5_LEATHER_LEVEL1@1"));
    }

    #[test]
    fn teleport_fee_comes_off_and_red_routes_teleport() {
        let mut p = Prices::default();
        q(&mut p.quotes, "Lymhurst", 1000, 0);
        q(&mut p.bids, "Martlock", 2000, 0);
        let mut d = data();
        d.teleport_g = 1.0;
        d.travel.insert("T5_LEATHER_LEVEL1@1".into(), (0.76, 1.0));
        // no safe walk Lymhurst -> Martlock, but a teleport: 2 apart, ceil(150 x 0.76) x 2 = 228
        let r = routes(&d, &p, true, 0, None);
        assert_eq!((r[0].hops, r[0].teleport, r[0].net), (None, 228, 1920 - 1000 - 228));
        // a fee bigger than the margin drops the route
        d.travel.insert("T5_LEATHER_LEVEL1@1".into(), (0.76, 8.0));
        assert!(routes(&d, &p, true, 0, None).is_empty());
    }
}

#[cfg(test)]
mod live {
    /// Network: `cargo test --lib -- --ignored live_routes --nocapture`
    #[test]
    #[ignore]
    fn live_routes() {
        let d = crate::gamedata::GameData::load(std::path::Path::new("data")).unwrap();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
        let ids: Vec<String> = d.goods.iter().map(|g| g.0.clone()).collect();
        let p = crate::prices::Prices::fetch(&ids, now).unwrap();
        assert_eq!(d.city_hops.len(), 20);
        for t in super::routes(&d, &p, true, now, None) {
            eprintln!("{:<28} {:>13} {:>6} -> {:>13} {:>6} {:<7} net {:>5} {:>5}% {:>5}/kg {:>6} tp {:?} hops {:>3} min", t.name, t.buy_city, t.buy, t.sell_city, t.sell, t.how, t.net, t.roi, t.net_per_kg, t.teleport, t.hops, t.age_min);
        }
    }
}
