//! Classic pcap format (what `tcpdump -w` writes, and what albion-capture streams), IPv4 + UDP only.

pub struct Datagram<'a> {
    pub ts: f64,
    /// Server side of the conversation (ip:port) plus direction bit, stable for one connection.
    pub server: u64,
    pub to_server: bool,
    pub payload: &'a [u8],
}

/// Link-layer header length for the link types we accept.
pub fn link_skip(link: u32) -> Option<usize> {
    match link {
        1 => Some(14),   // Ethernet (macOS Wi-Fi reports this too)
        0 => Some(4),    // BSD loopback
        113 => Some(16), // Linux cooked
        101 => Some(0),  // raw IP
        _ => None,
    }
}

/// One captured frame -> the UDP datagram to/from `server_port`, if it is one.
pub fn frame(skip: usize, ts: f64, pkt: &[u8], server_port: u16) -> Option<Datagram<'_>> {
    let ip = pkt.get(skip..)?;
    if ip.len() < 20 || ip[0] >> 4 != 4 || ip[9] != 17 {
        return None;
    }
    let udp = ip.get((ip[0] & 15) as usize * 4..)?;
    if udp.len() < 8 {
        return None;
    }
    let sport = u16::from_be_bytes([udp[0], udp[1]]);
    let dport = u16::from_be_bytes([udp[2], udp[3]]);
    let to_server = dport == server_port;
    if !to_server && sport != server_port {
        return None;
    }
    let (sip, sp) = if to_server { (&ip[16..20], dport) } else { (&ip[12..16], sport) };
    let server = (u32::from_be_bytes([sip[0], sip[1], sip[2], sip[3]]) as u64) << 16 | sp as u64;
    Some(Datagram { ts, server: server | (to_server as u64) << 63, to_server, payload: &udp[8..] })
}

/// Classic pcap file header (little endian, microseconds) for frames with `skip` link bytes.
pub fn file_header(skip: usize) -> Vec<u8> {
    let link: u32 = match skip { 4 => 0, 16 => 113, 0 => 101, _ => 1 };
    let mut h = Vec::with_capacity(24);
    for v in [0xa1b2c3d4u32] { h.extend_from_slice(&v.to_le_bytes()); }
    h.extend_from_slice(&2u16.to_le_bytes());
    h.extend_from_slice(&4u16.to_le_bytes());
    for v in [0u32, 0, 65535, link] { h.extend_from_slice(&v.to_le_bytes()); }
    h
}

/// One classic pcap record.
pub fn record_bytes(ts: f64, frame: &[u8]) -> Vec<u8> {
    let mut rec = Vec::with_capacity(16 + frame.len());
    rec.extend_from_slice(&(ts.trunc() as u32).to_le_bytes());
    rec.extend_from_slice(&((ts.fract() * 1e6) as u32).to_le_bytes());
    rec.extend_from_slice(&(frame.len() as u32).to_le_bytes());
    rec.extend_from_slice(&(frame.len() as u32).to_le_bytes());
    rec.extend_from_slice(frame);
    rec
}

/// Incremental classic-pcap reader: feed bytes as they arrive, take whole records out.
#[derive(Default)]
pub struct Stream {
    buf: Vec<u8>,
    pos: usize,
    header: Option<(bool, bool, usize)>, // little endian, nanosecond stamps, link skip
}

pub struct Record {
    pub ts: f64,
    pub skip: usize,
    pub frame: Vec<u8>,
}

impl Stream {
    pub fn push(&mut self, bytes: &[u8]) {
        if self.pos > 0 && self.pos * 2 > self.buf.len() {
            self.buf.drain(..self.pos);
            self.pos = 0;
        }
        self.buf.extend_from_slice(bytes);
    }

    /// Next whole record, Ok(None) when more bytes are needed.
    pub fn next(&mut self) -> Result<Option<Record>, String> {
        let b = &self.buf[self.pos..];
        if self.header.is_none() {
            if b.len() < 24 {
                return Ok(None);
            }
            let (le, nanos) = match &b[..4] {
                [0xd4, 0xc3, 0xb2, 0xa1] => (true, false),
                [0x4d, 0x3c, 0xb2, 0xa1] => (true, true),
                [0xa1, 0xb2, 0xc3, 0xd4] => (false, false),
                [0xa1, 0xb2, 0x3c, 0x4d] => (false, true),
                _ => return Err("not a classic pcap stream (pcapng is not supported)".into()),
            };
            let link = u32at(b, 20, le);
            let skip = link_skip(link).ok_or(format!("unsupported link type {link}"))?;
            self.header = Some((le, nanos, skip));
            self.pos += 24;
            return self.next();
        }
        let (le, nanos, skip) = self.header.unwrap();
        if b.len() < 16 {
            return Ok(None);
        }
        let incl = u32at(b, 8, le) as usize;
        if incl > 1 << 20 {
            return Err(format!("record of {incl} bytes"));
        }
        if b.len() < 16 + incl {
            return Ok(None);
        }
        let ts = u32at(b, 0, le) as f64 + u32at(b, 4, le) as f64 / if nanos { 1e9 } else { 1e6 };
        let frame = b[16..16 + incl].to_vec();
        self.pos += 16 + incl;
        Ok(Some(Record { ts, skip, frame }))
    }
}

fn u32at(d: &[u8], i: usize, le: bool) -> u32 {
    let b = [d[i], d[i + 1], d[i + 2], d[i + 3]];
    if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }
}

/// Whole file at once (tests and the replay tool).
pub fn records(d: &[u8]) -> Result<Vec<Record>, String> {
    let mut s = Stream::default();
    s.push(d);
    let mut out = Vec::new();
    while let Some(r) = s.next()? {
        out.push(r);
    }
    Ok(out)
}
