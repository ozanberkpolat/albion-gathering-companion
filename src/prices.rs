//! Market prices from the Albion Data Project (https://www.albion-online-data.com), EU server.
//! Crowd-sourced: a price is what some player's client last saw, so every quote carries its age.

use serde::Deserialize;
use std::collections::HashMap;

/// Albion Data Project server: europe, west (Americas) or east (Asia); set from the profile.
static SERVER: std::sync::RwLock<&'static str> = std::sync::RwLock::new("europe");

pub fn set_server(name: &str) {
    let s = match name { "west" => "west", "east" => "east", _ => "europe" };
    *SERVER.write().unwrap() = s;
}

fn host() -> String {
    format!("https://{}.albion-online-data.com/api/v2/stats", SERVER.read().unwrap())
}
/// Royal cities we compare. Caerleon is left out: the road there is red/black zone.
pub const CITIES: [&str; 5] = ["Thetford", "Lymhurst", "Martlock", "Fort Sterling", "Bridgewatch"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quote {
    /// Cheapest sell order: what you list against, and what buying costs you.
    pub sell_min: u64,
    /// Seconds since epoch when that was seen.
    pub seen: i64,
}

#[derive(Debug, Default, Clone)]
pub struct Prices {
    pub quotes: HashMap<(String, String), Quote>, // (item id, city)
    /// Highest buy order (what selling instantly gets you), same keys; `sell_min` holds the price.
    pub bids: HashMap<(String, String), Quote>,
    pub fetched: i64,
    /// Silver per gold on the in-game gold market (median of the last 24 hourly prices), if fetched.
    pub gold: Option<u64>,
    /// (item id, city) -> daily trade volume and average price over the last 7 full days.
    pub history: HashMap<(String, String), Volume>,
}

/// A sell order above this many times the 7-day average is a one-off listing, not a price.
pub const SPIKE: f64 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Volume {
    /// Units traded per day (ADP `item_count`; observed meaning, not documented).
    pub per_day: u64,
    pub avg_price: u64,
}

#[derive(Deserialize)]
struct HistRow {
    location: String,
    item_id: String,
    data: Vec<HistPoint>,
}

#[derive(Deserialize)]
struct HistPoint {
    item_count: u64,
    avg_price: u64,
    timestamp: String,
}

/// Daily history -> 7-day means, today's partial day left out.
pub fn parse_history(json: &str, now: i64) -> Result<HashMap<(String, String), Volume>, String> {
    let rows: Vec<HistRow> = serde_json::from_str(json).map_err(|e| format!("history JSON: {e}"))?;
    let today = now - now.rem_euclid(86400);
    let mut out = HashMap::new();
    for r in rows {
        let days: Vec<&HistPoint> = r.data.iter().filter(|d| parse_utc(&d.timestamp).is_some_and(|t| t < today && t >= today - 7 * 86400)).collect();
        if days.is_empty() {
            continue;
        }
        let n = days.len() as u64;
        out.insert(
            (r.item_id, r.location),
            Volume { per_day: days.iter().map(|d| d.item_count).sum::<u64>() / n, avg_price: days.iter().map(|d| d.avg_price).sum::<u64>() / n },
        );
    }
    Ok(out)
}


#[derive(Deserialize)]
struct GoldRow {
    price: u64,
}

/// Hourly gold prices, newest first -> their median (one hour swings by 10% or more).
pub fn parse_gold(json: &str) -> Option<u64> {
    let mut v: Vec<u64> = serde_json::from_str::<Vec<GoldRow>>(json).ok()?.into_iter().map(|r| r.price).filter(|p| *p > 0).collect();
    v.sort_unstable();
    v.get(v.len() / 2).copied()
}

#[derive(Deserialize)]
struct Row {
    item_id: String,
    city: String,
    sell_price_min: u64,
    sell_price_min_date: String,
    #[serde(default)]
    buy_price_max: u64,
    #[serde(default)]
    buy_price_max_date: String,
}

/// "2026-11-26T17:25:00" (UTC) -> epoch seconds.
pub fn parse_utc(s: &str) -> Option<i64> {
    let n = |r: std::ops::Range<usize>| s.get(r)?.parse::<i64>().ok();
    let (y, m, d, hh, mm, ss) = (n(0..4)?, n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?, n(17..19)?);
    // days from civil (Howard Hinnant)
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hh * 3600 + mm * 60 + ss)
}

impl Prices {
    pub fn parse(json: &str, fetched: i64) -> Result<Prices, String> {
        let rows: Vec<Row> = serde_json::from_str(json).map_err(|e| format!("price JSON: {e}"))?;
        let mut p = Prices { fetched, ..Default::default() };
        for r in rows {
            let key = (r.item_id, r.city);
            if let (true, Some(seen)) = (r.buy_price_max > 0, parse_utc(&r.buy_price_max_date)) {
                p.bids.insert(key.clone(), Quote { sell_min: r.buy_price_max, seen });
            }
            if let (true, Some(seen)) = (r.sell_price_min > 0, parse_utc(&r.sell_price_min_date)) {
                p.quotes.insert(key, Quote { sell_min: r.sell_price_min, seen });
            }
        }
        Ok(p)
    }

    pub fn bid(&self, item: &str, city: &str) -> Option<Quote> {
        self.bids.get(&(item.to_string(), city.to_string())).copied()
    }

    pub fn get(&self, item: &str, city: &str) -> Option<Quote> {
        self.quotes.get(&(item.to_string(), city.to_string())).copied()
    }

    /// Cheapest sell order among the royal cities, seen after `since`: where buying costs least.
    pub fn cheapest(&self, item: &str, since: i64) -> Option<(&'static str, Quote)> {
        CITIES.iter().filter_map(|c| Some((*c, self.get(item, c).filter(|q| q.seen >= since)?))).min_by_key(|(_, q)| q.sell_min)
    }

    /// Highest cheapest-sell-order among the royal cities.
    pub fn best(&self, item: &str) -> Option<(&'static str, Quote)> {
        CITIES.iter().filter_map(|c| Some((*c, self.get(item, c)?))).max_by_key(|(_, q)| q.sell_min)
    }

    pub fn volume(&self, item: &str, city: &str) -> Option<Volume> {
        self.history.get(&(item.to_string(), city.to_string())).copied()
    }

    /// A sell order far above what the item traded at over the week: likely nobody pays it.
    pub fn spike(&self, item: &str, city: &str, price: u64) -> bool {
        self.volume(item, city).is_some_and(|v| v.avg_price > 0 && price as f64 > v.avg_price as f64 * SPIKE)
    }

    /// Daily history for `items` in the royal cities (ADP allows 180 requests a minute; the agent
    /// asks once an hour). Blocking, through curl like `fetch`.
    pub fn fetch_history(items: &[String], now: i64) -> Result<HashMap<(String, String), Volume>, String> {
        let cities: Vec<String> = CITIES.iter().map(|c| c.replace(' ', "")).collect();
        let mut all = HashMap::new();
        for chunk in items.chunks(40) {
            let url = format!("{}/history/{}.json?time-scale=24&locations={}&qualities=1", host(), chunk.join(","), cities.join(","));
            let out = std::process::Command::new("curl")
                .args(["-fsS", "--compressed", "--max-time", "30", &url])
                .output()
                .map_err(|e| format!("curl: {e}"))?;
            if !out.status.success() {
                return Err(format!("history: {}", String::from_utf8_lossy(&out.stderr).trim()));
            }
            all.extend(parse_history(&String::from_utf8_lossy(&out.stdout), now)?);
        }
        Ok(all)
    }

    /// Fetches through the system curl (no TLS stack in the binary). Blocking.
    /// Chunked: a few hundred ids do not fit one URL.
    pub fn fetch(items: &[String], now: i64) -> Result<Prices, String> {
        let cities: Vec<String> = CITIES.iter().map(|c| c.replace(' ', "")).collect();
        let mut all = Prices { fetched: now, ..Default::default() };
        for chunk in items.chunks(80) {
            let url = format!("{}/prices/{}.json?locations={}&qualities=1", host(), chunk.join(","), cities.join(","));
            let out = std::process::Command::new("curl")
                .args(["-fsS", "--compressed", "--max-time", "20", &url])
                .output()
                .map_err(|e| format!("curl: {e}"))?;
            if !out.status.success() {
                return Err(format!("prices: {}", String::from_utf8_lossy(&out.stderr).trim()));
            }
            let p = Prices::parse(&String::from_utf8_lossy(&out.stdout), now)?;
            all.quotes.extend(p.quotes);
            all.bids.extend(p.bids);
        }
        // the gold price only feeds the premium cost: a failure leaves it unknown, prices stay
        all.gold = std::process::Command::new("curl")
            .args(["-fsS", "--compressed", "--max-time", "20", &format!("{}/gold?count=24", host())])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| parse_gold(&String::from_utf8_lossy(&o.stdout)));
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_api_rows() {
        let json = r#"[{"item_id":"T3_FIBER","city":"Lymhurst","quality":1,"sell_price_min":154,"sell_price_min_date":"2026-11-26T14:25:00","sell_price_max":0,"sell_price_max_date":"0001-01-01T00:00:00","buy_price_min":0,"buy_price_min_date":"0001-01-01T00:00:00","buy_price_max":0,"buy_price_max_date":"0001-01-01T00:00:00"},
                       {"item_id":"T3_FIBER","city":"Thetford","quality":1,"sell_price_min":101,"sell_price_min_date":"2026-11-26T19:25:00","sell_price_max":0,"sell_price_max_date":"0001-01-01T00:00:00","buy_price_min":0,"buy_price_min_date":"0001-01-01T00:00:00","buy_price_max":96,"buy_price_max_date":"2026-11-26T19:25:00"},
                       {"item_id":"T3_FIBER","city":"Martlock","quality":1,"sell_price_min":0,"sell_price_min_date":"0001-01-01T00:00:00","sell_price_max":0,"sell_price_max_date":"0001-01-01T00:00:00","buy_price_min":0,"buy_price_min_date":"0001-01-01T00:00:00","buy_price_max":0,"buy_price_max_date":"0001-01-01T00:00:00"}]"#;
        let p = Prices::parse(json, 0).unwrap();
        assert_eq!(p.quotes.len(), 2); // the empty Martlock row is dropped
        assert_eq!(p.bid("T3_FIBER", "Thetford").unwrap().sell_min, 96);
        assert_eq!(p.bids.len(), 1);
        assert_eq!(p.best("T3_FIBER").unwrap().0, "Lymhurst");
        assert_eq!(parse_utc("1970-01-02T00:00:01"), Some(86401));
        assert_eq!(parse_gold(r#"[{"price":9830,"timestamp":"2026-11-27T11:00:00"},{"price":11055,"timestamp":"x"},{"price":11099,"timestamp":"y"}]"#), Some(11055));
        assert_eq!(p.cheapest("T3_FIBER", 0).unwrap().0, "Thetford");
        assert_eq!(parse_utc("2026-11-26T14:25:00"), Some(1795703100));
        // history: today's partial day (11-27) and days older than a week left out
        let now = parse_utc("2026-11-27T15:00:00").unwrap();
        let h = parse_history(r#"[{"location":"Lymhurst","item_id":"T4_CLOTH","quality":1,"data":[
            {"item_count":999999,"avg_price":999,"timestamp":"2026-11-10T00:00:00"},
            {"item_count":100,"avg_price":240,"timestamp":"2026-11-25T00:00:00"},
            {"item_count":300,"avg_price":260,"timestamp":"2026-11-26T00:00:00"},
            {"item_count":5,"avg_price":500,"timestamp":"2026-11-27T00:00:00"}]}]"#, now).unwrap();
        let p = Prices { history: h, ..Default::default() };
        assert_eq!(p.volume("T4_CLOTH", "Lymhurst"), Some(Volume { per_day: 200, avg_price: 250 }));
        assert!(p.spike("T4_CLOTH", "Lymhurst", 380) && !p.spike("T4_CLOTH", "Lymhurst", 370));
    }
}

#[cfg(test)]
mod live {
    /// Network: `cargo test -- --ignored live_fetch`
    #[test]
    #[ignore]
    fn live_fetch() {
        let goods: Vec<String> = std::fs::read_to_string("data/trade.tsv").unwrap().lines()
            .filter(|l| !l.starts_with('#')).map(|l| l.split('\t').next().unwrap().to_string()).collect();
        let p = super::Prices::fetch(&goods, 0).unwrap();
        assert!(p.best("T3_HIDE").is_some(), "{:?}", p.quotes);
        assert!(p.quotes.keys().any(|(i, _)| i.ends_with("@4")), "no .4 quote");
        eprintln!("{} goods, {} sell quotes, {} buy orders", goods.len(), p.quotes.len(), p.bids.len());
    }
}
