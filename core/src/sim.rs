// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Simulated Lumix cameras on 127.0.0.1. They speak real HTTP and UDP and reproduce the
//! documented traps: falling back to playback, session end after 12 s,
//! err_busy on a repeated startstream and the freeze on `recmode` while recording.
use crate::camera::now_ms;
use jpeg_encoder::{ColorType, Encoder};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const W: usize = 960;
const H: usize = 540;

/// Inside of a simulated camera. Tests change it to provoke difficult situations.
pub struct Inner {
    /// In recording mode; otherwise in playback.
    pub mode_rec: bool,
    /// Recording right now.
    pub rec: bool,
    /// Since when it has been recording.
    pub rec_start: Option<Instant>,
    /// A real camera would be frozen now (battery pull). Must never happen in tests.
    pub frozen: bool,
    /// How often a recording was started.
    pub rec_starts: u32,
    session: Option<String>,
    paired_at: Option<Instant>,
    fell_back: bool,
    last_request: Instant,
    stream: Option<SocketAddr>,
    settings: HashMap<String, String>,
    stopping_until: Option<Instant>,
    /// Test: does not answer any more (radio gap).
    pub silent: bool,
    /// Test: the next command gets err_busy.
    pub busy_once: bool,
    polls: u32,
    /// Older body like the GH5: plain pairing without a session number.
    legacy: bool,
    /// Test: the user refuses the connection on the camera.
    pub refuse: bool,
    /// Broken camera rules (docs/PROTOCOL.md). Has to stay empty in every test.
    pub violations: Vec<String>,
    last_stream: Option<Instant>,
    busy_since: bool,
    /// Test: `recmode` takes this long, as measured on the GH6. Commands in between get err_busy.
    pub slow_switch: Duration,
    /// Test: sends an empty `rec` in playback. Real cameras leave it out there.
    pub odd_rec: bool,
    /// Test: asleep. `recmode` fails after a while, everything after it gets `err_busy`.
    pub asleep: bool,
    /// Test: has no description on the second port.
    pub no_description: bool,
    switching: Option<Instant>,
}

/// A simulated camera. It ends when it is dropped.
pub struct SimCamera {
    /// Name the camera gives itself.
    pub name: String,
    /// Port of `cam.cgi`; 80 on a real camera.
    pub http: u16,
    /// Port of the description; 60606 on a real camera.
    pub upnp: u16,
    /// State, shared with the threads of the camera.
    pub inner: Arc<Mutex<Inner>>,
    run: Arc<AtomicBool>,
}

impl Drop for SimCamera {
    fn drop(&mut self) {
        self.run.store(false, Ordering::Relaxed);
    }
}

impl SimCamera {
    /// Somebody has looked at the camera and closed the message.
    pub fn attend(&self) {
        self.inner.lock().unwrap().busy_since = false;
    }

    /// Address for [`crate::Engine::add_wifi`].
    pub fn address(&self) -> String {
        format!("127.0.0.1:{}:{}", self.http, self.upnp)
    }

    /// `look` 0..: a different scene and color shift per camera.
    pub fn start(model: &str, look: usize) -> std::io::Result<Self> {
        Self::start_with(model, look, None)
    }

    /// Like [`SimCamera::start`], filming another picture: a JPEG in V-Log, 16:9, best 1280×720.
    pub fn start_with(model: &str, look: usize, picture: Option<Vec<u8>>) -> std::io::Result<Self> {
        let (a, b) = (TcpListener::bind("127.0.0.1:0")?, TcpListener::bind("127.0.0.1:0")?);
        let (http, upnp) = (a.local_addr()?.port(), b.local_addr()?.port());
        let set = |k: &str, v: &str| (k.to_string(), v.to_string());
        let mut settings: HashMap<_, _> = [
            set("iso", "640"),
            set("shtrspeed", "1451/256"),
            set("focal", "1024/256"),
            set("whitebalance", "daylight"),
            set("videoquality", "mov_4k_25p_422_10l"),
        ]
        .into();
        if look == 1 {
            // GH6: the iris is not available over Wi-Fi, only in the frame header.
            settings.remove("focal");
        }
        let inner = Arc::new(Mutex::new(Inner {
            mode_rec: true,
            rec: false,
            rec_start: None,
            frozen: false,
            rec_starts: 0,
            session: None,
            paired_at: None,
            fell_back: false,
            last_request: Instant::now(),
            stream: None,
            settings,
            stopping_until: None,
            silent: false,
            busy_once: false,
            polls: 0,
            legacy: model == "DC-GH5",
            refuse: false,
            violations: Vec::new(),
            last_stream: None,
            busy_since: false,
            slow_switch: Duration::ZERO,
            odd_rec: false,
            no_description: false,
            asleep: false,
            switching: None,
        }));
        let run = Arc::new(AtomicBool::new(true));
        let udn = format!("4D454930-0100-1000-8000-51AA5E0000{look:02}");
        let name = format!("{}-SIM{}", model.trim_start_matches("DC-"), look + 1);
        let ddd = format!("<?xml version=\"1.0\"?><root><device><friendlyName>{name}</friendlyName><manufacturer>Panasonic</manufacturer><modelNumber>{model}</modelNumber><UDN>uuid:{udn}</UDN><pana:X_FirmVersion>SIM</pana:X_FirmVersion></device></root>");
        serve(a, run.clone(), {
            let i = inner.clone();
            let n = name.clone();
            move |path, sid, peer| cgi(&i, &n, path, sid, peer)
        });
        let i = inner.clone();
        serve(b, run.clone(), move |path, _, _| (path.ends_with("/ddd") && !i.lock().unwrap().no_description).then(|| ddd.clone()));
        {
            let (i, r) = (inner.clone(), run.clone());
            thread::spawn(move || stream(i, r, look, picture));
        }
        Ok(Self { name, http, upnp, inner, run })
    }
}

fn serve(l: TcpListener, run: Arc<AtomicBool>, f: impl Fn(&str, Option<&str>, SocketAddr) -> Option<String> + Send + Sync + 'static) {
    let f = Arc::new(f);
    l.set_nonblocking(true).ok();
    thread::spawn(move || {
        while run.load(Ordering::Relaxed) {
            match l.accept() {
                Ok((s, peer)) => {
                    let f = f.clone();
                    thread::spawn(move || answer(s, peer, &*f));
                }
                Err(_) => thread::sleep(Duration::from_millis(3)),
            }
        }
    });
}

fn answer(mut s: TcpStream, peer: SocketAddr, f: &dyn Fn(&str, Option<&str>, SocketAddr) -> Option<String>) {
    s.set_nonblocking(false).ok();
    s.set_nodelay(true).ok();
    s.set_read_timeout(Some(Duration::from_secs(2))).ok();
    let (mut buf, mut chunk) = (Vec::new(), [0u8; 4096]);
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        match s.read(&mut chunk) {
            Ok(n) if n > 0 => buf.extend_from_slice(&chunk[..n]),
            _ => return,
        }
    }
    let head = String::from_utf8_lossy(&buf).into_owned();
    let path = head.split_whitespace().nth(1).unwrap_or("/");
    let sid = head.lines().find_map(|l| l.strip_prefix("X-SESSION_ID: "));
    match f(path, sid, peer) {
        Some(body) => {
            // In one piece: written in parts, the rest waits for a confirmation, on Windows up to 200 ms.
            let answer = format!("HTTP/1.1 200 OK\r\nServer: Panasonic\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
            s.write_all(answer.as_bytes()).ok();
        }
        // No answer: keep the connection open like a hanging camera.
        None => thread::sleep(Duration::from_secs(5)),
    }
}

fn result(r: &str) -> Option<String> {
    Some(format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><camrply><result>{r}</result></camrply>"))
}

fn cgi(inner: &Mutex<Inner>, name: &str, path: &str, sid: Option<&str>, peer: SocketAddr) -> Option<String> {
    let q: HashMap<&str, &str> = path.split_once('?')?.1.split('&').filter_map(|p| p.split_once('=')).collect();
    let (mode, typ, value) = (*q.get("mode")?, *q.get("type").unwrap_or(&""), *q.get("value").unwrap_or(&""));
    let mut s = inner.lock().unwrap();
    if s.frozen || s.silent {
        return None;
    }
    if s.last_request.elapsed() > Duration::from_secs(12) {
        s.session = None;
        s.stream = None;
    }
    s.last_request = Instant::now();
    if s.busy_since && mode != "getstate" {
        s.violations.push(format!("command after err_busy: {path}"));
    }
    let allowed = matches!(mode, "accctrl" | "getstate" | "getsetting" | "getinfo" | "setsetting" | "camctrl" | "startstream" | "stopstream")
        || (mode == "camcmd" && matches!(value, "recmode" | "video_recstart" | "video_recstop"));
    if !allowed {
        s.violations.push(format!("unknown command: {path}"));
    }
    // After pairing the camera falls back to playback on its own.
    if !s.fell_back && !s.rec && s.paired_at.is_some_and(|t| t.elapsed() > Duration::from_millis(1200)) {
        s.fell_back = true;
        s.mode_rec = false;
    }
    if s.stopping_until.is_some_and(|t| Instant::now() > t) {
        s.stopping_until = None;
        s.rec = false;
        s.rec_start = None;
    }
    if mode == "accctrl" {
        if s.rec {
            s.violations.push("pairing while recording".into());
        }
        if s.refuse && typ != "req_acc_g" {
            if s.polls > 0 {
                s.violations.push("knocked again after err_user_refused".into());
            }
            s.polls += 1;
            return Some("err_user_refused".into());
        }
        return match typ {
            "req_acc_g" if s.legacy => result("err_param"),
            "req_acc_g" => Some("ok,7cfd35c2".into()),
            "req_acc" if s.legacy => {
                s.session = Some(String::new());
                s.paired_at = Some(Instant::now());
                s.fell_back = false;
                Some(format!("ok,{name},remote,encrypted"))
            }
            "req_acc_e" if !s.legacy => {
                s.polls += 1;
                if s.polls == 1 {
                    return Some(format!("ok_under_research_no_msg,{name},remote,open"));
                }
                let id = format!("F203CA4BF50D{:04X}", s.polls);
                s.session = Some(id.clone());
                s.paired_at = Some(Instant::now());
                s.fell_back = false;
                s.rec = false;
                Some(format!("ok,{name},remote,open,{id}"))
            }
            _ => result("err_param"),
        };
    }
    if s.session.is_none() || (!s.legacy && s.session.as_deref() != sid) {
        return result("err_critical");
    }
    if s.switching.is_some_and(|t| Instant::now() >= t) {
        s.switching = None;
        s.mode_rec = true;
    }
    if s.switching.is_some() && mode != "getstate" {
        s.violations.push(format!("command during a mode change: {path}"));
        return result("err_busy");
    }
    if s.busy_once && mode != "getstate" {
        s.busy_once = false;
        s.busy_since = true;
        return result("err_busy");
    }
    match (mode, value) {
        ("getstate", _) => Some(format!(
            "<?xml version=\"1.0\"?><camrply><result>ok</result><state><batt>4/5</batt>{}<cammode>{}</cammode><video_remaincapacity>{}</video_remaincapacity><sdcardstatus>write_enable</sdcardstatus><temperature>low</temperature></state></camrply>",
            if !s.mode_rec { if s.odd_rec { "<rec></rec>" } else { "" } } else if s.rec { "<rec>on</rec>" } else { "<rec>off</rec>" }, if s.mode_rec { "rec" } else { "play" }, 8983 - s.rec_start.map_or(0, |t| t.elapsed().as_secs()))),
        ("camcmd", "recmode") if s.asleep => {
            s.busy_since = true;
            result("err_critical")
        }
        ("camcmd", "recmode") => {
            if s.rec {
                s.frozen = true;
                s.violations.push("recmode while recording".into());
                return None;
            }
            if s.slow_switch > Duration::ZERO {
                let end = Instant::now() + s.slow_switch;
                s.switching = Some(end);
                drop(s);
                thread::sleep(end - Instant::now());
            } else {
                s.mode_rec = true;
            }
            result("ok")
        }
        ("camcmd", "video_recstart") if s.mode_rec && !s.rec => {
            s.rec = true;
            s.rec_starts += 1;
            s.rec_start = Some(Instant::now());
            result("ok")
        }
        ("camcmd", "video_recstop") if s.rec => {
            s.stopping_until = Some(Instant::now() + Duration::from_millis(1500));
            result("ok")
        }
        ("camcmd", _) => result("err_critical"),
        ("startstream", port) => {
            if s.last_stream.is_some_and(|t| t.elapsed() < Duration::from_secs(8)) {
                s.violations.push("startstream repeated within 8 s".into());
            }
            s.last_stream = Some(Instant::now());
            if s.stream.is_some() {
                return result("err_busy");
            }
            if s.mode_rec {
                s.stream = Some(SocketAddr::new(peer.ip(), port.parse().ok()?));
            }
            result("ok")
        }
        ("stopstream", _) => { s.stream = None; result("ok") }
        ("camctrl", _) => result("ok"),
        ("getinfo", _) => Some("ok,2304/256,768/256,3755/256,768/256,0,off,60,20,on,128/1024,on,off,l,LUMIX SIM 24-70/F2.8".into()),
        ("getsetting", _) => match s.settings.get(typ) {
            Some(v) => Some(format!("<camrply><result>ok</result><settingvalue {typ}=\"{v}\"></settingvalue></camrply>")),
            None => result("err_critical"),
        },
        ("setsetting", v) => {
            if !s.settings.contains_key(typ) {
                return result("err_param");
            }
            s.settings.insert(typ.into(), v.into());
            result("ok")
        }
        _ => result("err_param"),
    }
}

/// Pictures in V-Log, 1280×720, see core/assets/simulator/README.md.
const PICTURES: [&[u8]; 3] =
    [include_bytes!("../assets/simulator/1.jpg"), include_bytes!("../assets/simulator/2.jpg"), include_bytes!("../assets/simulator/3.jpg")];

fn picture_of(look: usize) -> &'static [u8] {
    PICTURES[look % 4 % 3]
}

/// What a simulated camera sees: a picture and the part of it in the frame.
struct Scene {
    rgb: Vec<u8>,
    w: usize,
    h: usize,
    /// Centre of the frame, 0 to 1.
    centre: (f32, f32),
    /// Width of the frame, 1 is the whole picture.
    part: f32,
}

impl Scene {
    /// The fourth camera is a closer view of the first picture.
    fn new(look: usize, picture: &[u8]) -> Option<Self> {
        let mut d = zune_jpeg::JpegDecoder::new(std::io::Cursor::new(picture));
        let rgb = d.decode().ok()?;
        let (w, h) = d.dimensions()?;
        if w < 3 || h < 3 || rgb.len() != w * h * 3 {
            return None;
        }
        let (centre, part) = if look % 4 == 3 { ((0.62, 0.42), 0.62) } else { ((0.5, 0.5), 0.97) };
        Some(Self { rgb, w, h, centre, part })
    }

    /// Picture at frame `n`, moving slightly like a camera on a shoulder, so that a frozen live view is noticed.
    fn frame(&self, n: u32) -> Vec<u8> {
        let t = n as f32 / 30.0;
        let drift = |a: f32, b: f32| ((t * a).sin() * 0.6 + (t * b).sin() * 0.4) * 0.012 * self.part;
        let (cx, cy) = (self.centre.0 + drift(0.9, 0.37), self.centre.1 + drift(0.7, 0.53));
        // Fixed point with 8 bits after the comma; every pixel is a mixture of its four neighbours.
        let step = |size: usize, out: usize, c: f32, i: usize| {
            let v = ((i as f32 + 0.5) / out as f32 - 0.5) * self.part + c;
            let v = (v * size as f32 - 0.5).clamp(0.0, size as f32 - 2.0);
            (v as usize, (v.fract() * 256.0) as u32)
        };
        let columns: Vec<_> = (0..W).map(|x| step(self.w, W, cx, x)).collect();
        let mut out = Vec::with_capacity(W * H * 3);
        for y in 0..H {
            let (row, fy) = step(self.h, H, cy, y);
            let (above, below) = (&self.rgb[row * self.w * 3..][..self.w * 3], &self.rgb[(row + 1) * self.w * 3..][..self.w * 3]);
            for &(x, fx) in &columns {
                for c in 0..3 {
                    let (l, r) = (x * 3 + c, x * 3 + 3 + c);
                    let mix = |line: &[u8]| line[l] as u32 * (256 - fx) + line[r] as u32 * fx;
                    out.push(((mix(above) * (256 - fy) + mix(below) * fy) >> 16) as u8);
                }
            }
        }
        out
    }
}

const DIGITS: [u16; 11] = [
    0b111101101101111,
    0b010110010010111,
    0b111001111100111,
    0b111001111001111,
    0b101101111001001,
    0b111100111001111,
    0b111100111101111,
    0b111001001001001,
    0b111101111101111,
    0b111101111001111,
    0b000010000010000,
];

fn stream(inner: Arc<Mutex<Inner>>, run: Arc<AtomicBool>, look: usize, picture: Option<Vec<u8>>) {
    let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else { return };
    // macOS sends datagrams of 9216 bytes at most unless asked for more; a picture is larger.
    socket2::SockRef::from(&sock).set_send_buffer_size(256 * 1024).ok();
    // An own picture that cannot be read is replaced by the built-in one.
    let Some(scene) = picture.and_then(|p| Scene::new(look, &p)).or_else(|| Scene::new(look, picture_of(look))) else { return };
    let mut next = Instant::now();
    let mut n = 0u32;
    while run.load(Ordering::Relaxed) {
        next += Duration::from_millis(33);
        thread::sleep(next.saturating_duration_since(Instant::now()));
        let (to, rec) = {
            let s = inner.lock().unwrap();
            if s.frozen || s.silent || s.last_request.elapsed() > Duration::from_secs(12) {
                continue;
            }
            (s.stream, s.rec)
        };
        let Some(to) = to else { continue };
        n = n.wrapping_add(1);
        let mut img = scene.frame(n);
        // A running clock makes the delay visible.
        let t = (now_ms() / 100.0) as u64;
        let text = [t / 6000 % 60 / 10, t / 6000 % 10, 10, t / 600 % 6, t / 10 % 60 / 10, t / 10 % 10, 10, t % 10];
        for (i, d) in text.iter().enumerate().filter(|(i, _)| *i != 3) {
            let i = if i > 3 { i - 1 } else { i };
            for b in 0..15 {
                if DIGITS[*d as usize] >> (14 - b) & 1 == 1 {
                    for yy in 0..4 {
                        for xx in 0..4 {
                            let o = ((14 + b / 3 * 4 + yy) * W + 14 + i * 16 + b % 3 * 4 + xx) * 3;
                            img[o..o + 3].copy_from_slice(&[150, 150, 150]);
                        }
                    }
                }
            }
        }
        let mut jpg = Vec::with_capacity(40_000);
        if Encoder::new(&mut jpg, 82).encode(&img, W as u16, H as u16, ColorType::Rgb).is_err() {
            continue;
        }
        // Header as measured on the GH6: length of the info block at offset 30, inside it the iris limits and the iris.
        let info: usize = if rec { 292 } else { 260 };
        let mut d = vec![0u8; 32 + info];
        d[30..32].copy_from_slice(&(info as u16).to_be_bytes());
        d[33] = 12;
        d[60..72].copy_from_slice(&[0x09, 0, 1, 0, 0x03, 0, 1, 0, 0x04, 0, 1, 0]);
        d.extend_from_slice(&jpg);
        sock.send_to(&d, to).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame travels in a single UDP packet, which holds 65507 bytes at most.
    #[test]
    fn every_scene_fits_into_one_packet() {
        for look in 0..4 {
            let scene = Scene::new(look, picture_of(look)).expect("the picture can be read");
            for n in [0, 100, 1000] {
                let mut jpg = Vec::new();
                Encoder::new(&mut jpg, 82).encode(&scene.frame(n), W as u16, H as u16, ColorType::Rgb).unwrap();
                assert!(jpg.len() < 60_000, "camera {look}: {} bytes", jpg.len());
                println!("camera {look}: {} bytes", jpg.len());
            }
            assert_ne!(scene.frame(0), scene.frame(30), "the picture has to move");
        }
    }
}
