// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Shared state of one camera, independent of USB or Wi-Fi.
use crate::{i18n, tr};
use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Now, in milliseconds since 1970. All times in the log use this.
pub fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64() * 1000.0).unwrap_or(0.0)
}

/// State of the connection to one camera. The interface receives [`Status::key`].
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status {
    /// Pairing or opening the session; no commands are accepted yet.
    Connecting,
    /// Connected. The only state in which commands are accepted.
    Ready,
    /// The camera is not answering right now. The session is left alone.
    Silent,
    /// The camera rejected a command with err_busy: somebody has to look at it before we go on.
    Locked,
    /// The connection has ended with an error; [`State::message`] says why.
    Error,
    /// Disconnected on request.
    Off,
}

impl Status {
    /// Name used in the JSON for the interface.
    pub fn key(self) -> &'static str {
        match self {
            Status::Connecting => "connecting",
            Status::Ready => "ready",
            Status::Silent => "silent",
            Status::Locked => "locked",
            Status::Error => "error",
            Status::Off => "off",
        }
    }
}

/// One adjustable value of the camera, e.g. ISO.
#[derive(Clone, Default)]
pub struct Setting {
    /// Value in the camera's own notation, sent back unchanged when it is selected.
    pub value: String,
    /// Text for people, in English. The interface translates it.
    pub label: String,
    /// (value, label); empty = read only.
    pub options: Vec<(String, String)>,
}

/// Everything the interface shows about a camera.
pub struct State {
    /// Name the camera gives itself, e.g. "GH6-1234AB".
    pub name: String,
    /// Model number, e.g. "DC-GH6".
    pub model: String,
    /// Firmware as reported by the camera, empty if unknown.
    pub firmware: String,
    /// State of the connection.
    pub status: Status,
    /// Explanation of the state for the user, already translated.
    pub message: String,
    /// Whether the camera says it is recording.
    pub rec: bool,
    /// When [`State::rec`] became true, in milliseconds since 1970.
    pub rec_since: f64,
    /// Battery level as text, e.g. "4/5" or "80 %"; empty if unknown.
    pub battery: String,
    /// Recording time left on the card in seconds.
    pub remain_s: Option<u64>,
    /// Values by key: `iso`, `shutter`, `iris`, `wb`.
    pub settings: Vec<(&'static str, Setting)>,
    /// Selected recording format, `None` until it has been read.
    pub format: Option<Format>,
}

/// Selected recording format. Empty fields mean the camera does not tell.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Format {
    /// Frames per second times 100, e.g. 2500 or 2997.
    pub fps100: u32,
    /// Resolution class, e.g. "C4K", "4K" or "FHD".
    pub res: String,
    /// File type, e.g. "MOV".
    pub file: String,
}

impl Format {
    /// Frame rate for people, e.g. "25p" or "29.97p".
    pub fn fps(&self) -> String {
        match self.fps100 {
            0 => String::new(),
            n if n % 100 == 0 => format!("{}p", n / 100),
            n => i18n::decimal(format!("{}.{:02}p", n / 100, n % 100)),
        }
    }
}

/// Result of starting or stopping a recording on one camera.
pub struct RecResult {
    /// Acknowledged and confirmed by the status of the camera.
    pub ok: bool,
    /// Reason if it failed, otherwise empty.
    pub message: String,
    /// Milliseconds since 1970: sent, acknowledged by the camera, seen as changed in the status poll.
    pub sent: f64,
    /// Acknowledged by the camera; 0 if it never did.
    pub acked: f64,
    /// Seen as changed in the status poll.
    pub confirmed: Option<f64>,
}

/// Command to the worker thread of a camera. `reply` receives exactly one answer.
pub enum Cmd {
    /// Start or stop recording.
    Rec {
        /// `true` starts, `false` stops.
        on: bool,
        /// Send the command at this moment, so that several cameras start together.
        at: Instant,
        /// Receives the result.
        reply: Sender<RecResult>,
    },
    /// Change a value.
    Set {
        /// `iso`, `shutter`, `iris` or `wb`.
        key: String,
        /// One of the values in [`Setting::options`].
        value: String,
        /// Receives the result.
        reply: Sender<Result<(), String>>,
    },
    /// Move the focus point.
    Af {
        /// From the left edge (0) to the right edge (1).
        x: f32,
        /// From the upper edge (0) to the lower edge (1).
        y: f32,
        /// Additionally focus once, like a half-pressed shutter button.
        once: bool,
        /// Receives the result.
        reply: Sender<Result<(), String>>,
    },
    /// Somebody has checked a camera in state [`Status::Locked`].
    Unlock,
    /// Looks for running values (timecode). Read only.
    Scan {
        /// Receives lines for the log.
        reply: Sender<Result<Vec<String>, String>>,
    },
}

#[derive(Default)]
struct Slot {
    seq: u64,
    t_ms: f64,
    jpeg: Arc<Vec<u8>>,
}

struct Meter {
    window: Vec<Instant>,
    last: Option<Instant>,
    frames: u64,
    gaps: u64,
    longest_ms: u64,
}

/// Gap in the frame stream that counts as a dropout (a good 5 frames at 30 fps).
const GAP: Duration = Duration::from_millis(200);

/// One connected camera: state, newest frame and frame statistics. Shared by its worker thread and the engine.
pub struct Camera {
    /// Number within this run of the program.
    pub id: u32,
    /// `usb`, `wifi` or `sim`.
    pub kind: &'static str,
    /// IP address, or "USB" and the port.
    pub address: String,
    /// What the interface shows.
    pub state: Mutex<State>,
    /// Asks the worker to end the connection properly.
    pub stop: AtomicBool,
    /// Way to the worker thread.
    pub tx: Mutex<Sender<Cmd>>,
    slot: Mutex<Slot>,
    fresh: Condvar,
    meter: Mutex<Meter>,
    /// Response codes of the last autofocus, for the log.
    pub trace: Mutex<String>,
    /// Notes from the connection, for the log.
    pub notes: Mutex<Vec<String>>,
    /// Frames after a focus click: start and per frame (ms, bytes). JPEG size grows with sharpness.
    pub pull: Mutex<Option<(Instant, Vec<(u32, u32)>)>>,
}

impl Camera {
    /// Creates a camera in state [`Status::Connecting`]. [`crate::Engine::start`] adds it to the list.
    pub fn new(id: u32, kind: &'static str, address: String, name: String, tx: Sender<Cmd>) -> Arc<Self> {
        Arc::new(Self {
            id,
            kind,
            address,
            state: Mutex::new(State {
                name,
                model: String::new(),
                firmware: String::new(),
                status: Status::Connecting,
                message: tr!("Connecting"),
                rec: false,
                rec_since: 0.0,
                battery: String::new(),
                remain_s: None,
                settings: Vec::new(),
                format: None,
            }),
            stop: AtomicBool::new(false),
            tx: Mutex::new(tx),
            slot: Mutex::default(),
            fresh: Condvar::new(),
            meter: Mutex::new(Meter { window: Vec::new(), last: None, frames: 0, gaps: 0, longest_ms: 0 }),
            trace: Mutex::default(),
            notes: Mutex::default(),
            pull: Mutex::default(),
        })
    }

    /// Whether the worker has been asked to end. Check it in every loop.
    pub fn stopping(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    /// Changes state and explanation together.
    pub fn set_status(&self, status: Status, message: impl Into<String>) {
        let mut s = self.state.lock().unwrap();
        s.status = status;
        s.message = message.into();
    }

    /// Current state of the connection.
    pub fn status(&self) -> Status {
        self.state.lock().unwrap().status
    }

    /// Whether the camera says it is recording.
    pub fn is_rec(&self) -> bool {
        self.state.lock().unwrap().rec
    }

    /// Stores what the camera says about recording and remembers the start time.
    pub fn set_rec(&self, on: bool) {
        let mut s = self.state.lock().unwrap();
        if on && !s.rec {
            s.rec_since = now_ms();
        }
        s.rec = on;
    }

    /// Adds or replaces the value for `key`.
    pub fn put_setting(&self, key: &'static str, v: Setting) {
        let mut s = self.state.lock().unwrap();
        match s.settings.iter_mut().find(|(k, _)| *k == key) {
            Some(e) => e.1 = v,
            None => s.settings.push((key, v)),
        }
    }

    /// Stores the newest frame, wakes up everybody waiting for it and counts dropouts.
    pub fn push_frame(&self, jpeg: Vec<u8>) {
        if let Some((t, v)) = self.pull.lock().unwrap().as_mut() {
            if t.elapsed() < Duration::from_secs(3) {
                v.push((t.elapsed().as_millis() as u32, jpeg.len() as u32));
            }
        }
        {
            let now = Instant::now();
            let mut m = self.meter.lock().unwrap();
            if let Some(l) = m.last {
                let d = now - l;
                if d > GAP {
                    m.gaps += 1;
                    m.longest_ms = m.longest_ms.max(d.as_millis() as u64);
                }
            }
            m.last = Some(now);
            m.frames += 1;
            m.window.push(now);
            m.window.retain(|t| now - *t < Duration::from_secs(2));
        }
        let mut s = self.slot.lock().unwrap();
        s.seq += 1;
        s.t_ms = now_ms();
        s.jpeg = Arc::new(jpeg);
        self.fresh.notify_all();
    }

    /// Next frame after `after`: 8 bytes number, 8 bytes time (f64, ms), then the JPEG. Empty on timeout.
    pub fn frame(&self, after: u64, wait: Duration) -> Vec<u8> {
        let guard = self.slot.lock().unwrap();
        // A new connection starts at 0 again, hence "different" instead of "greater".
        let (g, _) = self.fresh.wait_timeout_while(guard, wait, |s| s.seq == after || s.seq == 0).unwrap();
        if g.seq == after || g.seq == 0 {
            return Vec::new();
        }
        let (seq, t, jpeg) = (g.seq, g.t_ms, g.jpeg.clone());
        drop(g);
        let mut out = Vec::with_capacity(16 + jpeg.len());
        out.extend_from_slice(&seq.to_le_bytes());
        out.extend_from_slice(&t.to_le_bytes());
        out.extend_from_slice(&jpeg);
        out
    }

    /// Evaluates the frames after the last focus click.
    pub fn pull_report(&self) -> Option<String> {
        let (_, v) = self.pull.lock().unwrap().take()?;
        let gap = v.windows(2).map(|w| w[1].0 - w[0].0).max()?;
        let late = v.windows(2).filter(|w| w[1].0 - w[0].0 > 60).count();
        let kb: Vec<String> = v.iter().map(|(_, b)| (b / 1024).to_string()).collect();
        Some(format!("USB: {} frames in 3 s, longest gap {gap} ms, {late} above 60 ms. Sharpness (KB per frame): {}", v.len(), kb.join(" ")))
    }

    /// Time since the last frame, `None` if there has not been one.
    pub fn frame_age(&self) -> Option<Duration> {
        self.meter.lock().unwrap().last.map(|l| l.elapsed())
    }

    /// Restarts the statistics, e.g. after connecting.
    pub fn reset_meter(&self) {
        let mut m = self.meter.lock().unwrap();
        m.gaps = 0;
        m.longest_ms = 0;
        m.frames = 0;
        m.last = None;
        m.window.clear();
    }

    /// State for the interface. The fields are described in docs/API.md.
    pub fn json(&self) -> Value {
        let (fps, frames, gaps, longest, age) = {
            let m = self.meter.lock().unwrap();
            let now = Instant::now();
            let w: Vec<_> = m.window.iter().filter(|t| now - **t < Duration::from_secs(2)).collect();
            let fps = match (w.first(), w.last()) {
                (Some(a), Some(b)) if w.len() > 1 => (w.len() - 1) as f64 / (**b - **a).as_secs_f64().max(0.001),
                _ => 0.0,
            };
            (fps, m.frames, m.gaps, m.longest_ms, m.last.map(|l| l.elapsed().as_millis() as u64))
        };
        let s = self.state.lock().unwrap();
        let mut settings = Map::new();
        for (k, v) in &s.settings {
            settings.insert(
                (*k).into(),
                json!({ "value": v.value, "label": v.label,
                "options": v.options.iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>() }),
            );
        }
        json!({
            "id": self.id, "kind": self.kind, "address": self.address, "name": s.name, "model": s.model,
            "firmware": s.firmware, "status": s.status.key(), "message": s.message, "rec": s.rec,
            "recSince": s.rec_since, "battery": s.battery, "remain": s.remain_s, "settings": settings,
            "format": s.format.as_ref().map(|f| json!({ "fps": f.fps(), "res": f.res, "file": f.file })),
            "fps": (fps * 10.0).round() / 10.0, "frames": frames, "gaps": gaps, "longestGap": longest, "frameAge": age,
        })
    }
}
