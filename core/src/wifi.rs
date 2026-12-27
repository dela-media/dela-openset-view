// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Lumix over Wi-Fi (cam.cgi). Written from publicly documented measurements on
//! DC-S5M2 (firmware 3.61) and DC-GH6 (3.01), see docs/PROTOCOL.md.
//
//! Safety rules that must never be relaxed. `safety.rs` enforces them for every single request:
//!  1. `recmode` only if the camera provably is NOT recording. Otherwise it freezes.
//!  2. Do not knock again after `err_user_refused`. Otherwise the camera locks up.
//!  3. After `err_busy` no further commands until somebody has looked at the camera.
//!  4. Pairing again ends a running recording, therefore never do it automatically.
use crate::camera::{now_ms, Camera, Cmd, Format, RecResult, Setting, Status};
use crate::http::{self, HttpError};
use crate::safety::{Blocked, WifiGuard};
use crate::{i18n, tr};
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Name shown on the camera. Keep it short, the length limit is not known.
const CLIENT: &str = "dela Monitor";
/// Shortest time between two attempts to switch to recording mode, from the end of the first.
const SWITCH_GAP: Duration = Duration::from_secs(10);
const KEEPALIVE: Duration = Duration::from_secs(3);

/// Where a camera listens.
#[derive(Clone, Debug, PartialEq)]
pub struct Endpoint {
    /// IPv4 address.
    pub ip: String,
    /// Port of `cam.cgi`.
    pub http: u16,
    /// Port of the UPnP description.
    pub upnp: u16,
}

impl Endpoint {
    /// "192.168.1.20", or "127.0.0.1:8080:60606" for the simulator.
    pub fn parse(s: &str) -> Option<Self> {
        let mut p = s.trim().split(':');
        let ip = p.next()?.to_string();
        ip.parse::<std::net::Ipv4Addr>().ok()?;
        let http = p.next().map_or(Some(80), |v| v.parse().ok())?;
        let upnp = p.next().map_or(Some(60606), |v| v.parse().ok())?;
        Some(Self { ip, http, upnp })
    }
}

/// What a camera says about itself in its UPnP description.
#[derive(Clone, Debug, PartialEq)]
pub struct Description {
    /// Id of the device, needed for pairing. Empty if the camera sends no description.
    pub udn: String,
    /// Name of the camera.
    pub name: String,
    /// Model number.
    pub model: String,
    /// Firmware version.
    pub firmware: String,
}

/// Content of the first `<name>` element. Enough for the flat XML of these cameras.
pub fn tag(name: &str, xml: &str) -> Option<String> {
    let a = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let b = xml[a..].find(&format!("</{name}>"))? + a;
    Some(xml[a..b].trim().to_string())
}

fn attr(name: &str, xml: &str) -> Option<String> {
    let rest = &xml[xml.find("<settingvalue")?..];
    let a = rest.find(&format!(" {name}=\""))? + name.len() + 3;
    let b = rest[a..].find('"')? + a;
    Some(rest[a..b].to_string())
}

/// Where a camera keeps its description if it is not in the usual place: address → path.
/// The GH5 puts an id of its own in front ("/B8D7AF…/Server0/ddd") and only tells it by multicast.
static PATHS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

fn remember_path(ip: &str, path: &str) {
    let mut p = PATHS.lock().unwrap();
    p.retain(|x| x.0 != ip);
    p.push((ip.into(), path.into()));
}

/// Fetches the description. Tries the path the camera announced, then the usual ones.
pub fn describe(ep: &Endpoint, timeout: Duration) -> Option<Description> {
    let own = PATHS.lock().unwrap().iter().find(|p| p.0 == ep.ip).map(|p| p.1.clone());
    for path in own.iter().map(String::as_str).chain(["/Lumix/Server0/ddd", "/Server0/ddd"]) {
        let Ok((200, xml)) = http::get(&ep.ip, ep.upnp, path, &[], timeout) else { continue };
        if !tag("manufacturer", &xml).unwrap_or_default().to_lowercase().contains("panasonic") {
            continue;
        }
        let udn = tag("UDN", &xml)?;
        return Some(Description {
            udn: udn.strip_prefix("uuid:").unwrap_or(&udn).to_string(),
            name: tag("friendlyName", &xml).unwrap_or_default(),
            model: tag("modelNumber", &xml).unwrap_or_default(),
            firmware: tag("pana:X_FirmVersion", &xml).unwrap_or_default(),
        });
    }
    None
}

/// For a camera without a readable description: every Lumix answers the status query with
/// `<camrply>`, even before pairing and even if the answer is an error.
fn identify(ep: &Endpoint, timeout: Duration) -> Option<Description> {
    match http::get(&ep.ip, ep.http, "/cam.cgi?mode=getstate", &[], timeout) {
        Ok((_, b)) if b.contains("<camrply>") => {
            Some(Description { udn: String::new(), name: format!("Lumix {}", ep.ip), model: "Lumix".into(), firmware: String::new() })
        }
        _ => None,
    }
}

/// Address, port and path of the description, if a Panasonic device has answered.
fn ssdp_reply(from: &str, text: &str) -> Option<(Endpoint, String)> {
    if !text.to_lowercase().contains("panasonic") {
        return None;
    }
    let url = text.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.trim().eq_ignore_ascii_case("location")))?.1.trim();
    let rest = url.strip_prefix("http://")?;
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (ip, port) = host.split_once(':').unwrap_or((host, "80"));
    // Only what the device says about itself.
    (ip == from).then_some(())?;
    Some((Endpoint { ip: ip.into(), http: 80, upnp: port.parse().ok()? }, format!("/{path}")))
}

/// Asks by multicast who is there. Not every body answers, and not every router lets it through.
fn ssdp(own: &[std::net::Ipv4Addr], wait: Duration) -> Vec<(Endpoint, String)> {
    let threads: Vec<_> = own
        .iter()
        .map(|&ip| {
            thread::spawn(move || {
                let mut hits: Vec<(Endpoint, String)> = Vec::new();
                let Ok(s) = UdpSocket::bind((ip, 0)) else { return hits };
                s.set_read_timeout(Some(Duration::from_millis(200))).ok();
                let end = Instant::now() + wait;
                let mut ask = Instant::now();
                let mut buf = [0u8; 2048];
                while Instant::now() < end {
                    if Instant::now() >= ask {
                        ask += Duration::from_secs(1);
                        for st in ["urn:schemas-upnp-org:device:MediaServer:1", "ssdp:all"] {
                            let q = format!("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: {st}\r\n\r\n");
                            s.send_to(q.as_bytes(), "239.255.255.250:1900").ok();
                        }
                    }
                    if let Ok((n, from)) = s.recv_from(&mut buf) {
                        if let Some(h) = ssdp_reply(&from.ip().to_string(), &String::from_utf8_lossy(&buf[..n])) {
                            if !hits.iter().any(|x| x.0.ip == h.0.ip) {
                                hits.push(h);
                            }
                        }
                    }
                }
                hits
            })
        })
        .collect();
    // Cable and radio in the same network both hear the answer.
    let mut all: Vec<_> = threads.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect();
    all.sort_by(|a, b| a.0.ip.cmp(&b.0.ip));
    all.dedup_by(|a, b| a.0.ip == b.0.ip);
    all
}

fn own_addresses() -> Vec<std::net::Ipv4Addr> {
    let mut own = Vec::new();
    for i in if_addrs::get_if_addrs().unwrap_or_default() {
        if let std::net::IpAddr::V4(ip) = i.ip() {
            if !ip.is_loopback() && !ip.is_link_local() && !own.contains(&ip) {
                own.push(ip);
            }
        }
    }
    own
}

/// Result of [`discover`].
#[derive(Default)]
pub struct Found {
    /// Cameras found, sorted by name.
    pub cameras: Vec<(Endpoint, Description)>,
    /// What the search has seen, for the log.
    pub notes: Vec<String>,
}

/// Looks for cameras in all own /24 networks: scan of the description port, status query on
/// port 80 and a multicast question. Needs neither internet nor working multicast.
/// Only reads. No pairing, no command.
pub fn discover() -> Found {
    let own = own_addresses();
    let mut hosts: Vec<std::net::Ipv4Addr> = own
        .iter()
        .flat_map(|ip| {
            let o = ip.octets();
            (1..255u8).map(move |l| [o[0], o[1], o[2], l].into())
        })
        .filter(|h| !own.contains(h))
        .collect();
    hosts.sort();
    hosts.dedup();
    let asked = {
        let own = own.clone();
        thread::spawn(move || ssdp(&own, Duration::from_secs(4)))
    };
    let next = Arc::new(Mutex::new(hosts.into_iter()));
    let out = Arc::new(Mutex::new((Found::default(), 0u32)));
    let workers: Vec<_> = (0..96)
        .map(|_| {
            let (next, out) = (next.clone(), out.clone());
            thread::spawn(move || loop {
                let Some(ip) = next.lock().unwrap().next() else { break };
                let ep = Endpoint { ip: ip.to_string(), http: 80, upnp: 60606 };
                // A camera that saves power on the radio can take more than a second for the first answer.
                let open = |port: u16, ms: u64| std::net::TcpStream::connect_timeout(&(ip, port).into(), Duration::from_millis(ms));
                let upnp = open(ep.upnp, 1500);
                let there = upnp.is_ok() || matches!(&upnp, Err(e) if e.kind() == std::io::ErrorKind::ConnectionRefused);
                let upnp = upnp.is_ok();
                let mut d = if upnp { describe(&ep, Duration::from_secs(3)) } else { None };
                let mut web = false;
                if d.is_none() {
                    web = open(ep.http, 700).is_ok();
                    if web {
                        d = identify(&ep, Duration::from_secs(3));
                    }
                }
                let mut o = out.lock().unwrap();
                o.1 += u32::from(there || web);
                if let Some(d) = d {
                    if d.udn.is_empty() {
                        o.0.notes.push(tr!("{ip}: answers like a Lumix, but without a description", ip = ip));
                    }
                    o.0.cameras.push((ep, d));
                } else if upnp {
                    o.0.notes.push(tr!("{ip}: port 60606 is open, but it is not a Lumix", ip = ip));
                }
            })
        })
        .collect();
    for w in workers {
        w.join().ok();
    }
    let (mut found, seen) = std::mem::take(&mut *out.lock().unwrap());
    for (ep, path) in asked.join().unwrap_or_default() {
        remember_path(&ep.ip, &path);
        found.notes.push(tr!("{ip}: Panasonic device, description at port {port}{path}", ip = ep.ip, port = ep.upnp, path = path));
        let known = found.cameras.iter().position(|c| c.0.ip == ep.ip);
        if known.is_none_or(|i| found.cameras[i].1.udn.is_empty()) {
            if let Some(d) = describe(&ep, Duration::from_secs(3)) {
                known.map(|i| found.cameras.remove(i));
                found.cameras.push((ep, d));
            }
        }
    }
    // The answer to the multicast can get lost; for a camera without a name ask once more.
    if found.cameras.iter().any(|c| c.1.udn.is_empty()) {
        for (ep, path) in ssdp(&own, Duration::from_secs(3)) {
            remember_path(&ep.ip, &path);
            if let Some(c) = found.cameras.iter_mut().find(|c| c.0.ip == ep.ip && c.1.udn.is_empty()) {
                if let Some(d) = describe(&ep, Duration::from_secs(3)) {
                    *c = (ep, d);
                }
            }
        }
    }
    found.cameras.sort_by(|a, b| a.1.name.cmp(&b.1.name));
    let mut nets: Vec<_> = own.iter().map(|i| format!("{}.{}.{}.x", i.octets()[0], i.octets()[1], i.octets()[2])).collect();
    nets.sort();
    nets.dedup();
    let nets = nets.join(", ");
    found.notes.push(tr!("Search in {nets}: {devices} devices answer, {cameras} of them Lumix", nets = nets, devices = seen, cameras = found.cameras.len()));
    found
}

#[derive(Debug, PartialEq)]
enum Fail {
    /// No answer. No reason to give up the session.
    Silent(String),
    Busy,
    Refused(String),
}

struct Client {
    ep: Endpoint,
    session: Option<String>,
    guard: Mutex<WifiGuard>,
    /// Last answer to the status query, shortened, for the log.
    last_state: Mutex<String>,
}

impl Client {
    /// The only way to the camera. `safety.rs` decides whether a request may be sent.
    fn cgi(&self, query: &str, timeout: Duration) -> Result<String, Fail> {
        self.guard.lock().unwrap().check(query, Instant::now()).map_err(|b| match b {
            Blocked::Busy => Fail::Busy,
            Blocked::Dangerous => Fail::Refused(tr!("blocked to protect the camera")),
        })?;
        let h: Vec<(&str, &str)> = self.session.iter().map(|s| ("X-SESSION_ID", s.as_str())).collect();
        match http::get(&self.ep.ip, self.ep.http, &format!("/cam.cgi?{query}"), &h, timeout) {
            Ok((_, b)) => {
                self.guard.lock().unwrap().seen(query, &b, Instant::now());
                Ok(b)
            }
            Err(HttpError::Unreachable(m)) | Err(HttpError::Malformed(m)) => {
                self.guard.lock().unwrap().seen(query, "", Instant::now());
                Err(Fail::Silent(m))
            }
        }
    }

    /// A command with `<result>ok</result>` as the only good answer.
    /// The GH6 needs more than 6 s for this at times, and answers only when it is done.
    fn record_mode(&self) -> Result<String, Fail> {
        self.cmd_within("mode=camcmd&value=recmode", Duration::from_secs(15))
    }

    fn cmd(&self, query: &str) -> Result<String, Fail> {
        self.cmd_within(query, Duration::from_secs(6))
    }

    fn cmd_within(&self, query: &str, timeout: Duration) -> Result<String, Fail> {
        let body = self.cgi(query, timeout)?;
        match tag("result", &body).as_deref() {
            Some("ok") => Ok(body),
            Some("err_busy") => Err(Fail::Busy),
            Some(r) => Err(Fail::Refused(r.to_string())),
            None if body.trim_start().starts_with("ok") => Ok(body),
            None => Err(Fail::Refused(body.chars().take(60).collect())),
        }
    }

    fn state(&self) -> Result<CamState, Fail> {
        let b = self.cgi("mode=getstate", Duration::from_secs(4))?;
        *self.last_state.lock().unwrap() =
            b.split_once("<state>").map_or(b.as_str(), |x| x.1).split_whitespace().collect::<String>().chars().take(260).collect();
        match tag("result", &b).as_deref() {
            Some("ok") => Ok(CamState::parse(&b)),
            Some("err_busy") => Err(Fail::Busy),
            r => Err(Fail::Refused(r.unwrap_or("unreadable answer").into())),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct CamState {
    rec: bool,
    play: bool,
    record_mode: bool,
    battery: String,
    remain_s: Option<u64>,
    card: Option<String>,
}

impl CamState {
    fn parse(b: &str) -> Self {
        let mode = tag("cammode", b).unwrap_or_default();
        let card = tag("sdcardstatus", b).filter(|c| c != "write_enable" && tag("sd2_cardstatus", b).as_deref() != Some("write_enable"));
        Self {
            rec: tag("rec", b).as_deref() == Some("on"),
            play: mode == "play",
            record_mode: mode == "rec",
            // The GH6 says "-1/5" at times: unknown.
            battery: tag("batt", b).filter(|v| !v.starts_with('-')).unwrap_or_default(),
            remain_s: tag("video_remaincapacity", b).and_then(|v| v.parse().ok()),
            card,
        }
    }
}

fn hex(b: impl IntoIterator<Item = u8>) -> String {
    b.into_iter().map(|x| format!("{x:02x}")).collect()
}

/// Request for encrypted pairing: id of the camera and our name, both in hex, the name in UTF-16.
pub fn pairing_query(udn: &str, client: &str) -> String {
    format!("mode=accctrl&type=req_acc_e&value={}&value2={}", hex(udn.bytes()), hex(client.encode_utf16().flat_map(|u| u.to_le_bytes())))
}

fn is_session(s: &str) -> bool {
    s.len() >= 8 && s.chars().all(|c| c.is_ascii_hexdigit())
}

fn nap(cam: &Camera, d: Duration) -> bool {
    let end = Instant::now() + d;
    while Instant::now() < end {
        if cam.stopping() {
            return false;
        }
        thread::sleep(Duration::from_millis(50).min(end.saturating_duration_since(Instant::now())));
    }
    !cam.stopping()
}

fn pair(cam: &Camera, c: &mut Client, d: &Description) -> Result<(), String> {
    let first = c.cgi("mode=accctrl&type=req_acc_g", Duration::from_secs(5)).map_err(|_| tr!("The camera does not answer"))?;
    let legacy = tag("result", &first).as_deref() == Some("err_param");
    if !legacy && d.udn.is_empty() {
        return Err(tr!("The camera does not send its description. Please switch it off and on and start \"Remote Shooting\" again."));
    }
    let query = if legacy {
        // Older bodies (e.g. GH5): own id in plain text, no session number.
        "mode=accctrl&type=req_acc&value=4d454930-0100-1000-8000-de1a0de1a001&value2=dela-Monitor".to_string()
    } else {
        pairing_query(&d.udn, CLIENT)
    };
    let deadline = Instant::now() + Duration::from_secs(240);
    let mut rearms = 0;
    while Instant::now() < deadline {
        if cam.stopping() {
            return Err(tr!("Cancelled"));
        }
        // Three seconds apart: asking faster keeps the GH6 stuck in an intermediate state.
        let Ok(body) = c.cgi(&query, Duration::from_secs(8)) else {
            nap(cam, Duration::from_secs(3));
            continue;
        };
        let csv = body.trim();
        let mut parts = csv.split(',').map(str::trim);
        match parts.next().unwrap_or("") {
            "ok" if legacy => return Ok(()),
            _ if legacy && tag("result", csv).as_deref() == Some("ok") => return Ok(()),
            "ok" => {
                let id = parts.next_back().unwrap_or("");
                if is_session(id) {
                    c.session = Some(id.to_string());
                    return Ok(());
                }
            }
            "err_user_refused" => {
                return Err(tr!(
                    "The camera refused. On the camera: Wi-Fi Function → New Connection → Remote Shooting → DISP → Via Network. Then reconnect here."
                ));
            }
            "ok_under_research" => cam.set_status(Status::Connecting, tr!("Please confirm the connection on the camera")),
            s if s.contains("err_critical") || s == "err_others_requesting" => {
                rearms += 1;
                if rearms > 3 {
                    return Err(tr!("The camera accepts no connection. Please restart \"Remote Shooting → Via Network\" there."));
                }
                c.cgi("mode=accctrl&type=req_acc_g", Duration::from_secs(5)).ok();
            }
            _ => cam.set_status(Status::Connecting, tr!("The camera is checking the request")),
        }
        if !nap(cam, Duration::from_secs(3)) {
            return Err(tr!("Cancelled"));
        }
    }
    Err(tr!("The connection was not confirmed on the camera"))
}

fn asleep() -> String {
    tr!("The camera does not leave playback, perhaps it is asleep. Press the shutter button halfway, or switch it off and on and start \"Remote Shooting\" again.")
}

/// Waits until the camera is stable in recording mode. Right after pairing it
/// jumps to playback on its own; a `recmode` that comes too early is lost.
///
/// The change can take longer than ten seconds. A second `recmode` into a running change gets
/// `err_busy` (GH6, firmware 3.01), so there is plenty of time between two attempts,
/// and after `err_busy` we only watch whether the camera finishes the change by itself.
///
/// If `recmode` ends with `err_critical` and the camera stays in playback, every further command
/// gets `err_busy` (GH6 and S5IIX, 27 Dec 2026, probably asleep). Then only a person at the camera helps.
fn settle(cam: &Camera, c: &Client) -> Result<(), String> {
    let start = Instant::now();
    let note = |t: String| cam.notes.lock().unwrap().push(format!("Wi-Fi {:.1} s: {t}", start.elapsed().as_secs_f32()));
    let mut stable: Option<Instant> = None;
    let mut last_switch: Option<Instant> = None;
    let (mut mode, mut was_play, mut busy) = ("", false, false);
    let mut rejected = false;
    while start.elapsed() < Duration::from_secs(45) {
        let state = c.state();
        let now = match &state {
            Ok(s) if s.rec => "recording",
            Ok(s) if s.record_mode => "recording mode",
            Ok(s) if s.play => "playback",
            Ok(_) => "other mode",
            Err(Fail::Busy) => "busy",
            Err(_) => "no answer",
        };
        if now != mode {
            mode = now;
            // The camera's own words: every model answers a little differently.
            note(format!("{mode}: {}", c.last_state.lock().unwrap()));
        }
        match state {
            Ok(s) if s.rec => {
                cam.set_rec(true);
                return Ok(());
            }
            Ok(s) if s.record_mode => {
                if stable.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(2500) {
                    // Busy only meant the change, which is provably over now. If the mode never
                    // changed, busy means something else and the camera needs a person.
                    if busy && !was_play {
                        return Err(tr!("The camera is busy. Please close the message on the camera display."));
                    }
                    c.guard.lock().unwrap().release();
                    return Ok(());
                }
            }
            Ok(s) if s.play => {
                stable = None;
                was_play = true;
                if rejected && last_switch.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) {
                    c.guard.lock().unwrap().latch();
                    return Err(asleep());
                }
                if !busy && !rejected && last_switch.is_none_or(|t| t.elapsed() > SWITCH_GAP) {
                    // The answer is unreliable (err_critical despite success), only the state afterwards counts.
                    let r = c.record_mode();
                    // Counted from the end of the call: it may have waited a long time.
                    last_switch = Some(Instant::now());
                    busy = r == Err(Fail::Busy);
                    rejected = r == Err(Fail::Refused("err_critical".into()));
                    if r == Err(Fail::Refused(tr!("blocked to protect the camera"))) {
                        return Err(tr!("The camera does not clearly report whether it is recording. Please send the log to the developers."));
                    }
                    note(format!("recmode: {}", r.map_or_else(|f| format!("{f:?}"), |_| "ok".into())));
                }
            }
            Ok(_) | Err(Fail::Silent(_)) => {}
            Err(Fail::Busy) => {
                busy = true;
                last_switch.get_or_insert_with(Instant::now);
            }
            Err(Fail::Refused(r)) => return Err(tr!("Session refused ({reason})", reason = r)),
        }
        if !nap(cam, Duration::from_millis(500)) {
            return Err(tr!("Cancelled"));
        }
    }
    Err(if busy && was_play {
        asleep()
    } else if busy {
        tr!("The camera is busy. Please close the message on the camera display.")
    } else {
        tr!("The camera does not switch to recording mode")
    })
}

/// Start of the JPEG: 32 + u16 at offset 30 according to the header, otherwise search for it.
pub fn jpeg_in_datagram(d: &[u8]) -> Option<&[u8]> {
    if d.len() > 34 {
        let o = 32 + u16::from_be_bytes([d[30], d[31]]) as usize;
        if d.get(o..o + 2) == Some(&[0xFF, 0xD8]) {
            return Some(&d[o..]);
        }
    }
    let i = d.windows(3).position(|w| w == [0xFF, 0xD8, 0xFF])?;
    Some(&d[i..])
}

/// Current iris from the frame header (GH6): it follows the two limits of the lens.
pub fn aperture_in_header(h: &[u8], limits: (u16, u16)) -> Option<u16> {
    let (a, b) = (limits.0.to_be_bytes(), limits.1.to_be_bytes());
    let pat = [a[0], a[1], 1, 0, b[0], b[1], 1, 0];
    let i = h.windows(8).position(|w| w == pat)?;
    Some(u16::from_be_bytes([*h.get(i + 8)?, *h.get(i + 9)?]))
}

fn f_label(apex256: f64) -> String {
    let n = 2f64.powf(apex256 / 512.0);
    const MARKS: [f64; 31] = [
        1.0, 1.1, 1.2, 1.4, 1.6, 1.8, 2.0, 2.2, 2.5, 2.8, 3.2, 3.5, 4.0, 4.5, 5.0, 5.6, 6.3, 7.1, 8.0, 9.0, 10.0, 11.0, 13.0, 14.0, 16.0, 18.0, 20.0, 22.0,
        25.0, 29.0, 32.0,
    ];
    let m = MARKS.iter().copied().min_by(|a, b| (a / n).ln().abs().total_cmp(&(b / n).ln().abs())).unwrap_or(n);
    if m.fract() == 0.0 {
        format!("f/{m:.0}")
    } else {
        format!("f/{m:.1}")
    }
}

const SHUTTERS: [(i32, &str); 34] = [
    (13, "1/20"),
    (14, "1/25"),
    (15, "1/30"),
    (16, "1/40"),
    (17, "1/50"),
    (18, "1/60"),
    (19, "1/80"),
    (20, "1/100"),
    (21, "1/125"),
    (22, "1/160"),
    (23, "1/200"),
    (24, "1/250"),
    (25, "1/320"),
    (26, "1/400"),
    (27, "1/500"),
    (28, "1/640"),
    (29, "1/800"),
    (30, "1/1000"),
    (31, "1/1300"),
    (32, "1/1600"),
    (33, "1/2000"),
    (34, "1/2500"),
    (35, "1/3200"),
    (36, "1/4000"),
    (37, "1/5000"),
    (38, "1/6400"),
    (39, "1/8000"),
    (12, "1/15"),
    (11, "1/13"),
    (10, "1/10"),
    (9, "1/8"),
    (8, "1/6"),
    (7, "1/5"),
    (6, "1/4"),
];

fn thirds(n: i32) -> i32 {
    (n as f64 * 256.0 / 3.0).round() as i32
}

fn apex(v: &str) -> Option<f64> {
    v.split('/').next()?.parse().ok()
}

const WB: [(&str, &str); 16] = [
    ("auto", "Auto"),
    ("auto_cool", "Auto cool"),
    ("auto_warm", "Auto warm"),
    ("daylight", "Daylight"),
    ("cloudy", "Cloudy"),
    ("shade", "Shade"),
    ("halogen", "Incandescent"),
    ("flash", "Flash"),
    ("white_set1", "White 1"),
    ("white_set2", "White 2"),
    ("white_set3", "White 3"),
    ("white_set4", "White 4"),
    ("color_temp1", "Kelvin 1"),
    ("color_temp2", "Kelvin 2"),
    ("color_temp3", "Kelvin 3"),
    ("color_temp4", "Kelvin 4"),
];
const ISO: [&str; 28] = [
    "auto", "100", "125", "160", "200", "250", "320", "400", "500", "640", "800", "1000", "1250", "1600", "2000", "2500", "3200", "4000", "5000", "6400",
    "8000", "10000", "12800", "16000", "20000", "25600", "32000", "51200",
];

const KEYS: [(&str, &str); 4] = [("iso", "iso"), ("shutter", "shtrspeed"), ("iris", "focal"), ("wb", "whitebalance")];

fn describe_setting(key: &str, raw: &str) -> Setting {
    let own = |v: &str| v.to_string();
    match key {
        "iso" => Setting {
            value: own(raw),
            label: if raw == "auto" { "Auto".into() } else { own(raw) },
            options: ISO.iter().map(|v| (own(v), if *v == "auto" { "Auto".into() } else { own(v) })).collect(),
        },
        "shutter" => {
            let near = apex(raw).and_then(|a| SHUTTERS.iter().min_by_key(|(n, _)| (thirds(*n) - a as i32).abs()));
            let mut o: Vec<_> = SHUTTERS.iter().map(|(n, l)| (*n, (format!("{}/256", thirds(*n)), own(l)))).collect();
            o.sort_by_key(|(n, _)| *n);
            Setting {
                value: near.map_or(own(raw), |(n, _)| format!("{}/256", thirds(*n))),
                label: near.map_or(own(raw), |(_, l)| own(l)),
                options: o.into_iter().map(|(_, x)| x).collect(),
            }
        }
        "iris" => {
            let step = apex(raw).map(|a| (a * 3.0 / 256.0).round() as i32);
            Setting {
                value: step.map_or(own(raw), |n| format!("{}/256", thirds(n))),
                label: apex(raw).map_or(own(raw), f_label),
                options: (0..=27).map(|n| (format!("{}/256", thirds(n)), f_label(thirds(n) as f64))).collect(),
            }
        }
        _ => Setting {
            value: own(raw),
            label: WB.iter().find(|(v, _)| *v == raw).map_or(own(raw), |(_, l)| own(l)),
            options: WB.iter().map(|(v, l)| (own(v), own(l))).collect(),
        },
    }
}

fn read_settings(cam: &Camera, c: &Client, limits: &AtomicU32) {
    let lens = c.cgi("mode=getinfo&type=lens", Duration::from_secs(4)).unwrap_or_default();
    let mut f = lens.split(',').skip(1).filter_map(apex);
    let range = f.next().zip(f.next());
    if let Some((min, max)) = range {
        limits.store(((min as u32) << 16) | max as u32, Ordering::Relaxed);
    }
    for (key, typ) in KEYS {
        let Ok(b) = c.cgi(&format!("mode=getsetting&type={typ}"), Duration::from_secs(4)) else { continue };
        if let Some(raw) = attr(typ, &b) {
            let mut s = describe_setting(key, &raw);
            if let (true, Some((small, wide))) = (key == "iris", range) {
                s.options.retain(|(v, _)| apex(v).is_some_and(|a| a >= wide - 45.0 && a <= small + 45.0));
            }
            cam.put_setting(key, s);
        }
    }
    if let Some(raw) = c.cgi("mode=getsetting&type=videoquality", Duration::from_secs(4)).ok().and_then(|b| attr("videoquality", &b)) {
        let f = video_quality(&raw);
        let old = cam.state.lock().unwrap().format.replace(f.clone());
        if old.as_ref() != Some(&f) {
            cam.notes.lock().unwrap().push(format!("{} {} {} {} ({raw})", tr!("Recording format"), f.fps(), f.res, f.file));
        }
    }
}

/// Recording format from the camera's own name for it, e.g. "mov_4k_25p_422_10l".
fn video_quality(raw: &str) -> Format {
    let low = raw.to_lowercase();
    let parts: Vec<&str> = low.split('_').collect();
    // At Panasonic "24p", "30p" and "60p" stand for 23.98, 29.97 and 59.94.
    let fps100 =
        parts.iter().filter_map(|p| p.trim_start_matches('c').strip_suffix('p')?.parse::<u32>().ok()).find(|n| (20..=300).contains(n)).map_or(0, |n| match n {
            24 => 2398,
            30 => 2997,
            48 => 4795,
            60 => 5994,
            120 => 11988,
            240 => 23976,
            n => n * 100,
        });
    let res = if low.contains("fhd") {
        "FHD".into()
    } else if low.contains("c4k") {
        "C4K".into()
    } else {
        parts
            .iter()
            .position(|p| p.ends_with('k') && p[..p.len() - 1].parse::<u32>().is_ok())
            .map(|i| match i.checked_sub(1).and_then(|j| parts[j].parse::<u32>().ok()) {
                Some(a) => i18n::decimal(format!("{a}.{}", parts[i].to_uppercase())),
                None => parts[i].to_uppercase(),
            })
            .unwrap_or_default()
    };
    let file = if low.contains("prores") {
        "ProRes"
    } else if low.contains("mp4") {
        "MP4"
    } else {
        ""
    }
    .to_string();
    Format { fps100, res, file }
}

/// Receives the frame stream. Runs as long as the camera might send.
fn receiver(cam: Arc<Camera>, sock: UdpSocket, run: Arc<AtomicBool>, limits: Arc<AtomicU32>) {
    sock.set_read_timeout(Some(Duration::from_millis(200))).ok();
    let mut buf = vec![0u8; 65536];
    let mut n = 0u32;
    while run.load(Ordering::Relaxed) {
        let Ok((len, _)) = sock.recv_from(&mut buf) else { continue };
        let Some(j) = jpeg_in_datagram(&buf[..len]) else { continue };
        n = n.wrapping_add(1);
        let l = limits.load(Ordering::Relaxed);
        if n.is_multiple_of(15) && l != 0 {
            if let Some(a) = aperture_in_header(&buf[..len - j.len()], ((l >> 16) as u16, l as u16)) {
                let known = cam.state.lock().unwrap().settings.iter().any(|(k, s)| *k == "iris" && !s.options.is_empty());
                if !known {
                    cam.put_setting("iris", Setting { value: a.to_string(), label: f_label(a as f64), options: Vec::new() });
                }
            }
        }
        cam.push_frame(j.to_vec());
    }
}

/// Runs a Wi-Fi connection until it ends. Every error ends up in the state of the camera.
pub fn run(cam: Arc<Camera>, ep: Endpoint, rx: Receiver<Cmd>) {
    if let Err(m) = session(&cam, ep, rx) {
        let off = cam.stopping();
        cam.set_status(if off { Status::Off } else { Status::Error }, if off { tr!("Disconnected") } else { m });
    }
}

fn session(cam: &Arc<Camera>, ep: Endpoint, rx: Receiver<Cmd>) -> Result<(), String> {
    let d = describe(&ep, Duration::from_secs(4))
        .or_else(|| {
            // Perhaps the description is in a place that only the camera knows.
            let (_, path) = ssdp(&own_addresses(), Duration::from_secs(2)).into_iter().find(|h| h.0.ip == ep.ip)?;
            remember_path(&ep.ip, &path);
            describe(&ep, Duration::from_secs(4))
        })
        .or_else(|| identify(&ep, Duration::from_secs(4)))
        .ok_or_else(|| tr!("No Lumix at this address. Is the camera on and in the same Wi-Fi?"))?;
    {
        let mut s = cam.state.lock().unwrap();
        s.model = d.model.clone();
        s.firmware = d.firmware.clone();
        if s.name.is_empty() {
            s.name = d.name.clone();
        }
    }
    let mut c = Client { ep, session: None, guard: Mutex::default(), last_state: Mutex::default() };
    pair(cam, &mut c, &d)?;
    cam.set_status(Status::Connecting, tr!("Starting recording mode"));
    if let Err(m) = settle(cam, &c) {
        // Give the session back, otherwise the next attempt finds the camera occupied. The guard
        // keeps this one back as well if the camera is busy.
        if !cam.is_rec() {
            c.cgi("mode=stopstream", Duration::from_secs(3)).ok();
        }
        return Err(m);
    }

    // Open the receiver BEFORE startstream, otherwise the first packets are lost.
    let sock = UdpSocket::bind("0.0.0.0:0").map_err(|e| tr!("No free UDP port: {error}", error = e))?;
    let port = sock.local_addr().map_err(|e| e.to_string())?.port();
    let (run, limits) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicU32::new(0)));
    let rcv = {
        let (a, b, l) = (cam.clone(), run.clone(), limits.clone());
        thread::spawn(move || receiver(a, sock, b, l))
    };
    let end = control(cam, &c, &rx, port, &limits);
    // End properly: without stopstream the session stays stuck in the camera.
    // While recording we leave the stream alone so that the recording goes on.
    if !cam.is_rec() && cam.status() != Status::Locked {
        c.cgi("mode=stopstream", Duration::from_secs(3)).ok();
    }
    run.store(false, Ordering::Relaxed);
    rcv.join().ok();
    end
}

fn control(cam: &Camera, c: &Client, rx: &Receiver<Cmd>, port: u16, limits: &AtomicU32) -> Result<(), String> {
    cam.reset_meter();
    let mut stream_at = Instant::now();
    if c.cmd(&format!("mode=startstream&value={port}")) == Err(Fail::Busy) {
        return Err(tr!("The camera is still occupied. Please switch it off and on again."));
    }
    if !cam.is_rec() {
        read_settings(cam, c, limits);
    }
    cam.set_status(Status::Ready, tr!("Connected"));
    let mut next_alive = Instant::now();
    let mut play_seen = 0;
    loop {
        if cam.stopping() {
            return Err(tr!("Disconnected"));
        }
        let locked = cam.status() == Status::Locked;
        if Instant::now() >= next_alive {
            next_alive = Instant::now() + KEEPALIVE;
            // Locked: only a sign of life if a recording is running. Otherwise complete silence.
            if !locked || cam.is_rec() {
                match c.state() {
                    Ok(s) => {
                        apply(cam, &s);
                        if !locked {
                            match &s.card {
                                Some(k) => cam.set_status(Status::Ready, tr!("Check the memory card ({state})", state = k)),
                                None => cam.set_status(Status::Ready, tr!("Connected")),
                            }
                        }
                        let dry = cam.frame_age().is_none_or(|a| a > Duration::from_secs(3));
                        play_seen = if s.play && !s.rec { play_seen + 1 } else { 0 };
                        // At least 9 s apart: a second startstream shortly after the first costs the session.
                        if !locked && !s.rec && dry && stream_at.elapsed() > Duration::from_secs(9) {
                            // Only start the stream if the camera has really changed its mode.
                            let mut ready = true;
                            if play_seen >= 2 {
                                play_seen = 0;
                                c.cmd("mode=stopstream").ok();
                                let r = c.record_mode();
                                ready = r.is_ok();
                                if r == Err(Fail::Busy) {
                                    lock(cam);
                                }
                                nap(cam, Duration::from_millis(800));
                            }
                            // Counted from here: the change of mode may have taken a long time.
                            stream_at = Instant::now();
                            if ready && c.cmd(&format!("mode=startstream&value={port}")) == Err(Fail::Busy) {
                                lock(cam);
                            }
                        }
                    }
                    Err(Fail::Silent(_)) => {
                        if !locked {
                            cam.set_status(
                                Status::Silent,
                                if cam.is_rec() { tr!("Radio gap: the camera keeps recording") } else { tr!("The camera does not answer") },
                            );
                        }
                    }
                    Err(Fail::Busy) => lock(cam),
                    Err(Fail::Refused(_)) => {
                        let rec = cam.is_rec();
                        cam.set_rec(false);
                        return Err(if rec {
                            tr!("Session lost, the camera is probably still recording. Reconnecting may end the recording, so check the camera first.")
                        } else {
                            tr!("Session lost. Please reconnect.")
                        });
                    }
                }
            }
        }
        match rx.recv_timeout(next_alive.saturating_duration_since(Instant::now()).min(Duration::from_millis(200))) {
            Ok(cmd) => {
                handle(cam, c, cmd, limits);
                next_alive = next_alive.min(Instant::now() + Duration::from_secs(1));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Err(tr!("Disconnected")),
        }
    }
}

fn apply(cam: &Camera, s: &CamState) {
    cam.set_rec(s.rec);
    let mut st = cam.state.lock().unwrap();
    st.battery = s.battery.clone();
    st.remain_s = s.remain_s;
}

fn locked_text() -> String {
    tr!("The camera reports \"busy\". Please look at the camera display, then release it here.")
}

fn lock(cam: &Camera) {
    cam.set_status(Status::Locked, locked_text());
}

fn explain(cam: &Camera, f: Fail) -> String {
    match f {
        Fail::Busy => {
            lock(cam);
            locked_text()
        }
        Fail::Silent(_) => tr!("No answer from the camera"),
        Fail::Refused(r) if r == "err_reject" => tr!("The camera refuses this right now"),
        Fail::Refused(r) if r == "err_param" => tr!("This camera does not support that over Wi-Fi"),
        Fail::Refused(r) => tr!("The camera reports {reason}", reason = r),
    }
}

fn handle(cam: &Camera, c: &Client, cmd: Cmd, limits: &AtomicU32) {
    let locked = cam.status() == Status::Locked;
    match cmd {
        Cmd::Scan { reply } => {
            reply.send(Err(tr!("The timecode search only works over USB"))).ok();
        }
        Cmd::Unlock => {
            c.guard.lock().unwrap().release();
            if locked {
                cam.set_status(Status::Ready, tr!("Connected"));
            }
        }
        Cmd::Rec { on, at, reply } => {
            thread::sleep(at.saturating_duration_since(Instant::now()));
            let sent = now_ms();
            let fail = |message: String| RecResult { ok: false, message, sent, acked: 0.0, confirmed: None };
            if locked {
                reply.send(fail(locked_text())).ok();
                return;
            }
            let v = if on { "video_recstart" } else { "video_recstop" };
            let r = match c.cmd(&format!("mode=camcmd&value={v}")) {
                Err(f) => fail(explain(cam, f)),
                Ok(_) => {
                    let acked = now_ms();
                    let confirmed = confirm(cam, c, on);
                    RecResult {
                        ok: confirmed.is_some(),
                        sent,
                        acked,
                        confirmed,
                        message: if confirmed.is_some() {
                            String::new()
                        } else if on {
                            tr!("The camera acknowledged, but is not recording")
                        } else {
                            tr!("The camera acknowledged, but is still recording")
                        },
                    }
                }
            };
            reply.send(r).ok();
        }
        Cmd::Set { key, value, reply } => {
            let r = match KEYS.iter().find(|(k, _)| *k == key) {
                _ if locked => Err(locked_text()),
                None => Err(tr!("Unknown setting")),
                Some((k, typ)) => c.cmd(&format!("mode=setsetting&type={typ}&value={value}")).map_err(|f| explain(cam, f)).map(|_| {
                    // The camera snaps to allowed values, so always read back.
                    if let Some(raw) = c.cgi(&format!("mode=getsetting&type={typ}"), Duration::from_secs(4)).ok().and_then(|b| attr(typ, &b)) {
                        let mut s = describe_setting(k, &raw);
                        if let Some((_, old)) = cam.state.lock().unwrap().settings.iter().find(|(x, _)| x == k) {
                            s.options = old.options.clone();
                        }
                        cam.put_setting(k, s);
                    }
                }),
            };
            let _ = limits;
            reply.send(r).ok();
        }
        Cmd::Af { x, y, reply, .. } => {
            let r = if locked {
                Err(locked_text())
            } else {
                let p = |v: f32| (v.clamp(0.0, 1.0) * 1000.0).round() as i32;
                let r = c.cmd(&format!("mode=camctrl&type=touch&value={}/{}&value2=on", p(x), p(y))).map(|_| ()).map_err(|f| explain(cam, f));
                if r.is_ok() {
                    thread::sleep(Duration::from_millis(400));
                    // Without "off" the camera rejects the next touch.
                    c.cmd("mode=camctrl&type=touch&value=0/0&value2=off").ok();
                }
                r
            };
            reply.send(r).ok();
        }
    }
}

/// Asks until the camera really reports the change (stopping takes about 2 s).
fn confirm(cam: &Camera, c: &Client, on: bool) -> Option<f64> {
    let end = Instant::now() + Duration::from_secs(if on { 4 } else { 7 });
    while Instant::now() < end {
        if let Ok(s) = c.state() {
            if s.rec == on {
                apply(cam, &s);
                return Some(now_ms());
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iris_from_the_gh6_frame_header() {
        // Example from the GH6 measurement: f/22, f/3.5, currently f/5.6
        let h = [0, 12, 0x09, 0x00, 1, 0, 0x03, 0x9d, 1, 0, 0x05, 0x00, 1, 0];
        assert_eq!(aperture_in_header(&h, (2304, 925)), Some(1280));
        assert_eq!(f_label(1280.0), "f/5.6");
        assert_eq!(f_label(1024.0), "f/4");
        assert_eq!(f_label(935.0), "f/3.5");
    }

    #[test]
    fn shutter_speeds_as_measured_on_the_s5ii() {
        let s = describe_setting("shutter", "1792/256");
        assert_eq!((s.value.as_str(), s.label.as_str()), ("1792/256", "1/125"));
        assert_eq!(describe_setting("shutter", "1195/256").label, "1/25");
        assert!(s.options.iter().any(|(v, l)| v == "1451/256" && l == "1/50"));
        assert_eq!(s.options[0].1, "1/4");
    }

    #[test]
    fn pairing_is_encoded_as_documented() {
        let q = pairing_query("4D45", "ab");
        assert_eq!(q, "mode=accctrl&type=req_acc_e&value=34443435&value2=61006200");
        assert!(is_session("F203CA4BF50DC91F"));
        assert!(!is_session("open"));
    }

    #[test]
    fn finds_the_jpeg() {
        let mut d = vec![0u8; 32];
        d[31] = 4;
        d.extend([1, 2, 3, 4, 0xFF, 0xD8, 0xFF, 0xDB]);
        assert_eq!(jpeg_in_datagram(&d).unwrap().len(), 4);
        d[31] = 9;
        assert_eq!(jpeg_in_datagram(&d).unwrap().len(), 4);
        assert!(jpeg_in_datagram(&[0; 50]).is_none());
    }

    #[test]
    fn recording_format_from_its_name() {
        let f = |s| {
            let f = video_quality(s);
            format!("{} {}", f.fps(), f.res)
        };
        assert_eq!(
            [f("mov_4k_25p_422_10l"), f("mov_fhd_28m_60p_8bit"), f("mov_5_9k_30p_420_10l"), f("mov_c4k_24p_420_8l"), f("?")],
            ["25p 4K", "59.94p FHD", "29.97p 5.9K", "23.98p C4K", " "]
        );
    }

    #[test]
    fn ssdp_answers() {
        let a = "HTTP/1.1 200 OK\r\nLocation: http://10.0.0.7:49152/Server0/ddd\r\nSERVER: FreeBSD/8.0 UPnP/1.0 Panasonic-MIL-DLNA-SV/1.0\r\n\r\n";
        let (ep, path) = ssdp_reply("10.0.0.7", a).unwrap();
        assert_eq!((ep.ip.as_str(), ep.upnp, path.as_str()), ("10.0.0.7", 49152, "/Server0/ddd"));
        assert!(ssdp_reply("10.0.0.8", a).is_none(), "points to somebody else");
        assert!(ssdp_reply("10.0.0.7", &a.replace("Panasonic", "Other")).is_none());
    }

    #[test]
    fn values_from_xml() {
        assert_eq!(attr("iso", r#"<camrply><result>ok</result><settingvalue iso="auto"></settingvalue></camrply>"#).as_deref(), Some("auto"));
        let s = CamState::parse(
            "<result>ok</result><rec>on</rec><cammode>rec</cammode><video_remaincapacity>8982</video_remaincapacity><sdcardstatus>write_enable</sdcardstatus>",
        );
        assert!(s.rec && s.record_mode && !s.play && s.card.is_none());
        assert_eq!(s.remain_s, Some(8982));
        assert_eq!(Endpoint::parse("10.0.0.5").unwrap().http, 80);
        assert!(Endpoint::parse("camera").is_none());
    }
}
