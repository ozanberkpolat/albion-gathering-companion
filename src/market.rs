//! Live market prices from the game's own market window. When the player opens a market and
//! browses an item, the server answers with the orders as JSON strings (the same answer the
//! Albion Data Project client reads). Passive, like everything else here: nothing is sent.
//! Found by content ("UnitPriceSilver" in a string array of any response), so a renumbered
//! operation code after a patch does not break it.

use crate::photon::{Kind, Message, Value};
use crate::prices::{Prices, Quote};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Order {
    item_type_id: String,
    #[serde(default)]
    enchantment_level: u8,
    /// Silver × 10000.
    unit_price_silver: u64,
    #[serde(default)]
    amount: u64,
    /// "offer" = sell order, "request" = buy order.
    auction_type: String,
    /// The market the order sits in: "3003" is the Black Market (Caerleon's own market is
    /// "3005"), the numbers the Albion Data Project uses.
    #[serde(default)]
    location_id: serde_json::Value,
    /// 1 = normal. Only normal quality is kept, like the public prices (qualities=1): a better
    /// quality's order would read as a price a normal item cannot get.
    #[serde(default = "normal")]
    quality_level: u8,
}

fn normal() -> u8 {
    1
}

/// Black Market orders are bought from inside Caerleon, so the player's city alone files them
/// under Caerleon. The order's own location tells them apart; the Black Market only buys.
fn market_of(o: &Order, city: &str) -> String {
    let loc = match &o.location_id { serde_json::Value::String(s) => s.clone(), v => v.to_string() };
    if o.auction_type == "request" && (loc == "3003" || loc.contains("BLACK")) { "Black Market".into() } else { city.into() }
}

/// What the market window showed for one item in one city.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct LiveQuote {
    pub item: String,
    pub city: String,
    /// Cheapest sell order seen, and how many sit at that price.
    pub sell: Option<u64>,
    pub sell_amount: u64,
    /// Highest buy order seen.
    pub buy: Option<u64>,
    pub buy_amount: u64,
    /// Epoch seconds of the newest look at either side.
    pub seen: i64,
}

#[derive(Debug, Default)]
/// .1: each "location side city" seen once, written next to the session for checking.
pub struct Live(pub HashMap<(String, String), LiveQuote>, pub HashSet<String>);

impl Live {
    /// Takes the orders out of one message, if it carries any. True when something changed.
    pub fn apply(&mut self, m: &Message, city: Option<&str>, now: i64) -> bool {
        let Some(city) = city else { return false };
        if m.kind != Kind::Response {
            return false;
        }
        let mut sells: HashMap<(String, String), (u64, u64)> = HashMap::new();
        let mut buys: HashMap<(String, String), (u64, u64)> = HashMap::new();
        for v in m.params.values() {
            let Value::Array(a) = v else { continue };
            for s in a.iter().filter_map(Value::str).filter(|s| s.contains("UnitPriceSilver")) {
                let Ok(o) = serde_json::from_str::<Order>(s) else { continue };
                // ponytail: the Black Market's location id is not yet confirmed from a live window; log each new one once
                self.1.insert(format!("{} {} in {city}", o.location_id, o.auction_type));
                if o.quality_level != 1 {
                    continue;
                }
                let market = market_of(&o, city);
                let id = if o.enchantment_level > 0 { format!("{}@{}", o.item_type_id, o.enchantment_level) } else { o.item_type_id };
                let price = o.unit_price_silver / 10_000;
                let (side, better): (_, fn(u64, u64) -> bool) = match o.auction_type.as_str() {
                    "offer" => (&mut sells, |a, b| a < b),
                    "request" => (&mut buys, |a, b| a > b),
                    _ => continue,
                };
                let e = side.entry((id, market)).or_insert((price, 0));
                if better(price, e.0) {
                    *e = (price, 0);
                }
                if price == e.0 {
                    e.1 += o.amount;
                }
            }
        }
        if sells.is_empty() && buys.is_empty() {
            return false;
        }
        // one answer is one side of the book: it replaces that side, the other side stays
        let book = &mut self.0;
        let new = |(id, city): &(String, String)| LiveQuote { item: id.clone(), city: city.clone(), sell: None, sell_amount: 0, buy: None, buy_amount: 0, seen: now };
        for (k, (p, n)) in sells {
            let q = book.entry(k.clone()).or_insert_with(|| new(&k));
            (q.sell, q.sell_amount, q.seen) = (Some(p), n, now);
        }
        for (k, (p, n)) in buys {
            let q = book.entry(k.clone()).or_insert_with(|| new(&k));
            (q.buy, q.buy_amount, q.seen) = (Some(p), n, now);
        }
        true
    }

    /// Puts the live quotes over the fetched ones where they are newer, so every card
    /// (bag advice, bank, ladder) uses what the player just saw.
    pub fn overlay(&self, p: &mut Prices) {
        for ((id, city), q) in &self.0 {
            let key = (id.clone(), city.clone());
            for (map, price) in [(&mut p.quotes, q.sell), (&mut p.bids, q.buy)] {
                if let Some(price) = price {
                    if map.get(&key).is_none_or(|old| old.seen <= q.seen) {
                        map.insert(key.clone(), Quote { sell_min: price, seen: q.seen });
                    }
                }
            }
        }
    }

    pub fn list(&self) -> Vec<LiveQuote> {
        let mut v: Vec<_> = self.0.values().cloned().collect();
        v.sort_by(|a, b| b.seen.cmp(&a.seen));
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(id: &str, ench: u8, price: u64, n: u64, kind: &str) -> Value {
        Value::Str(format!(r#"{{"Id":1,"ItemTypeId":"{id}","ItemGroupTypeId":"{id}","LocationId":"1002","QualityLevel":1,"EnchantmentLevel":{ench},"UnitPriceSilver":{},"Amount":{n},"AuctionType":"{kind}","Expires":"2026-12-29T00:00:00"}}"#, price * 10_000))
    }

    #[test]
    fn cheapest_offer_and_best_request_per_item() {
        let mut m = Message { kind: Kind::Response, code: Some(999), params: Default::default() };
        m.params.insert(0, Value::Array(vec![order("T5_FIBER", 0, 385, 10, "offer"), order("T5_FIBER", 0, 382, 4, "offer"), order("T5_FIBER", 0, 382, 6, "offer"), order("T4_FIBER_LEVEL1", 1, 131, 50, "offer")]));
        let mut live = Live::default();
        assert!(live.apply(&m, Some("Thetford"), 100));
        let q = &live.0[&("T5_FIBER".into(), "Thetford".into())];
        assert_eq!((q.sell, q.sell_amount, q.buy), (Some(382), 10, None));
        assert!(live.0.contains_key(&("T4_FIBER_LEVEL1@1".into(), "Thetford".into())));

        m.params.insert(0, Value::Array(vec![order("T5_FIBER", 0, 370, 1, "request"), order("T5_FIBER", 0, 378, 2, "request")]));
        assert!(live.apply(&m, Some("Thetford"), 200));
        let q = &live.0[&("T5_FIBER".into(), "Thetford".into())];
        assert_eq!((q.sell, q.buy, q.buy_amount, q.seen), (Some(382), Some(378), 2, 200));

        // a Black Market buy order seen from Caerleon is filed under the Black Market
        let bmo = Value::Str(r#"{"ItemTypeId":"T6_MAIN_SWORD","EnchantmentLevel":0,"UnitPriceSilver":500000000,"Amount":1,"AuctionType":"request","LocationId":3003}"#.into());
        let q4 = Value::Str(r#"{"ItemTypeId":"T6_MAIN_SWORD","QualityLevel":4,"UnitPriceSilver":900000000,"Amount":1,"AuctionType":"request","LocationId":"3003"}"#.into());
        m.params.insert(0, Value::Array(vec![bmo, q4, order("T6_MAIN_SWORD", 0, 40_000, 1, "request")]));
        assert!(live.apply(&m, Some("Caerleon"), 250));
        assert_eq!(live.0[&("T6_MAIN_SWORD".into(), "Black Market".into())].buy, Some(50_000));
        assert_eq!(live.0[&("T6_MAIN_SWORD".into(), "Caerleon".into())].buy, Some(40_000));

        // outside a city, or a message without orders: nothing
        assert!(!live.apply(&m, None, 300));
        m.params.insert(0, Value::Array(vec![Value::Str("hello".into())]));
        assert!(!live.apply(&m, Some("Thetford"), 300));

        let mut p = Prices::default();
        p.quotes.insert(("T5_FIBER".into(), "Thetford".into()), Quote { sell_min: 400, seen: 150 });
        p.quotes.insert(("T4_FIBER_LEVEL1@1".into(), "Thetford".into()), Quote { sell_min: 999, seen: 500 });
        live.overlay(&mut p);
        assert_eq!(p.quotes[&("T5_FIBER".into(), "Thetford".into())].sell_min, 382);
        assert_eq!(p.bids[&("T5_FIBER".into(), "Thetford".into())].sell_min, 378);
        assert_eq!(p.quotes[&("T4_FIBER_LEVEL1@1".into(), "Thetford".into())].sell_min, 999, "fetched newer than live: kept");
    }
}
