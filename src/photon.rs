//! Photon (Protocol18) decoder for Albion's UDP 5056 traffic.
//! Ported from AFMDataClientCore `PhotonParser.cs` + `Protocol18Deserializer.cs`
//! (https://github.com/JPCodeCraft/AFMDataClientCore, custom licence: free use, no commercial use).

use crate::codes;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    Array(Vec<Value>),
    Map(Vec<(Value, Value)>),
    Custom(u8, Vec<u8>),
}

impl Value {
    pub fn int(&self) -> Option<i64> {
        match self {
            Value::Int(v) => Some(*v),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Request,
    Response,
    Event,
}

#[derive(Debug, Clone)]
pub struct Message {
    pub kind: Kind,
    /// Albion code: param 253 for operations, param 252 for events (Photon code 3 = Move).
    pub code: Option<i64>,
    pub params: HashMap<u8, Value>,
}

impl Message {
    pub fn int(&self, k: u8) -> Option<i64> {
        self.params.get(&k).and_then(Value::int)
    }
    pub fn str(&self, k: u8) -> Option<&str> {
        self.params.get(&k).and_then(Value::str)
    }
}

#[derive(Debug, Default, Clone)]
pub struct Stats {
    pub decoded: u64,
    pub encrypted: u64,
    pub duplicates: u64,
    /// Photon's own connection / key exchange messages (types 0, 1, 6, 7): not game data.
    pub internal: u64,
    pub errors: u64,
    pub malformed: u64,
    /// Datagrams on the port that are not Photon at all (seen at every connect, header e9712dd5).
    pub not_photon: u64,
}

type Err = &'static str;

struct Reader<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Reader<'a> {
    fn byte(&mut self) -> Result<u8, Err> {
        let v = *self.b.get(self.p).ok_or("eof")?;
        self.p += 1;
        Ok(v)
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], Err> {
        let end = self.p.checked_add(n).filter(|e| *e <= self.b.len()).ok_or("eof")?;
        let s = &self.b[self.p..end];
        self.p = end;
        Ok(s)
    }
    fn u16(&mut self) -> Result<u16, Err> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    fn var(&mut self) -> Result<u64, Err> {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let c = self.byte()?;
            v |= ((c & 0x7f) as u64) << shift;
            if c & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
            if shift > 63 {
                return Err("varint");
            }
        }
    }
    fn zigzag(&mut self) -> Result<i64, Err> {
        let v = self.var()?;
        Ok((v >> 1) as i64 ^ -((v & 1) as i64))
    }
    fn count(&mut self) -> Result<usize, Err> {
        let n = self.var()? as usize;
        // Bool arrays pack 8 per byte, so the buffer bounds a count only loosely.
        if n > (self.b.len() - self.p.min(self.b.len())) * 8 + 8 {
            return Err("count");
        }
        Ok(n)
    }
    fn string(&mut self) -> Result<String, Err> {
        let n = self.count()?;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }
    fn f32(&mut self) -> Result<f64, Err> {
        let s = self.take(4)?;
        Ok(f32::from_le_bytes([s[0], s[1], s[2], s[3]]) as f64)
    }
    fn f64(&mut self) -> Result<f64, Err> {
        let s = self.take(8)?;
        Ok(f64::from_le_bytes(s.try_into().unwrap()))
    }

    fn value(&mut self) -> Result<Value, Err> {
        let t = self.byte()?;
        self.typed(t)
    }

    fn typed(&mut self, t: u8) -> Result<Value, Err> {
        use Value::*;
        Ok(match t {
            0x80..=228 => {
                let n = self.count()?;
                Custom(t - 0x80, self.take(n)?.to_vec())
            }
            0 | 8 => Null,
            2 => Bool(self.byte()? != 0),
            3 | 11 | 15 => Int(self.byte()? as i64),
            12 | 16 => Int(-(self.byte()? as i64)),
            4 => Int(self.u16()? as i16 as i64),
            13 | 17 => Int(self.u16()? as i64),
            14 | 18 => Int(-(self.u16()? as i64)),
            9 | 10 => Int(self.zigzag()?),
            5 => Float(self.f32()?),
            6 => Float(self.f64()?),
            7 => Str(self.string()?),
            19 => {
                let ct = self.byte()?;
                let n = self.count()?;
                Custom(ct, self.take(n)?.to_vec())
            }
            20 => {
                let (kt, vt) = (self.byte()?, self.byte()?);
                if vt == 20 || vt == 0x40 {
                    return Err("nested dictionary type"); // not seen in Albion traffic so far
                }
                let n = self.count()?;
                let mut m = Vec::with_capacity(n);
                for _ in 0..n {
                    let k = if kt == 0 { self.value()? } else { self.typed(kt)? };
                    let v = if vt == 0 { self.value()? } else { self.typed(vt)? };
                    m.push((k, v));
                }
                Map(m)
            }
            21 => {
                let n = self.count()?;
                let mut m = Vec::with_capacity(n);
                for _ in 0..n {
                    m.push((self.value()?, self.value()?));
                }
                Map(m)
            }
            23 | 0x40 => {
                let n = self.count()?;
                Array((0..n).map(|_| self.value()).collect::<Result<_, _>>()?)
            }
            27 => Bool(false),
            28 => Bool(true),
            29 | 30 | 31 | 34 => Int(0),
            32 | 33 => Float(0.0),
            66 => {
                let n = self.count()?;
                let bits = self.take(n.div_ceil(8))?;
                Array((0..n).map(|i| Bool(bits[i / 8] >> (i % 8) & 1 == 1)).collect())
            }
            67 => {
                let n = self.count()?;
                Bytes(self.take(n)?.to_vec())
            }
            68 => {
                let n = self.count()?;
                Array((0..n).map(|_| self.u16().map(|v| Int(v as i16 as i64))).collect::<Result<_, _>>()?)
            }
            69 => {
                let n = self.count()?;
                Array((0..n).map(|_| self.f32().map(Float)).collect::<Result<_, _>>()?)
            }
            70 => {
                let n = self.count()?;
                Array((0..n).map(|_| self.f64().map(Float)).collect::<Result<_, _>>()?)
            }
            71 => {
                let n = self.count()?;
                Array((0..n).map(|_| self.string().map(Str)).collect::<Result<_, _>>()?)
            }
            73 | 74 => {
                let n = self.count()?;
                Array((0..n).map(|_| self.zigzag().map(Int)).collect::<Result<_, _>>()?)
            }
            83 => {
                let n = self.count()?;
                let ct = self.byte()?;
                let mut a = Vec::with_capacity(n);
                for _ in 0..n {
                    let len = self.count()?;
                    a.push(Custom(ct, self.take(len)?.to_vec()));
                }
                Array(a)
            }
            85 => {
                let n = self.count()?;
                Array((0..n).map(|_| self.typed(21)).collect::<Result<_, _>>()?)
            }
            _ => return Err("unknown type"),
        })
    }

    fn params(&mut self) -> Result<HashMap<u8, Value>, Err> {
        let n = self.byte()?;
        let mut m = HashMap::with_capacity(n as usize);
        for _ in 0..n {
            let k = self.byte()?;
            m.insert(k, self.value()?);
        }
        Ok(m)
    }
}

fn decode_message(msg_type: u8, body: &[u8]) -> Result<Message, Err> {
    let mut r = Reader { b: body, p: 0 };
    let (kind, params, code) = match msg_type {
        2 => {
            r.byte()?;
            let p = r.params()?;
            let c = p.get(&253).and_then(Value::int);
            (Kind::Request, p, c)
        }
        3 => {
            r.byte()?;
            r.u16()?; // return code
            if r.p < r.b.len() {
                r.value()?; // debug message
            }
            let p = r.params()?;
            let c = p.get(&253).and_then(Value::int);
            (Kind::Response, p, c)
        }
        4 => {
            let photon_code = r.byte()?;
            let p = r.params()?;
            let c = if photon_code == 3 { Some(codes::EV_MOVE) } else { p.get(&252).and_then(Value::int) };
            (Kind::Event, p, c)
        }
        _ => return Err("message type"),
    };
    Ok(Message { kind, code, params })
}

struct Fragments {
    buf: Vec<u8>,
    got: HashSet<i32>,
    count: i32,
    /// feed() call number when the group started, for expiry.
    born: u64,
}

/// Incomplete fragment groups older than this many datagrams are dropped (a lost fragment
/// would otherwise keep its buffer for the whole session).
const FRAGMENT_TTL: u64 = 20_000;

/// Feeds UDP payloads, returns decoded messages. One decoder per capture.
#[derive(Default)]
pub struct Decoder {
    pub stats: Stats,
    fragments: HashMap<(u64, u8, i32), Fragments>,
    seen: HashSet<(u64, u8, i32)>,
    fed: u64,
}

impl Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    /// `stream` identifies the connection (e.g. server ip:port hashed), used for
    /// reliable-sequence dedup and fragment reassembly.
    pub fn feed(&mut self, stream: u64, payload: &[u8]) -> Vec<Message> {
        self.fed += 1;
        if self.fed % 1000 == 0 {
            let now = self.fed;
            self.fragments.retain(|_, f| now - f.born < FRAGMENT_TTL);
        }
        let mut out = Vec::new();
        let mut rest = payload;
        // A datagram can carry several Photon packets back to back.
        while rest.len() >= 12 {
            match self.packet(stream, rest, &mut out) {
                Some(used) if used > 0 && used < rest.len() => rest = &rest[used..],
                _ => break,
            }
        }
        out
    }

    /// Returns bytes consumed, or None when the packet is malformed or encrypted.
    fn packet(&mut self, stream: u64, pl: &[u8], out: &mut Vec<Message>) -> Option<usize> {
        let flags = pl[2];
        let count = pl[3];
        // Photon's challenge is fixed for one connection, so it separates reconnects
        // to the same server, whose sequence numbers start over.
        let stream = stream ^ (u32::from_be_bytes([pl[8], pl[9], pl[10], pl[11]]) as u64).rotate_left(17);
        if flags == 1 {
            self.stats.encrypted += 1;
            return None;
        }
        if flags != 0 && flags != 0xCC {
            self.stats.not_photon += 1;
            return None;
        }
        let mut o = if flags == 0xCC { 16 } else { 12 };
        for _ in 0..count {
            if o + 12 > pl.len() {
                self.stats.malformed += 1;
                return None;
            }
            let h = &pl[o..o + 12];
            let (ctype, channel) = (h[0], h[1]);
            let clen = i32::from_be_bytes([h[4], h[5], h[6], h[7]]);
            let seq = i32::from_be_bytes([h[8], h[9], h[10], h[11]]);
            if clen < 12 || o + clen as usize > pl.len() {
                self.stats.malformed += 1;
                return None;
            }
            let body = &pl[o + 12..o + clen as usize];
            o += clen as usize;
            match ctype {
                6 => {
                    // ponytail: unbounded until 1M entries, then cleared; per-connection windows if that ever matters.
                    if self.seen.len() > 1_000_000 {
                        self.seen.clear();
                    }
                    if !self.seen.insert((stream, channel, seq)) {
                        self.stats.duplicates += 1;
                        continue;
                    }
                    self.reliable(body, out);
                }
                7 if body.len() >= 4 => self.reliable(&body[4..], out),
                8 if body.len() >= 20 => self.fragment(stream, channel, body, out),
                _ => {}
            }
        }
        Some(o)
    }

    fn fragment(&mut self, stream: u64, channel: u8, body: &[u8], out: &mut Vec<Message>) {
        let rd = |i: usize| i32::from_be_bytes([body[i], body[i + 1], body[i + 2], body[i + 3]]);
        let (start, count, number, total, offset) = (rd(0), rd(4), rd(8), rd(12), rd(16));
        let data = &body[20..];
        if count <= 0 || total <= 0 || total > 16 << 20 || offset < 0 || (offset as usize + data.len()) > total as usize {
            self.stats.malformed += 1;
            return;
        }
        let key = (stream, channel, start);
        let born = self.fed;
        let f = self.fragments.entry(key).or_insert_with(|| Fragments { buf: vec![0; total as usize], got: HashSet::new(), count, born });
        // a later fragment must agree with the first one's total size
        if offset as usize + data.len() > f.buf.len() || count != f.count {
            self.stats.malformed += 1;
            return;
        }
        if !f.got.insert(number) {
            self.stats.duplicates += 1;
            return;
        }
        f.buf[offset as usize..offset as usize + data.len()].copy_from_slice(data);
        if f.got.len() as i32 == f.count {
            let f = self.fragments.remove(&key).unwrap();
            self.reliable(&f.buf, out);
        }
    }

    fn reliable(&mut self, b: &[u8], out: &mut Vec<Message>) {
        if b.len() < 2 {
            return;
        }
        let msg_type = b[1];
        if msg_type & 0x80 != 0 {
            self.stats.encrypted += 1; // 130/131/132 = encrypted request/response/event
            return;
        }
        if !(2..=4).contains(&msg_type) {
            self.stats.internal += 1;
            return;
        }
        match decode_message(msg_type, &b[2..]) {
            Ok(m) => {
                self.stats.decoded += 1;
                out.push(m);
            }
            Err(_) => self.stats.errors += 1,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zigzag_and_types() {
        // params: 1 entry, key 252, type Int2(13) = 61
        let body = [0u8, 1, 252, 13, 61, 0];
        let m = decode_message(4, &body).unwrap();
        assert_eq!(m.kind, Kind::Event);
        assert_eq!(m.code, Some(61));
        let mut r = Reader { b: &[0x03], p: 0 }; // zigzag 3 -> -2
        assert_eq!(r.zigzag().unwrap(), -2);
    }
}
