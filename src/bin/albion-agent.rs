//! User-level agent: reads Albion's UDP 5056 frames (from albion-capture's socket, or a pcap
//! file), decodes them, keeps the session and prints one JSON `View` line per change on stdout.
//! The Swift app runs it as a child process. Commands on stdin: `restart` (new session),
//! `station N` (refining station price per 100 nutrition, 0 = fee not counted).
//! `premiumgold N` (gold for 30 days of premium, for the premium cost).
//! `focustier N` (highest raw tier for the focus planner, 0 = highest tier gathered).
//! `teleportg X` (server multiplier in the teleport fee, albioncore::travel).
//! `focusmult X` (actual / recipe focus cost: the player's spec reduction, 1 = none).
//! `profile {json}` (resource, style, home, server, risk: albioncore::profile::Profile).
//! `record arm <dir>` / `record disarm`: record the next solo dungeon or island visit by itself
//! into <dir> (one-shot), with the few seconds before the zone change.
//!
//! albion-agent [--socket /var/run/albion-capture.sock] [--replay FILE [--pace]]
//!              [--data DIR] [--state DIR] [--no-prices]

use albioncore::{gamedata::GameData, pcap, prices::Prices, session::IDLE_SPLIT_SECS, Decoder, Session};
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

const SERVER_PORT: u16 = 5056;
pub const DEFAULT_SOCKET: &str = "/var/run/albion-capture.sock";

enum Input {
    Bytes(Vec<u8>),
    Capture(String), // capture status changed
    Restart,
    /// Refining station price per 100 nutrition, from the app's settings.
    Station(u64),
    /// Gold for 30 days of premium, from the app's settings.
    PremiumGold(u64),
    /// Highest raw tier for the focus planner (0 = auto), from the app's settings.
    FocusTier(u8),
    /// Teleport fee multiplier, from the app's settings.
    TeleportG(f64),
    /// Actual / recipe focus cost, from the app's settings.
    FocusMult(f64),
    /// The player's profile (JSON), from the app's settings.
    Profile(albioncore::profile::Profile),
    /// The replay file was fully sent.
    Done,
    Prices(Result<Prices, String>),
    /// Start writing the game traffic to this pcap file (None: stop).
    Record(Option<PathBuf>),
    /// Record the next dungeon / island visit into this folder (None: disarm).
    Arm(Option<PathBuf>),
}

/// Prices older than this are fetched again.
const PRICE_REFRESH: Duration = Duration::from_secs(10 * 60);
/// At most one fetch this often (the Albion Data Project rate-limits).
const PRICE_MIN_GAP: Duration = Duration::from_secs(30);
/// After an app restart within this many seconds of the last game traffic, the saved zone is kept.
const KEEP_ZONE_SECS: f64 = 10.0 * 60.0;

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let here = std::env::current_exe().ok().and_then(|p| p.parent().map(|p| p.to_path_buf())).unwrap_or_default();
    let data_dir = arg(&args, "--data").map(PathBuf::from).unwrap_or_else(|| here.join("data"));
    let mut data = GameData::load(&data_dir).unwrap_or_else(|e| panic!("game data in {}: {e}", data_dir.display()));
    let state_dir = arg(&args, "--state").map(PathBuf::from);
    let replay = arg(&args, "--replay");
    let pace = args.iter().any(|a| a == "--pace");

    let (tx, rx) = mpsc::channel::<Input>();
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                let line = line.trim();
                if line == "restart" {
                    let _ = tx.send(Input::Restart);
                } else if let Some(n) = line.strip_prefix("station ").and_then(|n| n.parse().ok()) {
                    let _ = tx.send(Input::Station(n));
                } else if let Some(n) = line.strip_prefix("premiumgold ").and_then(|n| n.parse().ok()) {
                    let _ = tx.send(Input::PremiumGold(n));
                } else if let Some(n) = line.strip_prefix("focustier ").and_then(|n| n.parse().ok()) {
                    let _ = tx.send(Input::FocusTier(n));
                } else if let Some(g) = line.strip_prefix("teleportg ").and_then(|n| n.parse::<f64>().ok()).filter(|g| *g > 0.0) {
                    let _ = tx.send(Input::TeleportG(g));
                } else if let Some(p) = line.strip_prefix("profile ").and_then(|j| serde_json::from_str(j).ok()) {
                    let _ = tx.send(Input::Profile(p));
                } else if let Some(g) = line.strip_prefix("focusmult ").and_then(|n| n.parse::<f64>().ok()).filter(|g| *g > 0.0 && *g <= 1.0) {
                    let _ = tx.send(Input::FocusMult(g));
                } else if line == "record disarm" {
                    let _ = tx.send(Input::Arm(None));
                } else if let Some(dir) = line.strip_prefix("record arm ") {
                    let _ = tx.send(Input::Arm(Some(PathBuf::from(dir))));
                } else if line == "record off" {
                    let _ = tx.send(Input::Record(None));
                } else if let Some(path) = line.strip_prefix("record ") {
                    let _ = tx.send(Input::Record(Some(PathBuf::from(path))));
                }
            }
        });
    }
    let mode = if let Some(file) = replay.clone() {
        let tx = tx.clone();
        std::thread::spawn(move || replay_file(&file, pace, tx));
        "replay"
    } else {
        let path = arg(&args, "--socket").unwrap_or_else(|| DEFAULT_SOCKET.into());
        let tx = tx.clone();
        std::thread::spawn(move || read_socket(&path, tx));
        "live"
    };
    // Price fetches run on their own thread so a slow API never stalls decoding.
    let (price_tx, price_rx) = mpsc::channel::<Vec<String>>();
    {
        let tx = tx.clone();
        std::thread::spawn(move || {
            // daily volumes change slowly: refreshed hourly (or when new ids are wanted), reused between
            let mut history: (std::collections::HashMap<(String, String), albioncore::prices::Volume>, i64, Vec<String>) = Default::default();
            for items in price_rx {
                let t = now();
                let result = Prices::fetch(&items, t).map(|mut p| {
                    if t - history.1 > 3600 || items.iter().any(|i| !history.2.contains(i)) {
                        // a failed history fetch only leaves volumes unknown
                        if let Ok(h) = Prices::fetch_history(&items, t) {
                            history = (h, t, items.clone());
                        }
                    }
                    p.history = history.0.clone();
                    p
                });
                if tx.send(Input::Prices(result)).is_err() {
                    return;
                }
            }
        });
    }
    let offline_prices = args.iter().any(|a| a == "--no-prices");
    drop(tx);

    // The saved zone may be stale (the player moved while the app was off): wait for a Join.
    // A short gap (an update, a relaunch) keeps it: nobody changes maps that often, and the
    // owner would rather not change map just to be found again (2026-11-28).
    let mut session = state_dir.as_ref().and_then(|d| load(d)).unwrap_or_default();
    if session.last_ts.is_none_or(|t| now() as f64 - t > KEEP_ZONE_SECS) {
        session.forget_zone();
    } else {
        session.forget_player();
        // an earlier restart may have dropped it already: the last zone entered is where you are
        if session.zone.is_none() {
            session.zone = session.visits.last().map(|v| v.zone.clone());
        }
    }
    let mut past = state_dir.as_ref().map(|d| load_past(d)).unwrap_or_default();
    let mut capture = if mode == "replay" { "replay".to_string() } else { "no-capture".to_string() };
    let mut stream = pcap::Stream::default();
    let mut dec = Decoder::new();
    let mut dirty = true;
    let mut last_emit = Instant::now() - Duration::from_secs(10);
    let mut prices: Option<Prices> = None;
    let mut live = albioncore::market::Live::default();
    let mut my_orders: albioncore::market::MyOrders = state_dir.as_ref().and_then(|d| serde_json::from_slice(&std::fs::read(d.join("my-orders.json")).ok()?).ok()).unwrap_or_default();
    // provisional ids once had bit 63 set, which the app cannot decode: move them to bit 62
    my_orders.0 = std::mem::take(&mut my_orders.0).into_values().map(|mut o| { if o.id >> 63 == 1 { o.id ^= 3 << 62 } (o.id, o) }).collect();
    let mut station_price: u64 = 0;
    let mut premium_gold: u64 = albioncore::premium::DEFAULT_GOLD_COST;
    let mut focus_tier: u8 = 0;
    let mut profile = albioncore::profile::Profile::default();
    let mut teleport_g = albioncore::travel::G_DEFAULT;
    let mut price_error: Option<String> = None;
    let mut asked: (Vec<String>, Option<Instant>) = (Vec::new(), None);
    // Own recording for finding new event codes (Settings › Advanced): game frames only.
    let mut record: Option<(PathBuf, std::io::BufWriter<std::fs::File>, bool)> = None; // path, file, header written
    // armed: the folder for the next dungeon / island recording; auto: the open recording was
    // started that way (it stops on leaving); started: when the open recording began
    let mut armed: Option<PathBuf> = None;
    let (mut auto, mut started) = (false, 0.0f64);
    // the last few seconds of frames: a dungeon's items and Join arrive just before the zone is known
    let mut recent: std::collections::VecDeque<pcap::Record> = Default::default();

    loop {
        match rx.recv_timeout(Duration::from_millis(250)) {
            Ok(Input::Bytes(b)) => {
                stream.push(&b);
                loop {
                    match stream.next() {
                        Ok(Some(r)) => {
                            let Some(d) = pcap::frame(r.skip, r.ts, &r.frame, SERVER_PORT) else { continue };
                            if record.is_none() && armed.is_some() {
                                recent.push_back(pcap::Record { ts: r.ts, skip: r.skip, frame: r.frame.clone() });
                                while recent.front().is_some_and(|f| r.ts - f.ts > RECENT_SECS) {
                                    recent.pop_front();
                                }
                            }
                            if let Some((path, f, header)) = &mut record {
                                let ok = (if *header { Ok(()) } else { f.write_all(&pcap::file_header(r.skip)) })
                                    .and_then(|_| f.write_all(&pcap::record_bytes(r.ts, &r.frame)));
                                *header = true;
                                if let Err(e) = ok {
                                    eprintln!("recording to {}: {e}", path.display());
                                    record = None;
                                    dirty = true;
                                }
                            }
                            if session.last_ts.is_some_and(|last| d.ts - last > IDLE_SPLIT_SECS) {
                                archive(&state_dir, &session);
                                past.push(session.clone());
                                session.restart();
                                session.forget_zone();
                            }
                            let zone_before = session.zone.clone();
                            for m in dec.feed(d.server, d.payload) {
                                dirty |= session.apply(d.ts, &m);
                                let item = |o: i64| session.inventory.item_of(o).and_then(|i| data.items.get(&i)).map(|it| it.id.clone());
                                let placed = my_orders.placed(&m, session.city(&data).as_deref(), item, d.ts as i64);
                                if placed | my_orders.apply(&m, session.city(&data).as_deref(), d.ts as i64) {
                                    if let Some(dir) = &state_dir {
                                        let _ = std::fs::write(dir.join("my-orders.json"), serde_json::to_vec(&my_orders).unwrap_or_default());
                                    }
                                    dirty = true;
                                }
                                let seen = live.1.len();
                                if live.apply(&m, session.city(&data).as_deref(), d.ts as i64) {
                                    if let (Some(dir), true) = (&state_dir, live.1.len() > seen) {
                                        let mut l: Vec<_> = live.1.iter().cloned().collect();
                                        l.sort();
                                        let _ = std::fs::write(dir.join("market-locations.txt"), l.join("\n") + "\n");
                                    }
                                    if let Some(p) = prices.as_mut() {
                                        live.overlay(p);
                                    }
                                    dirty = true;
                                }
                            }
                            if session.zone != zone_before {
                                let kind = session.zone.as_deref().and_then(instance_kind);
                                if let (None, Some(dir), Some(kind)) = (&record, &armed, kind) {
                                    // armed: open the file and put the buffered lead-in first
                                    let path = dir.join(format!("{kind}-{}.pcap", r.ts as i64));
                                    match std::fs::create_dir_all(dir).and_then(|_| std::fs::File::create(&path)) {
                                        Ok(f) => {
                                            let mut f = std::io::BufWriter::new(f);
                                            let _ = f.write_all(&pcap::file_header(r.skip));
                                            for x in recent.drain(..) {
                                                let _ = f.write_all(&pcap::record_bytes(x.ts, &x.frame));
                                            }
                                            record = Some((path, f, true));
                                            (auto, started, armed) = (true, r.ts, None);
                                        }
                                        Err(e) => eprintln!("recording to {}: {e}", path.display()),
                                    }
                                } else if auto && kind.is_none() {
                                    // left the dungeon / island: the one-shot recording is done
                                    if let Some((_, mut f, _)) = record.take() {
                                        let _ = f.flush();
                                    }
                                    auto = false;
                                }
                                dirty = true;
                            }
                            // a recording left on by hand stops by itself
                            if record.is_some() && !auto && started > 0.0 && r.ts - started > MANUAL_RECORD_SECS {
                                if let Some((_, mut f, _)) = record.take() {
                                    let _ = f.flush();
                                }
                                dirty = true;
                            }
                            if record.is_some() && started == 0.0 {
                                started = r.ts;
                            }
                        }
                        Ok(None) => break,
                        Err(e) => {
                            capture = format!("error: {e}");
                            stream = pcap::Stream::default();
                            dirty = true;
                            break;
                        }
                    }
                }
            }
            Ok(Input::Capture(c)) => {
                // a new connection starts with a fresh pcap header
                stream = pcap::Stream::default();
                capture = c;
                dirty = true;
            }
            Ok(Input::Restart) => {
                archive(&state_dir, &session);
                past.push(session.clone());
                session.restart();
                dirty = true;
            }
            Ok(Input::Record(path)) => {
                if let Some((_, mut f, _)) = record.take() {
                    let _ = f.flush();
                }
                (auto, started) = (false, 0.0);
                if let Some(path) = path {
                    match path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::File::create(&path)) {
                        Ok(f) => record = Some((path, std::io::BufWriter::new(f), false)),
                        Err(e) => eprintln!("recording to {}: {e}", path.display()),
                    }
                }
                dirty = true;
            }
            Ok(Input::Arm(dir)) => {
                armed = dir;
                recent.clear();
                dirty = true;
            }
            Ok(Input::Station(n)) => {
                station_price = n;
                dirty = true;
            }
            Ok(Input::PremiumGold(n)) => {
                premium_gold = n;
                dirty = true;
            }
            Ok(Input::FocusTier(n)) => {
                focus_tier = n;
                dirty = true;
            }
            Ok(Input::TeleportG(g)) => {
                teleport_g = g;
                data.teleport_g = if profile.walk { 0.0 } else { g };
                dirty = true;
            }
            Ok(Input::Profile(p)) => {
                albioncore::prices::set_server(&p.server);
                if p.server != profile.server {
                    prices = None; // another server's prices
                    asked = (Vec::new(), None);
                }
                profile = p;
                // walking: every city-to-city leg costs nothing (the fee formula is linear in G)
                data.teleport_g = if profile.walk { 0.0 } else { teleport_g };
                dirty = true;
            }
            Ok(Input::FocusMult(g)) => {
                data.focus_mult = g;
                dirty = true;
            }
            Ok(Input::Prices(r)) => {
                match r {
                    Ok(mut p) => {
                        live.overlay(&mut p);
                        prices = Some(p);
                        price_error = None;
                    }
                    Err(e) => price_error = Some(e),
                }
                dirty = true;
            }
            Ok(Input::Done) => {
                emit(&session, &past, &data, &capture, prices.as_ref(), &price_error, station_price, (premium_gold, focus_tier), &profile, &state_dir, (record.as_mut().map(|r| { let _ = r.1.flush(); r.0.clone() }), armed.is_some()), &live, &my_orders);
                return;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        }
        if !offline_prices {
            let mut want = session.wanted_prices(&data);
            want.extend(albioncore::journal::ids(&profile.resource));
            want.extend(albioncore::farm::ids(&data.seeds));
            want.sort();
            want.dedup();
            let gap_ok = asked.1.is_none_or(|t| t.elapsed() > PRICE_MIN_GAP);
            let stale = asked.1.is_none_or(|t| t.elapsed() > PRICE_REFRESH);
            if !want.is_empty() && gap_ok && (want != asked.0 || stale) {
                let _ = price_tx.send(want.clone());
                asked = (want, Some(Instant::now()));
            }
        }
        // ponytail: throttled to 2/s, plus a 5 s heartbeat so the duration keeps moving.
        let since = last_emit.elapsed();
        if (dirty && since > Duration::from_millis(500)) || since > Duration::from_secs(5) {
            emit(&session, &past, &data, &capture, prices.as_ref(), &price_error, station_price, (premium_gold, focus_tier), &profile, &state_dir, (record.as_mut().map(|r| { let _ = r.1.flush(); r.0.clone() }), armed.is_some()), &live, &my_orders);
            dirty = false;
            last_emit = Instant::now();
        }
    }
}

#[allow(clippy::too_many_arguments)]
/// Start of the local day (Unix seconds). The offset comes from the system clock once
/// (`date +%z`, e.g. +0300); Turkey has no daylight saving.
fn day_start(now: i64) -> f64 {
    static OFFSET: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    let off = *OFFSET.get_or_init(|| {
        let out = std::process::Command::new("date").arg("+%z").output().ok();
        let z = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        let n: i64 = z.get(1..).and_then(|v| v.parse().ok()).unwrap_or(0);
        let secs = n / 100 * 3600 + n % 100 * 60;
        if z.starts_with('-') { -secs } else { secs }
    });
    ((now + off).div_euclid(86400) * 86400 - off) as f64
}

/// Seconds of frames kept before an armed recording starts.
const RECENT_SECS: f64 = 3.0;
/// A recording started by hand stops after this long (it is easy to forget).
const MANUAL_RECORD_SECS: f64 = 20.0 * 60.0;

/// Zones an armed recording is for: solo dungeons and the island. Not the Mists (other players).
fn instance_kind(zone: &str) -> Option<&'static str> {
    match albioncore::gamedata::activity_key(zone) {
        "@RANDOMDUNGEON@" => Some("dungeon"),
        "@ISLAND@" => Some("island"),
        _ => None,
    }
}

#[allow(clippy::too_many_arguments)]
fn emit(s: &Session, past: &[Session], data: &GameData, capture: &str, prices: Option<&Prices>, price_error: &Option<String>, station_price: u64, (premium_gold, focus_tier): (u64, u8), profile: &albioncore::profile::Profile, state_dir: &Option<PathBuf>, (recording, armed): (Option<PathBuf>, bool), live: &albioncore::market::Live, my_orders: &albioncore::market::MyOrders) {
    // the player's premium setting wins over what the game reported (a copy: never saved)
    let forced;
    let s = match profile.premium {
        Some(p) => {
            let mut c = s.clone();
            c.premium_until = if p { s.premium_until.filter(|u| *u > now()).or(Some(now() + 30 * 86400)) } else { Some(0) };
            forced = c;
            &forced
        }
        None => s,
    };
    let mut view = s.view_with_history(data, capture, prices, now(), past, station_price);
    view.price_error = price_error.clone();
    view.premium_info = Some(albioncore::premium::info(s, past, data, prices, premium_gold, station_price, focus_tier, now()));
    let today = s.today(past, data, prices, day_start(now()), &profile.resource);
    let bonus = profile.bonus_city();
    view.walk = s.walk(data, &profile.home, bonus, today.towns.iter().any(|t| t == bonus), &profile.risk);
    // trade routes: the fast walk within the profile's risk and the safe (blue) one
    let city = |n: &str| albioncore::gamedata::CITY_IDS.iter().find(|c| c.0 == n).map(|c| c.1);
    let hops = |a: &str, b: &str, max: &str| Some(data.path(city(a)?, city(b)?, max)?.len().saturating_sub(1) as u8);
    for t in &mut view.trades {
        t.hops = hops(&t.buy_city, &t.sell_city, &profile.risk);
        t.safe_hops = hops(&t.buy_city, &t.sell_city, "blue");
    }
    view.chill_candidates = s.chill_candidates(data, &profile.resource);
    // journals trade thinly: a day-old price still says enough
    view.journals = prices.map_or_else(Vec::new, |p| albioncore::journal::journals(&profile.resource, p, s.premium_until.is_some_and(|u| u > now()), now() - 86400));
    let opt = albioncore::profit::Options { premium: s.premium_until.is_some_and(|u| u > now()), station_price, focus_mult: data.focus_mult };
    let fee = |id: &str, n: u64, a: &str, b: &str| albioncore::travel::fee(data, id, n, a, b).unwrap_or(0);
    view.advice = Some(albioncore::profile::advice(profile, s, data, prices, opt, &fee, now()));
    view.today = Some(today);
    let all: Vec<&Session> = past.iter().chain(std::iter::once(s)).collect();
    // the ladder only offers tiers your Destiny Board lets you refine
    let board = all.iter().rev().find(|x| !x.destiny.is_empty());
    view.refine_max = board.and_then(|b| data.refine_max(&profile.resource, &b.destiny, &b.destiny_levels));
    view.farm = prices.map_or_else(Vec::new, |p| albioncore::farm::crops(&data.seeds, p, s.premium_until.is_some_and(|u| u > now()), now() - 86400));
    view.unlocks = board.map_or_else(Vec::new, |b| data.next_unlocks(&profile.resource, &b.destiny, &b.destiny_levels, &b.destiny_progress));
    if let (Some(max), Some(a)) = (view.refine_max, view.advice.as_mut()) {
        a.ladder.retain(|r| r.tier <= max);
    }
    let day = day_start(now());
    let spent = all.iter().flat_map(|x| x.focus_spent.iter()).filter(|e| e.0 >= day);
    view.focus_today = spent.fold((0.0, 0.0), |(i, o), e| if e.1 { (i + e.2, o) } else { (i, o + e.2) });
    // the week starts on Monday (Unix day 0 was a Thursday); +12 h lands inside the local day
    let week = day - ((((day + 43200.0) / 86400.0).floor() as i64 + 3).rem_euclid(7) as f64) * 86400.0;
    let ledger = albioncore::session::bank_ledger(&all, data);
    view.bank_value = prices.map(|p| ledger.iter().filter(|(_, n)| **n > 0).filter_map(|(i, n)| Some(p.best(&data.items.get(i)?.id)?.1.sell_min as i64 * n)).sum());
    // the bank's raw stacks get the same "what to do with it" as the bag, from your home city
    view.bank_plans = prices.map_or_else(Vec::new, |p| {
        let home = profile.home.as_str();
        ledger
            .iter()
            .filter(|(_, n)| **n > 0)
            .filter_map(|(i, n)| {
                let it = data.items.get(i)?;
                let mut plan = albioncore::profit::plan(&it.id, *n as u64, p, &data.recipes, opt, Some(home), Some(home), &fee, now())?;
                plan.item = it.name.clone();
                Some(albioncore::session::PlanView { id: it.id.clone(), tier: it.tier(), plan })
            })
            .collect()
    });
    view.bank_kg = ledger.iter().filter(|(_, n)| **n > 0).filter_map(|(i, n)| Some(data.travel.get(&data.items.get(i)?.id)?.0 * *n as f64)).sum();
    view.focus = all.iter().filter_map(|x| x.focus).max_by(|a, b| a.1.total_cmp(&b.1));
    view.bank = Some(
        ledger
            .iter()
            .filter(|(_, n)| **n > 0)
            .map(|(i, n)| {
                let it = data.items.get(i);
                albioncore::session::ItemCount {
                    id: it.map_or_else(|| format!("#{i}"), |x| x.id.clone()),
                    name: it.map_or_else(|| format!("item #{i}"), |x| x.name.clone()),
                    tier: it.and_then(|x| x.tier()),
                    count: *n,
                }
            })
            .collect(),
    );
    view.periods = Some(albioncore::session::Periods {
        session: albioncore::session::period(&[s], data, prices, s.first_ts.unwrap_or(0.0)),
        today: albioncore::session::period(&all, data, prices, day),
        week: albioncore::session::period(&all, data, prices, week),
    });
    view.market = live.list();
    view.my_orders = my_orders.list();
    view.recording = recording.map(|p| p.display().to_string());
    view.record_armed = armed;
    let line = serde_json::to_string(&view).expect("view serializes");
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{line}").and_then(|_| out.flush()).is_err() {
        std::process::exit(0); // the app went away
    }
    if let Some(d) = state_dir {
        let tmp = d.join("session.json.tmp");
        let ok = std::fs::create_dir_all(d)
            .and_then(|_| std::fs::write(&tmp, serde_json::to_vec(s).unwrap()))
            .and_then(|_| std::fs::rename(&tmp, d.join("session.json")));
        if let Err(e) = ok {
            eprintln!("saving session to {}: {e}", d.display());
        }
    }
}

fn load(d: &PathBuf) -> Option<Session> {
    let bytes = std::fs::read(d.join("session.json")).ok()?;
    match serde_json::from_slice(&bytes) {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("ignoring unreadable session.json: {e}");
            None
        }
    }
}

/// Archived sessions (for "last time in this zone"). Unreadable lines are skipped.
fn load_past(d: &PathBuf) -> Vec<Session> {
    let Ok(text) = std::fs::read_to_string(d.join("sessions.jsonl")) else { return vec![] };
    // ponytail: whole history in memory; trim to recent sessions if it ever gets large.
    text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// Finished sessions, one JSON per line.
fn archive(state_dir: &Option<PathBuf>, s: &Session) {
    let (Some(d), Some(_)) = (state_dir, s.first_ts) else { return };
    let line = serde_json::to_string(s).unwrap();
    let ok = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(d.join("sessions.jsonl"))
        .and_then(|mut f| writeln!(f, "{line}"));
    if let Err(e) = ok {
        eprintln!("archiving session: {e}");
    }
}

fn replay_file(file: &str, pace: bool, tx: mpsc::Sender<Input>) {
    let bytes = std::fs::read(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    if !pace {
        let _ = tx.send(Input::Bytes(bytes));
        let _ = tx.send(Input::Done);
        return;
    }
    // Re-emit record by record with the original spacing, to watch the app fill up.
    let mut s = pcap::Stream::default();
    s.push(&bytes);
    let header = bytes[..24].to_vec();
    let _ = tx.send(Input::Bytes(header));
    let mut prev: Option<f64> = None;
    while let Ok(Some(r)) = s.next() {
        if let Some(p) = prev {
            std::thread::sleep(Duration::from_secs_f64((r.ts - p).clamp(0.0, 5.0)));
        }
        prev = Some(r.ts);
        if tx.send(Input::Bytes(pcap::record_bytes(r.ts, &r.frame))).is_err() {
            return;
        }
    }
    let _ = tx.send(Input::Done);
}

#[cfg(unix)]
fn read_socket(path: &str, tx: mpsc::Sender<Input>) {
    use std::os::unix::net::UnixStream;
    let mut last_status = String::new();
    loop {
        let status = match UnixStream::connect(path) {
            Ok(mut sock) => {
                if tx.send(Input::Capture("live".into())).is_err() {
                    return;
                }
                last_status = "live".into();
                let mut buf = vec![0u8; 64 * 1024];
                loop {
                    match sock.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            if tx.send(Input::Bytes(buf[..n].to_vec())).is_err() {
                                return;
                            }
                        }
                    }
                }
                "no-capture".to_string()
            }
            Err(_) => "no-capture".to_string(),
        };
        if status != last_status {
            if tx.send(Input::Capture(status.clone())).is_err() {
                return;
            }
            last_status = status;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}
