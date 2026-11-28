//! Prints unlocked Destiny Board nodes with their level (event 150 params 2 + 3) for one resource:
//! cargo run --example destiny_levels -- x.pcap FIBER
use albioncore::{gamedata::GameData, pcap, photon::Value, Decoder};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let data = GameData::load(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data").as_path()).unwrap();
    let bytes = std::fs::read(&a[1]).unwrap();
    let mut dec = Decoder::new();
    for r in pcap::records(&bytes).unwrap() {
        let Some(d) = pcap::frame(r.skip, r.ts, &r.frame, 5056) else { continue };
        for m in dec.feed(d.server, d.payload) {
            if m.code != Some(150) { continue }
            let ids: Vec<i64> = match m.params.get(&2) { Some(Value::Array(v)) => v.iter().filter_map(Value::int).collect(), Some(Value::Bytes(b)) => b.iter().map(|x| *x as i64).collect(), _ => vec![] };
            let lv: Vec<i64> = match m.params.get(&3) { Some(Value::Bytes(b)) => b.iter().map(|x| *x as i64).collect(), Some(Value::Array(v)) => v.iter().filter_map(Value::int).collect(), _ => vec![] };
            for (i, id) in ids.iter().enumerate() {
                let n = data.destiny.get(*id as usize).map_or("?", |s| s.as_str());
                if n.contains(&a[2]) { println!("{n} level {:?}", lv.get(i)); }
            }
            return;
        }
    }
}
