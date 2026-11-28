//! Island farming: what one plant of each crop or herb brings in a day, with and without
//! watering, from data/seeds.tsv (game files) and live prices. Each plant yields 3-6 of its
//! product, doubled with premium; part of the seed comes back, more when watered (focus).

use crate::prices::Prices;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq)]
pub struct Seed {
    pub seed: String,
    pub product: String,
    pub tier: u8,
    pub back: f64,
    pub water: f64,
    pub merchant: u64,
}

pub fn parse(tsv: &str) -> Vec<Seed> {
    tsv.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            Some(Seed { seed: f.first()?.to_string(), product: f.get(1)?.to_string(), tier: f.get(2)?.parse().ok()?, back: f.get(3)?.parse().ok()?, water: f.get(4)?.parse().ok()?, merchant: f.get(5)?.parse().ok()? })
        })
        .collect()
}

pub fn ids(seeds: &[Seed]) -> Vec<String> {
    seeds.iter().flat_map(|s| [s.seed.clone(), s.product.clone()]).collect()
}

#[derive(Debug, Serialize, Clone, PartialEq)]
pub struct Crop {
    pub seed: String,
    pub product: String,
    pub tier: u8,
    /// Silver per product unit after tax and listing fee, where it sells best.
    pub product_net: f64,
    pub product_city: &'static str,
    /// What a seed costs you (cheapest of market and island merchant).
    pub seed_price: u64,
    /// Seeds back per plant, unwatered and watered.
    pub back: f64,
    pub back_watered: f64,
    /// Silver per plant per harvest, unwatered and watered (seed bought or sold at seed_price).
    pub per_plant: f64,
    pub per_plant_watered: f64,
}

pub fn crops(seeds: &[Seed], p: &Prices, premium: bool, since: i64) -> Vec<Crop> {
    let tax = if premium { 0.04 } else { 0.08 };
    let yield_ = 4.5 * if premium { 2.0 } else { 1.0 };
    seeds
        .iter()
        .filter_map(|s| {
            let (city, q) = p.best(&s.product).filter(|(_, q)| q.seen >= since)?;
            let product_net = q.sell_min as f64 * (1.0 - crate::profit::SETUP_FEE - tax);
            let market = p.cheapest(&s.seed, since).map(|(_, q)| q.sell_min);
            let seed_price = market.map_or(s.merchant, |m| m.min(s.merchant));
            let value = |back: f64| yield_ * product_net + (back - 1.0) * seed_price as f64;
            Some(Crop {
                seed: s.seed.clone(),
                product: s.product.clone(),
                tier: s.tier,
                product_net,
                product_city: city,
                seed_price,
                back: s.back,
                back_watered: s.back + s.water,
                per_plant: value(s.back),
                per_plant_watered: value(s.back + s.water),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::Quote;

    #[test]
    fn bean_with_premium_and_watering() {
        let seeds = parse("T2_FARM_BEAN_SEED\tT2_BEAN\t2\t0.3333\t1.3333\t3000\n");
        let mut p = Prices::default();
        p.quotes.insert(("T2_BEAN".into(), "Thetford".into()), Quote { sell_min: 454, seen: 10 });
        p.quotes.insert(("T2_FARM_BEAN_SEED".into(), "Thetford".into()), Quote { sell_min: 2553, seen: 10 });
        let c = &crops(&seeds, &p, true, 0)[0];
        assert_eq!(c.seed_price, 2553);
        // 9 beans x 454 x 0.935, seeds: lose 2/3 unwatered, gain 2/3 watered
        assert!((c.per_plant - (9.0 * 454.0 * 0.935 - 0.6667 * 2553.0)).abs() < 1.0);
        assert!((c.per_plant_watered - (9.0 * 454.0 * 0.935 + 0.6666 * 2553.0)).abs() < 1.0);
    }
}
