//! Prints every CraftingFocusUpdate event (code 10) in a capture: cargo run --example focus_scan -- x.pcap
use albioncore::{pcap, Decoder};
fn main() {
    let path = std::env::args().nth(1).expect("usage: focus_scan <capture.pcap>");
    let bytes = std::fs::read(&path).unwrap();
    let mut dec = Decoder::new();
    for r in pcap::records(&bytes).expect("pcap") {
        let Some(d) = pcap::frame(r.skip, r.ts, &r.frame, 5056) else { continue };
        for m in dec.feed(d.server, d.payload) {
            if m.code == std::env::args().nth(2).and_then(|c| c.parse().ok()).or(Some(10)) && format!("{:?}", m.kind).contains("Event") {
                let mut p: Vec<_> = m.params.iter().collect();
                p.sort_by_key(|x| *x.0);
                println!("{:.0} {:?}", d.ts, p);
            }
        }
    }
}
