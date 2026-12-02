//! Live market prices from the game's own market window. When the player opens a market and
//! browses an item, the server answers with the orders as JSON strings (the same answer the
//! Albion Data Project client reads). Passive, like everything else here: nothing is sent.
//! Found by content ("UnitPriceSilver" in a string array of any response), so a renumbered
//! operation code after a patch does not break it.

use crate::photon::{Kind, Message, Value};
use crate::prices::{Prices, Quote};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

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
        // the player's own orders carry the same price field: they are not the market's book
        if m.kind != Kind::Response || m.code == Some(crate::codes::OP_MY_ORDERS) {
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

/// One of the player's own orders, from the market window's "My Orders" list (op 94, in clear,
/// measured 2026-12-01). The list has no location (LocationId is null): the city the player stood in
/// when it came is the order's city, so a list that showed every city would be filed under one.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MyOrder {
    pub id: u64,
    pub item: String,
    pub quality: u8,
    pub city: String,
    /// Sell order (offer); false = buy order (request).
    pub sell: bool,
    pub price: u64,
    /// Units still open, and the most seen open (the order's size, if first seen before anything sold).
    pub amount: u64,
    pub placed: u64,
    /// "2026-12-31T07:22:42", UTC.
    pub expires: String,
    /// Epoch seconds of the last look at this city's list.
    pub seen: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Mine {
    id: u64,
    item_type_id: String,
    #[serde(default)]
    enchantment_level: u8,
    #[serde(default = "normal")]
    quality_level: u8,
    unit_price_silver: u64,
    amount: u64,
    auction_type: String,
    #[serde(default)]
    expires: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct MyOrders(pub BTreeMap<u64, MyOrder>);

impl MyOrders {
    /// One answer is the whole list of one side (param 2: 1 = sell, 2 = buy) in the city the player
    /// is in: it replaces that side there, so a filled or cancelled order drops out.
    pub fn apply(&mut self, m: &Message, city: Option<&str>, now: i64) -> bool {
        if m.kind != Kind::Response || m.code != Some(crate::codes::OP_MY_ORDERS) {
            return false;
        }
        let (Some(city), Some(Value::Array(a))) = (city, m.params.get(&0)) else { return false };
        let sell = match m.int(2) {
            Some(1) => true,
            Some(2) => false,
            _ => return false,
        };
        let old: BTreeMap<u64, MyOrder> = std::mem::take(&mut self.0);
        let (gone, keep): (BTreeMap<_, _>, BTreeMap<_, _>) = old.into_iter().partition(|(_, o)| o.city == city && o.sell == sell);
        self.0 = keep;
        for o in a.iter().filter_map(Value::str).filter_map(|s| serde_json::from_str::<Mine>(s).ok()) {
            let item = if o.enchantment_level > 0 { format!("{}@{}", o.item_type_id, o.enchantment_level) } else { o.item_type_id };
            let placed = gone.get(&o.id).map_or(o.amount, |p| p.placed.max(o.amount));
            let sell = o.auction_type == "offer";
            self.0.insert(o.id, MyOrder { id: o.id, item, quality: o.quality_level, city: city.into(), sell, price: o.unit_price_silver / 10_000, amount: o.amount, placed, expires: o.expires.chars().take(19).collect(), seen: now });
        }
        true
    }

    /// A sell order just placed, before any "My Orders" list shows it: filed under an id of its own
    /// (bit 62 set), which the next list of that city replaces with the real order. The end date
    /// is only known from the list.
    // ponytail: a refused order (no silver for the fee) stays until that city's list is opened
    pub fn placed(&mut self, m: &Message, city: Option<&str>, item: impl Fn(i64) -> Option<String>, now: i64) -> bool {
        if m.kind != Kind::Request || m.code != Some(crate::codes::OP_SELL_ORDER) {
            return false;
        }
        let (Some(city), Some(item), Some(price)) = (city, m.int(2).and_then(item), m.int(3)) else { return false };
        let amount = m.int(1).unwrap_or(1).max(1) as u64;
        // bit 62, not 63: the app decodes ids as Int (Int64); 1 << 63 froze its window (2026-12-02)
        let id = 1 << 62 | (now as u64) << 8 | (self.0.len() as u64 & 0xff);
        self.0.insert(id, MyOrder { id, item, quality: 1, city: city.into(), sell: true, price: price as u64 / 10_000, amount, placed: amount, expires: String::new(), seen: now });
        true
    }

    pub fn list(&self) -> Vec<MyOrder> {
        let mut v: Vec<_> = self.0.values().cloned().collect();
        v.sort_by(|a, b| (&a.city, !a.sell, &a.item).cmp(&(&b.city, !b.sell, &b.item)));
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

    #[test]
    fn my_orders_replace_one_side_in_one_city() {
        let mine = |id: u64, n: u64| Value::Str(format!(r#"{{"Id":{id},"ItemTypeId":"T4_FIBER","LocationId":null,"QualityLevel":1,"EnchantmentLevel":0,"UnitPriceSilver":1150000,"Amount":{n},"AuctionType":"offer","Expires":"2026-12-31T07:22:42.211984","SellerName":"x"}}"#));
        let mut m = Message { kind: Kind::Response, code: Some(crate::codes::OP_MY_ORDERS), params: Default::default() };
        m.params.insert(0, Value::Array(vec![mine(1, 999), mine(2, 809)]));
        m.params.insert(2, Value::Int(1));
        let mut o = MyOrders::default();
        assert!(o.apply(&m, Some("Lymhurst"), 10));
        assert_eq!((o.0[&1].price, o.0[&1].amount, o.0[&1].city.as_str(), o.0[&1].expires.as_str()), (115, 999, "Lymhurst", "2026-12-31T07:22:42"));
        // the market's book does not take the player's own orders
        assert!(!Live::default().apply(&m, Some("Lymhurst"), 10));
        // later: 400 of order 1 sold, order 2 filled; the size stays
        m.params.insert(0, Value::Array(vec![mine(1, 599)]));
        assert!(o.apply(&m, Some("Lymhurst"), 20));
        assert_eq!((o.0[&1].amount, o.0[&1].placed, o.0.len()), (599, 999, 1));
        // the buy side's empty answer and another city leave these alone
        m.params.insert(0, Value::Array(vec![]));
        m.params.insert(2, Value::Int(2));
        assert!(o.apply(&m, Some("Lymhurst"), 30));
        m.params.insert(2, Value::Int(1));
        assert!(o.apply(&m, Some("Martlock"), 30));
        assert_eq!(o.0.len(), 1);
        assert!(!o.apply(&m, None, 30));

        // placing a sell order shows at once, and the city's next list replaces it
        let mut p = Message { kind: Kind::Request, code: Some(crate::codes::OP_SELL_ORDER), params: Default::default() };
        for (k, v) in [(0, 8), (1, 1), (2, 1121642), (3, 499_930_000), (4, 720)] {
            p.params.insert(k, Value::Int(v));
        }
        assert!(o.placed(&p, Some("Lymhurst"), |obj| (obj == 1121642).then(|| "T5_MOUNT_OX".into()), 40));
        assert!(o.0.values().any(|x| x.item == "T5_MOUNT_OX" && x.price == 49_993 && x.amount == 1));
        // the app decodes ids as Int64
        assert!(o.0.keys().all(|&id| id <= i64::MAX as u64));
        m.params.insert(0, Value::Array(vec![mine(1, 599)]));
        assert!(o.apply(&m, Some("Lymhurst"), 50));
        assert_eq!(o.0.len(), 1);
    }
}

