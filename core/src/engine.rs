// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Owns all cameras and the recording log. The only way in for the interface.
use crate::camera::{now_ms, Camera, Cmd, RecResult, Status};
use crate::sim::SimCamera;
use crate::wifi::{self, Endpoint};
use crate::{i18n, tr, usb};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// Answer of [`Engine::dispatch`].
pub enum Reply {
    /// For everything except pictures and files.
    Json(Value),
    /// A live view frame or the content of a file.
    Bytes(Vec<u8>),
}

type Res = Result<Reply, String>;

/// One camera's part of a common recording.
pub struct Take {
    /// Number of the take, the same for all cameras started together.
    pub no: u32,
    /// [`Camera::id`].
    pub cam: u32,
    /// Name of the camera at that time.
    pub name: String,
    /// Start command sent, in milliseconds since 1970.
    pub sent: f64,
    /// Acknowledged by the camera; 0 if it never did.
    pub acked: f64,
    /// Recording seen in the status poll.
    pub confirmed: Option<f64>,
    /// Stop command sent, `None` while recording.
    pub stop: Option<f64>,
    /// Whether the recording was confirmed.
    pub ok: bool,
    /// Reason if it failed.
    pub note: String,
}

struct Event {
    t: f64,
    kind: &'static str,
    cam: String,
    text: String,
}

/// All cameras, the recording log and the event log.
pub struct Engine {
    /// Connected cameras, in the order of connection.
    pub cams: Mutex<Vec<Arc<Camera>>>,
    sims: Mutex<Vec<SimCamera>>,
    next_id: AtomicU32,
    takes: Mutex<Vec<Take>>,
    events: Mutex<Vec<Event>>,
    /// Camera connections still running, including their goodbye.
    working: std::sync::atomic::AtomicUsize,
    data: PathBuf,
}

/// Lead time, so that all cameras get the same start moment.
const LEAD: Duration = Duration::from_millis(250);

impl Engine {
    /// `data`: folder for logs and LUTs.
    pub fn new(data: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            cams: Mutex::default(),
            sims: Mutex::default(),
            next_id: AtomicU32::new(1),
            takes: Mutex::default(),
            events: Mutex::default(),
            working: Default::default(),
            data,
        })
    }

    /// Writes a line to the event log. `kind`: `info`, `hint`, `error`, `marker`, `connect` or `disconnect`.
    pub fn note(&self, kind: &'static str, cam: &str, text: impl Into<String>) {
        self.events.lock().unwrap().push(Event { t: now_ms(), kind, cam: cam.into(), text: text.into() });
    }

    /// Reports an error with the name of the function and writes it to the log.
    fn answer(&self, c: &Camera, what: &str, r: Result<Result<(), String>, std::sync::mpsc::RecvTimeoutError>) -> Result<(), String> {
        let r = r.unwrap_or_else(|_| Err(tr!("No answer from the camera")));
        r.map_err(|e| {
            let name = c.state.lock().unwrap().name.clone();
            let text = format!("{what}: {e}");
            self.note("error", &name, text.clone());
            text
        })
    }

    fn cam(&self, args: &Value) -> Result<Arc<Camera>, String> {
        let id = args["id"].as_u64().unwrap_or(0) as u32;
        self.cams.lock().unwrap().iter().find(|c| c.id == id).cloned().ok_or_else(|| tr!("Camera not found"))
    }

    /// Next free [`Camera::id`].
    pub fn new_id(&self) -> u32 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Connects a camera over Wi-Fi and returns its id. `kind` is `wifi`, or `sim` for the simulator.
    pub fn add_wifi(self: &Arc<Self>, address: &str, kind: &'static str) -> Result<u32, String> {
        let ep = Endpoint::parse(address).ok_or_else(|| tr!("Please enter an IP address like 192.168.1.20"))?;
        {
            let mut cams = self.cams.lock().unwrap();
            if cams.iter().any(|c| c.address == address && !matches!(c.status(), Status::Error | Status::Off)) {
                return Err(tr!("This camera is already connected"));
            }
            cams.retain(|c| c.address != address);
        }
        let (tx, rx) = channel();
        let cam = Camera::new(self.new_id(), kind, address.into(), String::new(), tx);
        self.start(cam.clone(), move |c| wifi::run(c, ep, rx));
        Ok(cam.id)
    }

    /// Adds the camera, starts its worker thread and logs beginning and end.
    pub fn start(self: &Arc<Self>, cam: Arc<Camera>, work: impl FnOnce(Arc<Camera>) + Send + 'static) {
        self.cams.lock().unwrap().push(cam.clone());
        let me = self.clone();
        thread::spawn(move || {
            let _awake = crate::power::Awake::new();
            me.note("connect", if cam.kind == "sim" { "Simulator" } else { &cam.address }, tr!("Connection started"));
            me.working.fetch_add(1, Ordering::SeqCst);
            work(cam.clone());
            me.working.fetch_sub(1, Ordering::SeqCst);
            let (name, msg) = {
                let s = cam.state.lock().unwrap();
                (s.name.clone(), s.message.clone())
            };
            me.note("disconnect", &name, msg);
        });
    }

    /// Runs a command from the interface. All commands are described in docs/API.md.
    pub fn dispatch(self: &Arc<Self>, cmd: &str, args: &Value) -> Res {
        let ok = |v: Value| Ok(Reply::Json(v));
        match cmd {
            "status" => ok(self.status()),
            "lang" => {
                i18n::set(args["code"].as_str().unwrap_or("en"));
                ok(json!({ "code": i18n::current() }))
            }
            "frame" => {
                let c = self.cam(args)?;
                Ok(Reply::Bytes(c.frame(args["after"].as_u64().unwrap_or(0), Duration::from_millis(700))))
            }
            "discover" => {
                let f = wifi::discover();
                f.notes.into_iter().for_each(|n| self.note("info", "Wi-Fi", n));
                let address = |e: &wifi::Endpoint| if e.upnp == 60606 { e.ip.clone() } else { format!("{}:{}:{}", e.ip, e.http, e.upnp) };
                ok(json!(f
                    .cameras
                    .iter()
                    .map(|(e, d)| json!({ "address": address(e), "name": d.name, "model": d.model, "firmware": d.firmware }))
                    .collect::<Vec<_>>()))
            }
            "connect" => ok(json!({ "id": self.add_wifi(args["address"].as_str().unwrap_or("").trim(), "wifi")? })),
            "reconnect" => {
                let c = self.cam(args)?;
                if c.kind == "usb" {
                    self.remove(&c);
                    usb::rescan();
                    return ok(json!({}));
                }
                self.remove(&c);
                ok(json!({ "id": self.add_wifi(&c.address, c.kind)? }))
            }
            "disconnect" => {
                let c = self.cam(args)?;
                if c.is_rec() && args["force"] != json!(true) {
                    return Err(tr!("The camera is recording. Please stop the recording first."));
                }
                self.remove(&c);
                ok(json!({}))
            }
            "unlock" => {
                self.cam(args)?.tx.lock().unwrap().send(Cmd::Unlock).ok();
                ok(json!({}))
            }
            "sim" => {
                let models = ["DC-GH5", "DC-GH6", "DC-S5M2X", "DC-S5M2X"];
                let have = self.sims.lock().unwrap().len();
                for (i, m) in models.iter().enumerate().take(args["count"].as_u64().unwrap_or(3).clamp(1, 4) as usize).skip(have) {
                    let s = SimCamera::start_with(m, i, std::fs::read(self.data.join("Simulator").join(format!("{}.jpg", i % 3 + 1))).ok())
                        .map_err(|e| e.to_string())?;
                    self.sims.lock().unwrap().push(s);
                }
                let addr: Vec<String> = self.sims.lock().unwrap().iter().map(SimCamera::address).collect();
                for a in addr {
                    self.add_wifi(&a, "sim").ok();
                }
                ok(json!({}))
            }
            "rec" => {
                let ids: Vec<u32> = args["ids"].as_array().map(|a| a.iter().filter_map(|v| v.as_u64()).map(|v| v as u32).collect()).unwrap_or_default();
                ok(self.rec(&ids, args["on"] == json!(true)))
            }
            "set" => {
                let (a, b) = channel();
                let c = self.cam(args)?;
                let (key, value) = (args["key"].as_str().unwrap_or("").to_string(), args["value"].as_str().unwrap_or("").to_string());
                let name = match key.as_str() {
                    "iso" => "ISO".into(),
                    "shutter" => tr!("Shutter"),
                    "iris" => tr!("Iris"),
                    "wb" => tr!("White balance"),
                    k => k.to_string(),
                };
                self.send(&c, Cmd::Set { key, value, reply: a })?;
                self.answer(&c, &name, b.recv_timeout(Duration::from_secs(20)))?;
                ok(json!({}))
            }
            "scan" => {
                let (a, b) = channel();
                let c = self.cam(args)?;
                self.send(&c, Cmd::Scan { reply: a })?;
                let lines = b.recv_timeout(Duration::from_secs(60)).map_err(|_| tr!("No answer from the camera"))??;
                let name = c.state.lock().unwrap().name.clone();
                lines.into_iter().for_each(|l| self.note("info", &name, l));
                ok(json!({}))
            }
            "afreport" => {
                let c = self.cam(args)?;
                if let Some(t) = c.pull_report() {
                    let name = c.state.lock().unwrap().name.clone();
                    let n = |k: &str| args[k].as_f64().unwrap_or(0.0);
                    self.note("info", &name, format!("Focus pull. Display: longest gap {:.0} ms, {:.0} frames skipped. {t}", n("gap"), n("skipped")));
                }
                ok(json!({}))
            }
            "af" => {
                let (a, b) = channel();
                let v = |k: &str| args[k].as_f64().unwrap_or(0.5) as f32;
                let c = self.cam(args)?;
                *c.pull.lock().unwrap() = Some((std::time::Instant::now(), Vec::new()));
                self.send(&c, Cmd::Af { x: v("x"), y: v("y"), once: args["once"] == json!(true), reply: a })?;
                let r = b.recv_timeout(Duration::from_secs(20));
                let trace = std::mem::take(&mut *c.trace.lock().unwrap());
                if !trace.is_empty() {
                    let name = c.state.lock().unwrap().name.clone();
                    self.note("info", &name, trace);
                }
                self.answer(&c, &tr!("Autofocus"), r)?;
                ok(json!({}))
            }
            "mark" => {
                let t = args["text"].as_str().unwrap_or("").trim();
                self.note("marker", args["cam"].as_str().unwrap_or(""), if t.is_empty() { "Marker" } else { t });
                ok(json!({}))
            }
            "export" => ok(json!({ "path": self.export()?.display().to_string() })),
            "luts" => {
                let mut l: Vec<String> = std::fs::read_dir(self.data.join("LUTs"))
                    .map(|d| {
                        d.flatten()
                            .filter_map(|e| e.file_name().into_string().ok())
                            .filter(|n| n.to_lowercase().ends_with(".cube") && !n.starts_with('.'))
                            .collect()
                    })
                    .unwrap_or_default();
                l.sort();
                ok(json!(l))
            }
            "lut_get" => Ok(Reply::Bytes(std::fs::read(self.lut_path(args)?).map_err(|e| e.to_string())?)),
            "lut_save" => {
                let p = self.lut_path(args)?;
                std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
                std::fs::write(p, args["text"].as_str().unwrap_or("")).map_err(|e| e.to_string())?;
                ok(json!({}))
            }
            _ => Err(format!("Unknown call {cmd}")),
        }
    }

    /// A plain file name only, never a path.
    fn lut_path(&self, args: &Value) -> Result<PathBuf, String> {
        let n = args["name"].as_str().unwrap_or("");
        if n.is_empty() || n.contains(['/', '\\', ':']) || n.starts_with('.') || !n.to_lowercase().ends_with(".cube") {
            return Err(tr!("Invalid LUT name"));
        }
        Ok(self.data.join("LUTs").join(n))
    }

    fn send(&self, c: &Camera, cmd: Cmd) -> Result<(), String> {
        match c.status() {
            Status::Ready => c.tx.lock().unwrap().send(cmd).map_err(|_| tr!("The camera is disconnected")),
            _ => Err(c.state.lock().unwrap().message.clone()),
        }
    }

    fn remove(&self, c: &Arc<Camera>) {
        c.stop.store(true, Ordering::Relaxed);
        self.cams.lock().unwrap().retain(|x| x.id != c.id);
    }

    fn rec(&self, ids: &[u32], on: bool) -> Value {
        let cams: Vec<_> = self.cams.lock().unwrap().iter().filter(|c| ids.contains(&c.id)).cloned().collect();
        let at = Instant::now() + LEAD;
        let mut wait = Vec::new();
        let mut out = Vec::new();
        for c in cams {
            let name = c.state.lock().unwrap().name.clone();
            if c.is_rec() == on {
                // Already running or already stopped: send nothing.
                out.push((
                    c,
                    name,
                    RecResult { ok: true, message: if on { tr!("already recording") } else { tr!("not recording") }, sent: 0.0, acked: 0.0, confirmed: None },
                ));
                continue;
            }
            let (a, b) = channel();
            match self.send(&c, Cmd::Rec { on, at, reply: a }) {
                Ok(()) => wait.push((c, name, b)),
                Err(message) => out.push((c, name, RecResult { ok: false, message, sent: 0.0, acked: 0.0, confirmed: None })),
            }
        }
        for (c, name, b) in wait {
            let r = b.recv_timeout(Duration::from_secs(25)).unwrap_or(RecResult {
                ok: false,
                message: tr!("No answer from the camera"),
                sent: 0.0,
                acked: 0.0,
                confirmed: None,
            });
            out.push((c, name, r));
        }
        let mut takes = self.takes.lock().unwrap();
        let no = takes.iter().map(|t| t.no).max().unwrap_or(0) + 1;
        for (c, name, r) in &out {
            if !r.message.is_empty() {
                self.note(if r.ok { "hint" } else { "error" }, name, r.message.clone());
            }
            if r.sent == 0.0 {
                continue;
            }
            if on {
                takes.push(Take {
                    no,
                    cam: c.id,
                    name: name.clone(),
                    sent: r.sent,
                    acked: r.acked,
                    confirmed: r.confirmed,
                    stop: None,
                    ok: r.ok,
                    note: r.message.clone(),
                });
            } else if let Some(t) = takes.iter_mut().rev().find(|t| t.cam == c.id && t.stop.is_none()) {
                t.stop = Some(r.sent);
            }
        }
        let acks: Vec<f64> = out.iter().filter(|o| o.2.acked > 0.0).map(|o| o.2.acked).collect();
        let spread = acks.iter().cloned().fold(f64::MIN, f64::max) - acks.iter().cloned().fold(f64::MAX, f64::min);
        json!({
            "spreadMs": if acks.len() > 1 { json!(spread.round()) } else { Value::Null },
            "cams": out.iter().map(|(c, n, r)| json!({ "id": c.id, "name": n, "ok": r.ok, "message": r.message })).collect::<Vec<_>>(),
        })
    }

    fn status(&self) -> Value {
        let notes: Vec<(String, String)> = self
            .cams
            .lock()
            .unwrap()
            .iter()
            .flat_map(|c| {
                let n = std::mem::take(&mut *c.notes.lock().unwrap());
                let name = c.state.lock().unwrap().name.clone();
                n.into_iter().map(move |t| (name.clone(), t))
            })
            .collect();
        notes.into_iter().for_each(|(c, t)| self.note("info", &c, t));
        let cams: Vec<Value> = self.cams.lock().unwrap().iter().map(|c| c.json()).collect();
        let takes: Vec<Value> = self
            .takes
            .lock()
            .unwrap()
            .iter()
            .rev()
            .take(40)
            .map(|t| {
                json!({
            "no": t.no, "name": t.name, "sent": t.sent, "acked": t.acked, "stop": t.stop, "ok": t.ok, "note": t.note })
            })
            .collect();
        let events: Vec<Value> =
            self.events.lock().unwrap().iter().rev().take(60).map(|e| json!({ "t": e.t, "kind": e.kind, "cam": e.cam, "text": e.text })).collect();
        json!({ "cams": cams, "takes": takes, "events": events, "now": now_ms(), "version": env!("CARGO_PKG_VERSION") })
    }

    /// Writes both logs to a CSV file in the data folder and returns its path.
    pub fn export(&self) -> Result<PathBuf, String> {
        let dir = self.data.join(tr!("Logs"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let takes = self.takes.lock().unwrap();
        let mut csv = format!(
            "\u{feff}{}\n",
            tr!("Take;Camera;Start command UTC;Acknowledged UTC;Recording by status UTC;Offset to first camera ms;Stop UTC;Duration s;OK;Note")
        );
        for t in takes.iter() {
            let first = takes.iter().filter(|x| x.no == t.no && x.acked > 0.0).map(|x| x.acked).fold(f64::MAX, f64::min);
            csv.push_str(&format!(
                "{};{};{};{};{};{};{};{};{};{}\n",
                t.no,
                field(&t.name),
                utc(t.sent),
                if t.acked > 0.0 { utc(t.acked) } else { String::new() },
                t.confirmed.map(utc).unwrap_or_default(),
                if t.acked > 0.0 { format!("{:.0}", t.acked - first) } else { String::new() },
                t.stop.map(utc).unwrap_or_default(),
                t.stop.map(|s| i18n::decimal(format!("{:.1}", (s - t.sent) / 1000.0))).unwrap_or_default(),
                if t.ok { tr!("yes") } else { tr!("no") },
                field(&t.note)
            ));
        }
        csv.push_str(&format!("\n{}\n", tr!("Time UTC;Kind;Camera;Text")));
        for e in self.events.lock().unwrap().iter() {
            csv.push_str(&format!("{};{};{};{}\n", utc(e.t), e.kind, field(&e.cam), field(&e.text)));
        }
        csv.push_str(&format!("\n{}\n", tr!("Camera;Frames;Dropouts;Longest dropout ms;Frames per s")));
        for c in self.cams.lock().unwrap().iter() {
            let j = c.json();
            csv.push_str(&format!(
                "{};{};{};{};{}\n",
                field(j["name"].as_str().unwrap_or("")),
                j["frames"],
                j["gaps"],
                j["longestGap"],
                i18n::decimal(&j["fps"])
            ));
        }
        let path = dir.join(format!("{}_{}.csv", tr!("Log"), utc(now_ms())[..19].replace([':', ' '], "-")));
        std::fs::write(&path, csv).map_err(|e| e.to_string())?;
        Ok(path)
    }

    /// On quit: give every camera time to say goodbye properly.
    pub fn shutdown(&self) {
        let cams = std::mem::take(&mut *self.cams.lock().unwrap());
        if !self.takes.lock().unwrap().is_empty() {
            self.export().ok();
        }
        for c in &cams {
            c.stop.store(true, Ordering::Relaxed);
        }
        // Wait until every camera has really been released. Its status changes earlier than that,
        // and a USB session that was not closed hangs at the next start.
        let end = Instant::now() + Duration::from_secs(8);
        while Instant::now() < end && self.working.load(Ordering::SeqCst) > 0 {
            thread::sleep(Duration::from_millis(50));
        }
    }
}

fn field(s: &str) -> String {
    // No field may start as a formula in a spreadsheet.
    let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() };
    if s.contains([';', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s
    }
}

/// Milliseconds since 1970 → "2026-12-26 10:15:30.123" (UTC, without a time zone library).
pub fn utc(ms: f64) -> String {
    let ms = ms as i64;
    let (days, r) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}.{:03}", r / 3_600_000, r / 60_000 % 60, r / 1000 % 60, r % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_and_csv() {
        assert_eq!(utc(0.0), "1970-01-01 00:00:00.000");
        assert_eq!(utc(1_798_243_200_123.0), "2026-12-26 00:00:00.123");
        assert_eq!(utc(1_709_164_800_000.0), "2024-02-29 00:00:00.000");
        assert_eq!(field("=1;2"), "\"'=1;2\"");
    }
}
