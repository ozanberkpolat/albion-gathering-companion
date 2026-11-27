//! Root half of the app, kept as small as possible: opens a libpcap capture of
//! `udp port 5056` on the interface of the default route and streams the frames, untouched,
//! as a classic pcap stream to ONE unix socket owned by `--user` (0600). Any process running
//! as that user can read it. It parses nothing but the route command's output; decoding
//! happens in albion-agent as the user.
//!
//! Installed by scripts/install-capture.sh as a LaunchDaemon from a root-owned path.
//! albion-capture --user <name> [--socket /var/run/albion-capture.sock]

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("albion-capture runs on macOS only");
    std::process::exit(2);
}

#[cfg(target_os = "macos")]
fn main() {
    use albioncore::capture::{stream_header, stream_record, Capture, Next, FILTER};
    use std::io::Write;
    use std::os::unix::net::UnixListener;
    use std::time::{Duration, Instant};

    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let user = arg("--user").expect("--user NAME");
    let path = arg("--socket").unwrap_or_else(|| "/var/run/albion-capture.sock".into());
    let uid = uid_of(&user);
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).unwrap_or_else(|e| panic!("bind {path}: {e}"));
    std::os::unix::fs::chown(&path, Some(uid), None).expect("chown socket");
    std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o600)).expect("chmod socket");
    eprintln!("albion-capture: serving {path} to {user}");

    for client in listener.incoming() {
        let Ok(mut client) = client else { continue };
        let Some(iface) = default_iface() else {
            eprintln!("no default route; dropping client");
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };
        let mut cap = match Capture::open_live(&iface) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("pcap on {iface}: {e}");
                std::thread::sleep(Duration::from_secs(5));
                continue;
            }
        };
        eprintln!("capturing {FILTER} on {iface} (link {})", cap.link());
        if client.write_all(&stream_header(cap.link())).is_err() {
            continue;
        }
        let mut checked = Instant::now();
        loop {
            match cap.next() {
                Ok(Next::Packet(p)) => {
                    if client.write_all(&stream_record(&p)).is_err() {
                        break; // agent went away; wait for the next one
                    }
                }
                Ok(Next::Timeout) => {}
                Ok(Next::End) => break,
                Err(e) => {
                    eprintln!("pcap: {e}");
                    break;
                }
            }
            // Wi-Fi <-> Ethernet: drop the client so it reconnects onto the new interface.
            if checked.elapsed() > Duration::from_secs(10) {
                checked = Instant::now();
                if default_iface().as_deref() != Some(iface.as_str()) {
                    eprintln!("default route moved off {iface}");
                    break;
                }
            }
        }
    }
}

/// Interface of the default route (en0 Wi-Fi, en5 Ethernet, ...), None when offline.
#[cfg(target_os = "macos")]
fn default_iface() -> Option<String> {
    let out = std::process::Command::new("/sbin/route").args(["-n", "get", "default"]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let iface = text.lines().find_map(|l| l.trim().strip_prefix("interface:"))?.trim().to_string();
    // only plain interface names reach pcap
    iface.chars().all(|c| c.is_ascii_alphanumeric()).then_some(iface)
}

#[cfg(target_os = "macos")]
fn uid_of(user: &str) -> u32 {
    let out = std::process::Command::new("/usr/bin/id").args(["-u", user]).output().expect("id -u");
    String::from_utf8_lossy(&out.stdout).trim().parse().unwrap_or_else(|_| panic!("no such user {user}"))
}
