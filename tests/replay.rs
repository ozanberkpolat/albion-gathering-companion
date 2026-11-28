//! Replays the 2026-11-26 spike capture (owner on the Mac, 2.8 min, Thetford -> Windripple Fen
//! and back). Expected numbers were cross-checked with tools/spike_decode.py.

use albioncore::{codes, gamedata::GameData, pcap, Decoder, Kind, Session};
use std::path::Path;

/// Replays the capture; `from` skips messages until that many Join responses were seen
/// (to simulate starting the app mid-game).
fn replay_from(skip_joins: usize) -> (Decoder, Session) {
    let bytes = std::fs::read("tests/fixtures/spike-2026-11-26.pcap").unwrap();
    let mut dec = Decoder::new();
    let mut s = Session::default();
    let mut joins = 0;
    for r in pcap::records(&bytes).unwrap() {
        let Some(d) = pcap::frame(r.skip, r.ts, &r.frame, 5056) else { continue };
        for m in dec.feed(d.server, d.payload) {
            if joins >= skip_joins {
                s.apply(d.ts, &m);
            }
            if m.kind == Kind::Response && m.code == Some(codes::OP_JOIN) {
                joins += 1;
            }
        }
    }
    (dec, s)
}

fn replay() -> (Decoder, Session) {
    replay_from(0)
}

fn data() -> GameData {
    GameData::load(Path::new("data")).unwrap()
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn started_mid_game_still_counts_after_first_fame() {
    // Join into 0204 (the third) is skipped: no own id from Join, but UpdateFame gives it away.
    // In this capture the first fame event comes before the first own harvest, so nothing is lost.
    let (_, s) = replay_from(3);
    assert!(s.tracking());
    assert_eq!(s.zone.as_deref(), Some("0007")); // known again from the later map changes
    let total: i64 = s.gathered.values().sum();
    assert_eq!(total, 29);
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn silver_baseline_from_join() {
    let (_, s) = replay();
    assert_eq!(s.silver_start, Some(80710.7353));
    assert!(s.silver_delta().unwrap() > 0.0);
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn view_has_zone_profile() {
    let (_, mut s) = replay_from(0);
    // stop at Windripple Fen: rebuild until the third join
    s.zone = Some("0204".into());
    let v = s.view(&data(), "replay", None, 0);
    let z = v.zone.unwrap();
    assert_eq!(z.name, "Windripple Fen");
    let p = z.profile.unwrap();
    assert_eq!((p.tier, p.safety.as_str()), (4, "blue"));
    assert_eq!(v.gathered[0].tier, Some(2));
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn decodes_capture() {
    let (dec, _) = replay();
    assert_eq!(dec.stats.decoded, 14411);
    assert_eq!(dec.stats.duplicates, 1036); // byte-identical Wi-Fi retransmits
    assert_eq!(dec.stats.encrypted, 41);
    assert_eq!(dec.stats.errors, 0);
    assert_eq!(dec.stats.malformed, 0);
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn tracks_own_session_only() {
    let (_, s) = replay();
    let data = data();
    assert_eq!(s.player.as_deref(), Some("PlayerName"));
    assert_eq!(s.zones, ["0007", "0000", "0204", "0000", "0007"]);
    assert_eq!(data.zone_name("0204"), "Windripple Fen");
    // Other players gathered T3 fiber next to us; it must not count.
    let gathered: Vec<_> = s.gathered.iter().map(|(i, n)| (data.items[i].id.as_str(), *n)).collect();
    assert_eq!(gathered, [("T2_WOOD", 13), ("T3_HIDE", 16)]);
    assert!((s.fame - 346.2).abs() < 0.01, "fame {}", s.fame);
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn stream_survives_any_chunking() {
    // The live socket splits the pcap stream anywhere.
    let bytes = std::fs::read("tests/fixtures/spike-2026-11-26.pcap").unwrap();
    let whole = pcap::records(&bytes).unwrap();
    let mut s = pcap::Stream::default();
    let mut got = Vec::new();
    for chunk in bytes.chunks(997) {
        s.push(chunk);
        while let Some(r) = s.next().unwrap() {
            got.push(r);
        }
    }
    assert_eq!(got.len(), whole.len());
    assert!(got.iter().zip(&whole).all(|(a, b)| a.frame == b.frame && a.ts == b.ts));
}

/// The libpcap FFI used by albion-capture, through pcap_open_offline (no root needed).
#[cfg(target_os = "macos")]
#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn capture_ffi_reads_fixture() {
    use albioncore::capture::{stream_header, stream_record, Capture, Next};
    let path = "tests/fixtures/spike-2026-11-26.pcap";
    let mut cap = Capture::open_offline(path).unwrap();
    let mut streamed = stream_header(cap.link());
    loop {
        match cap.next().unwrap() {
            Next::Packet(p) => streamed.extend(stream_record(&p)),
            Next::Timeout => {}
            Next::End => break,
        }
    }
    let ours = pcap::records(&std::fs::read(path).unwrap()).unwrap();
    let via_ffi = pcap::records(&streamed).unwrap();
    assert_eq!(via_ffi.len(), ours.len()); // the fixture holds only udp 5056
    assert!(via_ffi.iter().zip(&ours).all(|(a, b)| a.frame == b.frame));
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn plans_and_suggestion_with_prices() {
    use albioncore::prices::{Prices, Quote};
    let (_, mut s) = replay();
    s.zone = Some("0204".into());
    let data = data();
    let wanted = s.wanted_prices(&data);
    assert!(wanted.contains(&"T3_FIBER".to_string()) && wanted.contains(&"T2_LEATHER".to_string()));
    let mut p = Prices::default();
    for (i, c, v) in [("T3_FIBER", "Lymhurst", 154), ("T3_HIDE", "Martlock", 139), ("T3_WOOD", "Bridgewatch", 121), ("T3_LEATHER", "Lymhurst", 289)] {
        p.quotes.insert((i.into(), c.into()), Quote { sell_min: v, seen: 0 });
    }
    let v = s.view(&data, "replay", Some(&p), 0);
    let sug = v.suggestion.unwrap();
    assert_eq!((sug.item.as_str(), sug.city.as_str()), ("T3_FIBER", "Lymhurst"));
    assert_eq!(v.premium, Some(true)); // expiry 2026-11-29 > epoch 0
    let hide = v.plans.iter().find(|p| p.id == "T3_HIDE").unwrap();
    assert_eq!(hide.plan.count, 16);
    assert_eq!(hide.plan.missing, ["T2_LEATHER @ Martlock"]);
    // a real capture shows no patch warning (bag matched, harvests are raw resources)
    assert!(v.warning.is_none(), "{:?}", v.warning);
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn harvests_have_zone_and_position_and_bag_advice() {
    use albioncore::prices::{Prices, Quote};
    let (_, s) = replay();
    // every own harvest is placed: same total as `gathered`, all in Windripple Fen
    assert_eq!(s.harvests.iter().map(|h| h.amount).sum::<i64>(), 29);
    assert!(s.harvests.iter().all(|h| h.zone == "0204" && h.x.abs() < 1000.0 && (h.x, h.y) != (0.0, 0.0)));
    // every zone entry carries the wallet at that moment (Join silver)
    assert!(s.visits.iter().all(|v| v.silver.is_some()), "{:?}", s.visits);
    let mut p = Prices::default();
    for (i, c, v) in [("T3_HIDE", "Martlock", 139), ("T3_LEATHER", "Lymhurst", 289), ("T2_LEATHER", "Martlock", 57), ("T2_WOOD", "Thetford", 40), ("T2_PLANKS", "Fort Sterling", 60)] {
        p.quotes.insert((i.into(), c.into()), Quote { sell_min: v, seen: 0 });
    }
    let data = data();
    let v = s.view_with_history(&data, "replay", Some(&p), 0, &[s.clone()], 0);
    let wf = v.zones_summary.iter().find(|z| z.id == "0204").unwrap();
    assert_eq!(wf.silver, Some(16 * 139 + 13 * 40));
    assert!(wf.seconds > 60);
    let bag = v.bag.unwrap();
    let hide = bag.steps.iter().find(|s| s.item == "Thin Hide").unwrap();
    // from Thetford: teleporting 16 hide to Martlock (944) and 12 leather on to Lymhurst (1416)
    // eats the refining margin, so selling the hide raw in Martlock wins
    assert_eq!((hide.action.as_str(), hide.city.as_str()), ("raw", "Martlock"));
    let plan = &v.plans.iter().find(|p| p.id == "T3_HIDE").unwrap().plan;
    let refine = plan.paths.iter().find(|p| p.kind == "refine").unwrap();
    assert_eq!(refine.travel, 944 + 1416);
    assert!(bag.total >= bag.raw_total);
    // a fiber profile in Windripple Fen: blue swamps nearby, Lymhurst as the bonus city
    let mut s3 = s.clone();
    s3.zone = Some("0204".into());
    let prof = albioncore::profile::Profile { risk: "blue".into(), ..Default::default() };
    let a = albioncore::profile::advice(&prof, &s3, &data, None, Default::default(), &|_, _, _, _| 0, 0);
    assert_eq!(a.bonus_city, "Lymhurst");
    assert!(a.zones.first().is_some_and(|z| z.name == "Windripple Fen" && z.hops == 0), "{:?}", a.zones);
    assert!(a.zones.iter().all(|z| data.zones[&z.id].safety == "blue"));
    // the blue walk Thetford -> Lymhurst: 14 map changes, all blue, starting where we stand
    let w = s.walk(&data, "Thetford", "Lymhurst", false, "yellow").unwrap();
    let safe = w.safe.as_ref().unwrap();
    assert_eq!((safe.steps.len(), safe.at, safe.next.as_deref()), (15, Some(0), Some("Chillhag")));
    assert!(safe.steps[1..14].iter().all(|z| z.safety == "blue"));
    // the fast walk through yellow is shorter and never leaves blue/yellow
    let fast = w.fast.as_ref().expect("a shorter blue/yellow walk");
    assert!(fast.steps.len() < 15 && fast.steps.iter().all(|z| ["blue", "yellow", "city"].contains(&z.safety.as_str())), "{:?}", fast.steps);
    eprintln!("fast walk: {} maps", fast.steps.len() - 1);
    assert!(s.walk(&data, "Thetford", "Lymhurst", false, "blue").unwrap().fast.is_none());
    // today: the town visit carries wallet and bag, so its earnings can be told
    let t = s.today(&[], &data, Some(&p), 0.0, "FIBER");
    let th = t.town_visits.iter().find(|r| r.name == "Thetford").unwrap();
    assert!(th.bag.is_some(), "{:?}", t.town_visits);
    // standing in Thetford Market now; history and map are for open-world zones only
    assert!(v.here_before.is_none() && v.map.is_none());
    let mut s2 = s.clone();
    s2.zone = Some("0204".into());
    let m = s2.view(&data, "replay", None, 0).map.unwrap();
    assert_eq!(m.bounds, [-415.0, -415.0, 415.0, 415.0]);
    assert_eq!(m.points.iter().map(|p| p.amount).sum::<i64>(), 29);
    assert!(m.points.iter().all(|p| p.x.abs() <= 415.0 && p.y.abs() <= 415.0));
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn real_bag_follows_the_game() {
    let (_, s) = replay();
    let data = data();
    assert!(s.inventory.known());
    let bag: Vec<(String, i64)> = s.inventory.contents().iter().map(|(i, n)| (data.items[i].id.clone(), *n)).collect();
    // the two stacks gathered in Windripple Fen are in the bag after coming home ...
    assert!(bag.contains(&("T3_HIDE".into(), 16)) && bag.contains(&("T2_WOOD".into(), 13)), "{bag:?}");
    // ... next to what was already there: 15 stacks of simple items (114 units) and, since the
    // equipment event (30) counts too, the tools and the bag (11) that used to be invisible
    assert!(bag.contains(&("T3_2H_TOOL_SICKLE".into(), 1)) && bag.contains(&("T2_BAG".into(), 1)), "{bag:?}");
    assert_eq!(bag.iter().map(|(_, n)| *n).sum::<i64>(), 114 + 11);
    let v = s.view(&data, "replay", None, 0);
    assert_eq!(v.bag_source, "inventory");
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn node_card_follows_the_harvested_node() {
    // stop right after the first wood swing in Windripple Fen
    let bytes = std::fs::read("tests/fixtures/spike-2026-11-26.pcap").unwrap();
    let mut dec = Decoder::new();
    let mut s = Session::default();
    let data = data();
    let mut cards = Vec::new();
    for r in pcap::records(&bytes).unwrap() {
        let Some(d) = pcap::frame(r.skip, r.ts, &r.frame, 5056) else { continue };
        for m in dec.feed(d.server, d.payload) {
            if s.apply(d.ts, &m) {
                if let Some(c) = s.view(&data, "replay", None, 0).node {
                    cards.push((c.item.clone(), c.charges));
                }
            }
        }
    }
    // the hide node (T3, 3 charges) then the wood node (T2), charges counting down to 0
    assert!(cards.contains(&("T3_HIDE".into(), 3)), "{cards:?}");
    assert!(cards.contains(&("T3_HIDE".into(), 0)));
    assert!(cards.contains(&("T2_WOOD".into(), 0)));
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn nearby_zones_from_windripple_fen() {
    use albioncore::prices::{Prices, Quote};
    let (_, mut s) = replay();
    s.zone = Some("0204".into());
    let data = data();
    let near = data.nearby("0204", 1);
    // Sleetwater Basin (0201, T5 yellow) and Gwan Gorge (4210, T3) are next door; Thetford is a city
    assert!(near.contains(&("0201".into(), 1)) && near.contains(&("4210".into(), 1)) && !near.iter().any(|(z, _)| z == "0000"));
    let mut p = Prices::default();
    for id in s.wanted_prices(&data) {
        let t: u64 = id[1..2].parse().unwrap();
        p.quotes.insert((id.clone(), "Lymhurst".into()), Quote { sell_min: 50 * t * t, seen: 0 });
    }
    let v = s.view(&data, "replay", Some(&p), 0);
    assert!(!v.nearby.is_empty());
    let first = &v.nearby[0];
    assert!(first.vs_here.unwrap() > 1.0 && first.tier >= 4, "{first:?}");
    assert!(v.nearby.windows(2).all(|w| w[0].value >= w[1].value));
}

/// PvE from synthetic messages in the verified shapes (no PvE capture yet): fame and loot are
/// kept per zone, dungeons included, and looted items get a sale line.
#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn pve_per_zone_and_loot_sale() {
    use albioncore::{prices::{Prices, Quote}, Message, Value};
    use std::collections::HashMap;
    let msg = |kind, code, p: Vec<(u8, Value)>| Message { kind, code: Some(code), params: p.into_iter().collect::<HashMap<_, _>>() };
    let data = GameData::load(Path::new("data")).unwrap();
    let sword = *data.items.iter().find(|(_, i)| i.id == "T4_MAIN_SWORD").unwrap().0;
    let mut s = Session::default();
    let join = |zone: &str| msg(Kind::Response, codes::OP_JOIN, vec![(0, Value::Int(7)), (2, Value::Str("Me".into())), (8, Value::Str(zone.into()))]);
    s.apply(0.0, &join("0204"));
    s.apply(10.0, &msg(Kind::Event, codes::EV_UPDATE_FAME, vec![(0, Value::Int(7)), (2, Value::Int(1_000 * 10_000)), (3, Value::Int(1))]));
    s.apply(20.0, &msg(Kind::Event, codes::EV_OTHER_GRABBED_LOOT, vec![(2, Value::Str("Me".into())), (3, Value::Bool(false)), (4, Value::Int(sword)), (5, Value::Int(2))]));
    s.apply(30.0, &msg(Kind::Event, codes::EV_OTHER_GRABBED_LOOT, vec![(2, Value::Str("Me".into())), (3, Value::Bool(true)), (5, Value::Int(500 * 10_000))]));
    s.apply(400.0, &join("DNG-KPR-02-MAIN-010"));
    s.apply(500.0, &msg(Kind::Event, codes::EV_UPDATE_FAME, vec![(0, Value::Int(7)), (2, Value::Int(300 * 10_000)), (3, Value::Int(1))]));
    s.apply(800.0, &msg(Kind::Event, codes::EV_OTHER_GRABBED_LOOT, vec![(2, Value::Str("Someone".into())), (3, Value::Bool(true)), (5, Value::Int(99 * 10_000))]));

    let mut p = Prices::default();
    p.quotes.insert(("T4_MAIN_SWORD".into(), "Martlock".into()), Quote { sell_min: 5_000, seen: 0 });
    assert!(s.wanted_prices(&data).contains(&"T4_MAIN_SWORD".to_string()));
    let v = s.view_with_history(&data, "replay", Some(&p), 0, &[], 0);
    let fen = v.pve.iter().find(|z| z.id == "0204").unwrap();
    assert_eq!((fen.fame, fen.loot_silver, fen.loot_value, fen.seconds), (1000, 500, Some(10_000), 400));
    assert_eq!(fen.loot_per_hour, Some(94_500)); // (10 000 + 500) / 400 s
    let dng = v.pve.iter().find(|z| z.id.starts_with("DNG")).unwrap();
    assert_eq!((dng.fame, dng.loot_silver, dng.tier, dng.name.as_str()), (300, 0, None, "Stoneroot Caverns"));
    assert_eq!((fen.kills, fen.fame_per_kill), (1, Some(1000)));
    assert_eq!(v.pve_best.len(), 2); // both 5+ minutes, best fame per hour first
    assert_eq!(v.pve_best[0].id, "0204");
    assert_eq!((v.loot_sale[0].city.as_str(), v.loot_sale[0].total), ("Martlock", 10_000));
}

/// The app's own recording (file_header + record_bytes) reads back like the tcpdump capture.
#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn own_recording_round_trips() {
    let bytes = std::fs::read("tests/fixtures/spike-2026-11-26.pcap").unwrap();
    let recs = pcap::records(&bytes).unwrap();
    let mut out = pcap::file_header(recs[0].skip);
    for r in &recs {
        out.extend(pcap::record_bytes(r.ts, &r.frame));
    }
    let back = pcap::records(&out).unwrap();
    assert_eq!(back.len(), recs.len());
    assert_eq!((back[100].skip, &back[100].frame), (recs[100].skip, &recs[100].frame));
    assert!((back[100].ts - recs[100].ts).abs() < 1e-5);
}

/// 2026-11-27 PvE capture (owner on the Mac, 2 min open world, app's own recording, started
/// mid-zone so no Join): 2 own kills of 4442.4 fame each, 72 gathering fame on the side,
/// 2 x 1117.4355 silver picked up.
#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn pve_capture_kills() {
    use albioncore::{Message, Value};
    let bytes = std::fs::read("tests/fixtures/pve-2026-11-27.pcap").unwrap();
    let mut dec = Decoder::new();
    let mut s = Session::default();
    // the zone is not in the capture: a Join as the app would have seen it before
    let join = Message { kind: Kind::Response, code: Some(codes::OP_JOIN), params: [(0, Value::Int(265973)), (2, Value::Str("PlayerName".into())), (8, Value::Str("0204".into()))].into_iter().collect() };
    s.apply(0.0, &join);
    for r in pcap::records(&bytes).unwrap() {
        let Some(d) = pcap::frame(r.skip, r.ts, &r.frame, 5056) else { continue };
        for m in dec.feed(d.server, d.payload) {
            s.apply(d.ts, &m);
        }
    }
    let data = GameData::load(Path::new("data")).unwrap();
    let v = s.view_with_history(&data, "replay", None, 0, &[], 0);
    assert_eq!(v.pve.len(), 1);
    let z = &v.pve[0];
    assert_eq!((z.kills, z.fame, z.fame_per_kill, z.loot_silver), (2, 8885, Some(4442), 2235));
    assert_eq!(v.fame, 8957); // kill + gathering fame
}

#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn focus_update_sets_focus_left() {
    use albioncore::photon::{Kind, Message, Value};
    use std::collections::HashMap;
    let mut s = albioncore::Session::default();
    // money update adopts the own id (7) before the first map change
    s.apply(1.0, &Message { kind: Kind::Event, code: Some(81), params: HashMap::from([(0, Value::Int(7)), (1, Value::Int(10_000))]) });
    s.apply(2.0, &Message { kind: Kind::Event, code: Some(10), params: HashMap::from([(0, Value::Int(7)), (2, Value::Float(-120.0)), (3, Value::Float(29_880.0))]) });
    s.apply(3.0, &Message { kind: Kind::Event, code: Some(10), params: HashMap::from([(0, Value::Int(8)), (3, Value::Float(5.0))]) });
    assert_eq!(s.focus, Some((29_880.0, 2.0)));
}

/// The 2026-11-26 capture carries the Destiny Board: the T4 cloth node is listed at level 0
/// (reachable, not open), so refining is open up to T3.
#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn destiny_board_says_refine_up_to_t3() {
    use albioncore::{gamedata::GameData, pcap, Decoder, Session};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = GameData::load(&dir.join("data")).unwrap();
    let bytes = std::fs::read(dir.join("tests/fixtures/spike-2026-11-26.pcap")).unwrap();
    let (mut dec, mut s) = (Decoder::new(), Session::default());
    for r in pcap::records(&bytes).unwrap() {
        let Some(d) = pcap::frame(r.skip, r.ts, &r.frame, 5056) else { continue };
        for m in dec.feed(d.server, d.payload) {
            s.apply(d.ts, &m);
        }
    }
    assert_eq!(data.refine_max("FIBER", &s.destiny, &s.destiny_levels), Some(3));
    let t4 = s.destiny.iter().position(|i| data.destiny[*i as usize] == "CRAFT_REFINE_FIBER_T4").unwrap();
    let mut lv = s.destiny_levels.clone();
    lv[t4] = 1;
    assert_eq!(data.refine_max("FIBER", &s.destiny, &lv), Some(4));
    assert_eq!(data.refine_max("FIBER", &[], &[]), None);
}

/// The first swing's HarvestFinished comes before the fame update that tells who we are.
#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn first_harvest_counts_once_the_player_is_known() {
    use albioncore::photon::{Kind, Message, Value};
    use std::collections::HashMap;
    let mut s = albioncore::Session::default();
    let harvest = |actor: i64| Message { kind: Kind::Event, code: Some(61), params: HashMap::from([(0, Value::Int(actor)), (4, Value::Int(1055)), (5, Value::Int(3))]) };
    s.apply(1.0, &harvest(7));
    s.apply(1.5, &harvest(9)); // someone else
    s.apply(2.0, &Message { kind: Kind::Event, code: Some(82), params: HashMap::from([(0, Value::Int(7)), (2, Value::Int(100_000))]) });
    assert_eq!(s.gathered.get(&1055), Some(&3));
}

/// 2026-11-26: T4 fiber refining 2,565 of 3,713 fame (event 153), T4 gathering in progress too.
#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn destiny_progress_gives_the_next_unlocks() {
    use albioncore::{gamedata::GameData, pcap, Decoder, Session};
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let data = GameData::load(&dir.join("data")).unwrap();
    let bytes = std::fs::read(dir.join("tests/fixtures/spike-2026-11-26.pcap")).unwrap();
    let (mut dec, mut s) = (Decoder::new(), Session::default());
    for r in pcap::records(&bytes).unwrap() {
        let Some(d) = pcap::frame(r.skip, r.ts, &r.frame, 5056) else { continue };
        for m in dec.feed(d.server, d.payload) {
            s.apply(d.ts, &m);
        }
    }
    let u = data.next_unlocks("FIBER", &s.destiny, &s.destiny_levels, &s.destiny_progress);
    let refine = u.iter().find(|x| x.kind == "refine").unwrap();
    assert_eq!((refine.tier, refine.fame, refine.needed), (4, 2565.0, 3713.0));
    assert!(u.iter().any(|x| x.kind == "gather" && x.tier == 4));
}

/// Focus spent on the island counts as watering, elsewhere as refining.
#[test]
#[ignore = "needs a game capture in tests/fixtures/ (not shipped: it holds other players' names)"]
fn focus_spent_splits_island_and_elsewhere() {
    use albioncore::photon::{Kind, Message, Value};
    use std::collections::HashMap;
    let mut s = albioncore::Session::default();
    s.apply(1.0, &Message { kind: Kind::Event, code: Some(81), params: HashMap::from([(0, Value::Int(7)), (1, Value::Int(10_000))]) });
    let focus = |d: f64, left: f64| Message { kind: Kind::Event, code: Some(10), params: HashMap::from([(0, Value::Int(7)), (2, Value::Float(d)), (3, Value::Float(left))]) };
    s.apply(2.0, &focus(-500.0, 9_500.0));
    s.zone = Some("@ISLAND@abc".into());
    s.apply(3.0, &focus(-250.0, 9_250.0));
    s.apply(4.0, &focus(100.0, 9_350.0)); // regeneration is not spending
    assert_eq!(s.focus_spent, vec![(2.0, false, 500.0), (3.0, true, 250.0)]);
}
