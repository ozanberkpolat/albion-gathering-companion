//! Prints the bank ledger (bag on entering a bank minus bag on leaving) from a state dir:
//! cargo run --example bank_dump -- ~/Library/Application\ Support/AlbionCompanion
use albioncore::{gamedata::GameData, session::bank_ledger, Session};
fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).expect("state dir"));
    let data = GameData::load(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data").as_path()).unwrap();
    let mut all: Vec<Session> = std::fs::read_to_string(dir.join("sessions.jsonl")).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    if let Ok(b) = std::fs::read(dir.join("session.json")) { if let Ok(s) = serde_json::from_slice(&b) { all.push(s) } }
    let refs: Vec<&Session> = all.iter().collect();
    for (i, n) in bank_ledger(&refs, &data) {
        if n > 0 { println!("{n}\t{}", data.items.get(&i).map_or("?", |x| x.id.as_str())); }
    }
}
