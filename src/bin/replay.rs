//! Replays a tcpdump capture and prints the session summary.
//! cargo run --bin replay -- tests/fixtures/spike-2026-11-26.pcap

use albioncore::{gamedata::GameData, pcap, Decoder, Session};
use std::path::Path;

fn main() {
    let path = std::env::args().nth(1).expect("usage: replay <capture.pcap>");
    let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let data = GameData::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("data").as_path()).expect("data/ files");
    let mut dec = Decoder::new();
    let mut s = Session::default();
    for r in pcap::records(&bytes).expect("pcap") {
        let Some(d) = pcap::frame(r.skip, r.ts, &r.frame, 5056) else { continue };
        for m in dec.feed(d.server, d.payload) {
            s.apply(d.ts, &m);
        }
    }
    println!("decoder: {:?}", dec.stats);
    println!("player: {}", s.player.as_deref().unwrap_or("?"));
    println!("duration: {:.1} min", s.hours() * 60.0);
    let zones: Vec<_> = s.zones.iter().map(|z| data.zone_name(z)).collect();
    println!("zones: {}", zones.join(" -> "));
    println!("fame: {:.0}", s.fame);
    if let Some(d) = s.silver_delta() {
        println!("silver change: {d:+.0}");
    }
    println!("looted silver: {:.0}", s.looted_silver);
    println!("gathered:");
    for (item, n) in &s.gathered {
        println!("  {n:>4}  {}", data.items.get(item).map_or("?", |i| i.id.as_str()));
    }
    println!("looted:");
    for (item, n) in &s.looted {
        println!("  {n:>4}  {}", data.items.get(item).map_or("?", |i| i.id.as_str()));
    }
}
