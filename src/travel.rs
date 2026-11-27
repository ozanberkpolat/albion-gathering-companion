//! Travel Planner fees (teleport between royal cities, everything carried counts). Formula from
//! albionfreemarket.com "How Albion Online teleport costs are calculated" (updated 2026-11-03):
//! per item stack ceil(150 x kg x fasttravelfactor x quantity x G) x distance, summed over stacks.
//! fasttravelfactor comes from items.xml (data/trade.tsv). G is a server-wide multiplier that is
//! not published: 1.156 is the guide's example, the player sets the real one in Settings.
//! Walking is not costed (design choice, 2026-11-27): every leg is priced as a teleport.

use crate::gamedata::GameData;

pub const G_DEFAULT: f64 = 1.156;
/// The royal cities form a ring: neighbours are 1 apart, every other pair 2.
const RING: [&str; 5] = ["Thetford", "Fort Sterling", "Lymhurst", "Bridgewatch", "Martlock"];

pub fn distance(a: &str, b: &str) -> Option<u64> {
    let i = RING.iter().position(|c| *c == a)? as i64;
    let j = RING.iter().position(|c| *c == b)? as i64;
    Some(match (i - j).rem_euclid(5) {
        0 => 0,
        1 | 4 => 1,
        _ => 2,
    })
}

/// Silver to teleport `qty` of `id` from `a` to `b`. 0 for the same city or an item without
/// travel data; None when a city is not on the ring.
pub fn fee(data: &GameData, id: &str, qty: u64, a: &str, b: &str) -> Option<u64> {
    let d = distance(a, b)?;
    let Some(&(kg, factor)) = data.travel.get(id) else { return Some(0) };
    if d == 0 || qty == 0 {
        return Some(0);
    }
    Some((150.0 * kg * factor * qty as f64 * data.teleport_g).ceil() as u64 * d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guide_examples() {
        let mut d = GameData { teleport_g: 1.156, ..Default::default() };
        d.travel.insert("T4_ORE".into(), (0.51, 2.0));
        d.travel.insert("T6_ORE_LEVEL2@2".into(), (1.14, 32.0));
        // 10 T4 ore, distance 1: ceil(1768.68)
        assert_eq!(fee(&d, "T4_ORE", 10, "Thetford", "Martlock"), Some(1769));
        // 20 T6.2, distance 2
        assert_eq!(fee(&d, "T6_ORE_LEVEL2@2", 20, "Thetford", "Lymhurst"), Some(253_026));
        assert_eq!(fee(&d, "T4_ORE", 10, "Lymhurst", "Lymhurst"), Some(0));
        assert_eq!(fee(&d, "T4_ORE", 10, "Caerleon", "Lymhurst"), None);
        assert_eq!(distance("Martlock", "Thetford"), Some(1));
    }
}
