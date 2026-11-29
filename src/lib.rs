//! Albion Online companion core: Photon decoding, session tracking, game data.
//! Bytes in (UDP payloads), events and session state out. Capture lives outside the core.

#[cfg(target_os = "macos")]
pub mod capture;
pub mod codes;
pub mod farm;
pub mod gamedata;
pub mod journal;
pub mod market;
pub mod pcap;
pub mod photon;
pub mod premium;
pub mod prices;
pub mod profile;
pub mod profit;
pub mod session;
pub mod trade;
pub mod travel;

pub use photon::{Decoder, Kind, Message, Value};
pub use session::Session;
