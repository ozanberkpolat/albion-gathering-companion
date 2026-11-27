//! libpcap binding for albion-capture (macOS only). Kept in the library so a test can drive
//! the same FFI through `open_offline` without root.

use std::ffi::{c_char, c_int, c_void, CStr, CString};

pub const FILTER: &str = "udp port 5056";
pub const SNAPLEN: c_int = 65535;

#[repr(C)]
struct BpfProgram {
    len: u32,
    insns: *mut c_void,
}

/// C `struct timeval` on macOS: 16 bytes (tv_usec is a 4-byte suseconds_t, then padding).
#[repr(C)]
struct Timeval {
    sec: i64,
    usec: i32,
}

#[repr(C)]
struct PktHdr {
    ts: Timeval,
    caplen: u32,
    len: u32,
}

const _: () = assert!(std::mem::offset_of!(PktHdr, caplen) == 16 && std::mem::size_of::<PktHdr>() == 24);

#[link(name = "pcap")]
extern "C" {
    fn pcap_create(dev: *const c_char, err: *mut c_char) -> *mut c_void;
    fn pcap_open_offline(path: *const c_char, err: *mut c_char) -> *mut c_void;
    fn pcap_set_snaplen(p: *mut c_void, n: c_int) -> c_int;
    fn pcap_set_immediate_mode(p: *mut c_void, on: c_int) -> c_int;
    fn pcap_set_timeout(p: *mut c_void, ms: c_int) -> c_int;
    fn pcap_activate(p: *mut c_void) -> c_int;
    fn pcap_compile(p: *mut c_void, prog: *mut BpfProgram, s: *const c_char, opt: c_int, mask: u32) -> c_int;
    fn pcap_setfilter(p: *mut c_void, prog: *mut BpfProgram) -> c_int;
    fn pcap_freecode(prog: *mut BpfProgram);
    fn pcap_next_ex(p: *mut c_void, hdr: *mut *mut PktHdr, data: *mut *const u8) -> c_int;
    fn pcap_datalink(p: *mut c_void) -> c_int;
    fn pcap_geterr(p: *mut c_void) -> *const c_char;
    fn pcap_close(p: *mut c_void);
}

pub struct Capture(*mut c_void);

pub struct Packet<'a> {
    pub sec: u32,
    pub usec: u32,
    pub len: u32,
    pub data: &'a [u8],
}

pub enum Next<'a> {
    Packet(Packet<'a>),
    Timeout,
    End,
}

impl Drop for Capture {
    fn drop(&mut self) {
        unsafe { pcap_close(self.0) }
    }
}

fn cstr(p: *const c_char) -> String {
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

impl Capture {
    pub fn open_live(iface: &str) -> Result<Capture, String> {
        let dev = CString::new(iface).map_err(|e| e.to_string())?;
        let mut ebuf = [0 as c_char; 256];
        let p = unsafe { pcap_create(dev.as_ptr(), ebuf.as_mut_ptr()) };
        if p.is_null() {
            return Err(cstr(ebuf.as_ptr()));
        }
        let cap = Capture(p);
        unsafe {
            pcap_set_snaplen(p, SNAPLEN);
            pcap_set_immediate_mode(p, 1); // no BPF buffering: the overlay must not lag
            pcap_set_timeout(p, 200);
            if pcap_activate(p) < 0 {
                return Err(cap.error());
            }
        }
        cap.filter()?;
        Ok(cap)
    }

    pub fn open_offline(path: &str) -> Result<Capture, String> {
        let f = CString::new(path).map_err(|e| e.to_string())?;
        let mut ebuf = [0 as c_char; 256];
        let p = unsafe { pcap_open_offline(f.as_ptr(), ebuf.as_mut_ptr()) };
        if p.is_null() {
            return Err(cstr(ebuf.as_ptr()));
        }
        let cap = Capture(p);
        cap.filter()?;
        Ok(cap)
    }

    fn filter(&self) -> Result<(), String> {
        let f = CString::new(FILTER).unwrap();
        let mut prog = BpfProgram { len: 0, insns: std::ptr::null_mut() };
        unsafe {
            if pcap_compile(self.0, &mut prog, f.as_ptr(), 1, 0xffff_ffff) < 0 {
                return Err(self.error());
            }
            let set = pcap_setfilter(self.0, &mut prog);
            pcap_freecode(&mut prog);
            if set < 0 {
                return Err(self.error());
            }
        }
        Ok(())
    }

    pub fn error(&self) -> String {
        cstr(unsafe { pcap_geterr(self.0) })
    }

    pub fn link(&self) -> u32 {
        unsafe { pcap_datalink(self.0) as u32 }
    }

    pub fn next(&mut self) -> Result<Next<'_>, String> {
        let mut hdr: *mut PktHdr = std::ptr::null_mut();
        let mut data: *const u8 = std::ptr::null();
        match unsafe { pcap_next_ex(self.0, &mut hdr, &mut data) } {
            1 => {
                let h = unsafe { &*hdr };
                Ok(Next::Packet(Packet {
                    sec: h.ts.sec as u32,
                    usec: h.ts.usec as u32,
                    len: h.len,
                    data: unsafe { std::slice::from_raw_parts(data, h.caplen as usize) },
                }))
            }
            0 => Ok(Next::Timeout),
            -2 => Ok(Next::End),
            _ => Err(self.error()),
        }
    }
}

/// Classic pcap global header (little endian, microseconds) for a stream of this link type.
pub fn stream_header(link: u32) -> Vec<u8> {
    let mut h = Vec::with_capacity(24);
    h.extend_from_slice(&0xa1b2c3d4u32.to_le_bytes());
    h.extend_from_slice(&2u16.to_le_bytes());
    h.extend_from_slice(&4u16.to_le_bytes());
    h.extend_from_slice(&[0; 8]);
    h.extend_from_slice(&(SNAPLEN as u32).to_le_bytes());
    h.extend_from_slice(&link.to_le_bytes());
    h
}

/// One pcap record for the stream.
pub fn stream_record(p: &Packet) -> Vec<u8> {
    let mut r = Vec::with_capacity(16 + p.data.len());
    r.extend_from_slice(&p.sec.to_le_bytes());
    r.extend_from_slice(&p.usec.to_le_bytes());
    r.extend_from_slice(&(p.data.len() as u32).to_le_bytes());
    r.extend_from_slice(&p.len.to_le_bytes());
    r.extend_from_slice(p.data);
    r
}
