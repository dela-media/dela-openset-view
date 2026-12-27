// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Lumix over USB (PTP, USB mode "PC (Tether)"). Written from publicly documented
//! measurements on DC-S5M2, DC-S1RM2 and DC-S5, see docs/PROTOCOL.md.
//! Only commands documented there are sent, never firmware, format or power-off commands.
use crate::camera::{now_ms, Camera, Cmd, Format, RecResult, Setting, Status};
use crate::{safety, tr};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

/// Response code: done.
pub const OK: u16 = 0x2001;
/// Response code: the camera is busy, try again shortly.
pub const BUSY: u16 = 0x2019;
/// Our own answer for commands that `safety.rs` does not let through.
const NOT_SUPPORTED: u16 = 0x2005;
const INVALID_PARAMETER: u16 = 0x201D;

/// Why an operation got no answer.
pub enum TransportError {
    /// The device has been unplugged or switched off.
    Gone,
    /// No answer in time; the connection still exists.
    Timeout,
}

/// Way to a USB camera. Every platform has its own, see [`crate::usb`].
pub trait Transport {
    /// One PTP operation: command, up to five parameters, optional data out; returns response code and data.
    fn exec(&self, op: u16, params: &[u32], out: Option<&[u8]>, timeout: Duration) -> Result<(u16, Vec<u8>), TransportError>;
}

/// Command container: u32 length, u16 type 1, u16 operation, u32 transaction (set by macOS itself), parameters.
pub fn command(op: u16, params: &[u32]) -> Vec<u8> {
    let mut d = Vec::with_capacity(12 + params.len() * 4);
    d.extend_from_slice(&(12 + 4 * params.len() as u32).to_le_bytes());
    d.extend_from_slice(&1u16.to_le_bytes());
    d.extend_from_slice(&op.to_le_bytes());
    d.extend_from_slice(&0u32.to_le_bytes());
    for p in params {
        d.extend_from_slice(&p.to_le_bytes());
    }
    d
}

/// Which operations deliver data. Windows wants to know beforehand.
pub fn returns_data(op: u16) -> bool {
    matches!(op, 0x9108 | 0x9401 | 0x9402 | 0x9408 | 0x940A | 0x9414 | 0x9706)
}

/// Response code of a response container, `None` for any other container.
pub fn response_code(d: &[u8]) -> Option<u16> {
    (u16_at(d, 4)? == 3).then(|| u16_at(d, 6)).flatten()
}

fn u16_at(d: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(o..o + 2)?.try_into().ok()?))
}
fn u32_at(d: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?))
}
fn uint(d: &[u8], o: usize, size: usize) -> Option<u32> {
    match size {
        1 => d.get(o).map(|v| *v as u32),
        2 => u16_at(d, o).map(u32::from),
        _ => u32_at(d, o),
    }
}

/// Panasonic data: repeated {u32 id, u32 length, content}.
pub fn member(d: &[u8], code: u32) -> Option<&[u8]> {
    let mut o = 0;
    while let (Some(c), Some(n)) = (u32_at(d, o), u32_at(d, o + 4)) {
        let body = d.get(o + 8..(o + 8).checked_add(n as usize)?)?;
        if c == code {
            return Some(body);
        }
        o += 8 + n as usize;
    }
    None
}

/// Panasonic data with one value of `size` bytes: {u32 id, u32 length, value}.
pub fn encode(code: u32, value: u32, size: u32) -> Vec<u8> {
    let mut d = Vec::new();
    d.extend_from_slice(&code.to_le_bytes());
    d.extend_from_slice(&size.to_le_bytes());
    d.extend_from_slice(&value.to_le_bytes()[..size as usize]);
    d
}

/// Answer to 0x9108: current value and allowed values.
pub fn descriptor(d: &[u8], size: usize) -> Option<(u32, Vec<u32>)> {
    let o = u32_at(d, 4)? as usize * 4 + 8;
    let cur = uint(d, o, size)?;
    let n = u32_at(d, o + size)? as usize;
    if n > 512 {
        return None;
    }
    Some((cur, (0..n).map_while(|i| uint(d, o + size + 4 + i * size, size)).collect()))
}

/// Finds the picture in the answer to 0x9706.
pub fn jpeg_in_frame(d: &[u8]) -> Option<&[u8]> {
    if let Some(o) = member(d, 0x1700_0001).and_then(|b| u32_at(b, 4)) {
        if d.get(o as usize..o as usize + 2) == Some(&[0xFF, 0xD8]) {
            return Some(&d[o as usize..]);
        }
    }
    let i = d.windows(3).position(|w| w == [0xFF, 0xD8, 0xFF])?;
    Some(&d[i..])
}

/// Format numbers are shared between models. The GH5 only gives the number, so we remember the
/// tables of all connected cameras: number → (fps×100, resolution class).
static FORMATS: std::sync::Mutex<std::collections::BTreeMap<u16, (u16, u16)>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
/// Read from real cameras: 00E4 on the GH5 (4K 25p 10 bit), the rest from the table of an S5IIX.
const KNOWN: [(u16, (u16, u16)); 9] = [
    (0x00E4, (2500, 4)),
    (0x01AE, (5994, 4)),
    (0x016E, (2997, 4)),
    (0x00B1, (2997, 4)),
    (0x016F, (2398, 4)),
    (0x00B3, (2398, 4)),
    (0x0012, (5994, 8)),
    (0x0014, (2997, 8)),
    (0x00B4, (2398, 8)),
];

/// Recording format from 0x9408(0x06000010): number (…13), file type (…14) and format table (…1A) with
/// header {count, row length, current number}, rows {number, fps×100, flags, resolution class, codec, Mbit/s …}. Also returns the raw row for the log.
pub fn movie_format(d: &[u8]) -> Option<(Format, String)> {
    let id = member(d, 0x0600_0013).and_then(|b| u16_at(b, 0))?;
    let file = member(d, 0x0600_0014).and_then(|b| u16_at(b, 0)).unwrap_or(0);
    let row = member(d, 0x0600_001A).and_then(|t| {
        let (n, size) = (u16_at(t, 0)? as usize, u16_at(t, 2)? as usize);
        if size >= 14 {
            let mut all = FORMATS.lock().unwrap();
            for r in (0..n).filter_map(|i| t.get(6 + i * size..6 + (i + 1) * size)) {
                if let (Some(id), Some(fps), Some(class)) = (u16_at(r, 0), u16_at(r, 2), u16_at(r, 6)) {
                    all.insert(id, (fps, class));
                }
            }
        }
        (size >= 14).then(|| (0..n).find_map(|i| t.get(6 + i * size..6 + (i + 1) * size).filter(|r| u16_at(r, 0) == Some(id)))).flatten()
    });
    let learned = || FORMATS.lock().unwrap().get(&id).copied().or_else(|| KNOWN.iter().find(|k| k.0 == id).map(|k| k.1));
    let found = row.and_then(|r| u16_at(r, 2).zip(u16_at(r, 6))).or_else(learned);
    let fps100 = found.map(|f| f.0).filter(|v| (2300..=30000).contains(v)).unwrap_or(0) as u32;
    let class = found.map(|f| f.1);
    let res = match class {
        Some(3) => "C4K".into(),
        Some(4) => "4K".into(),
        Some(8) => "FHD".into(),
        Some(c) => tr!("format {number}", number = c),
        // Empty means unknown: show it, but do not report it as a difference.
        None => String::new(),
    };
    let file = match file {
        2 => "MP4",
        3 => "MOV",
        6 => "ProRes",
        7 => "MP4 Lite",
        _ => "",
    }
    .to_string();
    let raw = row.map(|r| r.iter().map(|b| format!("{b:02x}")).collect::<String>()).unwrap_or_else(|| "no row".into());
    Some((Format { fps100, res, file }, format!("no. {id:04X}, row {raw}")))
}

struct Prop {
    key: &'static str,
    group: u32,
    code: u32,
    size: u32,
}

const PROPS: [Prop; 4] = [
    Prop { key: "iso", group: 0x0200_0020, code: 0x0200_0021, size: 4 },
    Prop { key: "shutter", group: 0x0200_0030, code: 0x0200_0031, size: 4 },
    Prop { key: "iris", group: 0x0200_0040, code: 0x0200_0041, size: 2 },
    Prop { key: "wb", group: 0x0200_0050, code: 0x0200_0051, size: 2 },
];

/// English on purpose: the interface translates them, so that a change of language shows at once.
fn label(key: &str, v: u32) -> Option<String> {
    Some(match (key, v) {
        ("iso", 0xFFFF_FFFF) => "Auto".into(),
        ("iso", 0xFFFF_FFFE) => "Auto i".into(),
        ("iso", n) if (25..=409_600).contains(&n) => n.to_string(),
        ("shutter", 0xFFFF_FFFF) => "Bulb".into(),
        ("shutter", 0x0FFF_FFFF | 0x0FFF_FFFE) => "Auto".into(),
        ("shutter", n) if n & 0x8000_0000 != 0 => format!("{} s", trim((n & 0x7FFF_FFFF) as f64 / 1000.0)),
        ("shutter", n) if n >= 1000 => format!("1/{}", trim(n as f64 / 1000.0)),
        ("iris", 0) => "Auto".into(),
        ("iris", n) if (7..=640).contains(&n) => format!("f/{}", trim(n as f64 / 10.0)),
        ("wb", n) => match n {
            2 => "Auto".into(),
            0x8014 => "Auto cool".into(),
            0x8015 => "Auto warm".into(),
            4 => "Daylight".into(),
            0x8008 => "Cloudy".into(),
            0x800F => "Shade".into(),
            6 => "Incandescent".into(),
            5 => "Fluorescent".into(),
            7 => "Flash".into(),
            0x800B..=0x800E => format!("White {}", n - 0x800A),
            0x8010..=0x8013 => format!("Kelvin {}", n - 0x800F),
            _ => return None,
        },
        _ => return None,
    })
}

fn trim(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

struct Usb<'a, T: Transport> {
    t: &'a T,
    cam: &'a Camera,
    /// Original AF area, restored when disconnecting.
    af_area: Option<u32>,
    /// The camera accepted no point with this area, so do not search again on every click.
    af_refused: Option<u32>,
}

const SHORT: Duration = Duration::from_secs(3);

impl<T: Transport> Usb<'_, T> {
    /// The only way to the camera. Commands that are not on the list are never sent.
    fn exec(&self, op: u16, params: &[u32], out: Option<&[u8]>) -> Result<(u16, Vec<u8>), TransportError> {
        if !safety::usb_allowed(op, params) {
            return Ok((NOT_SUPPORTED, Vec::new()));
        }
        self.t.exec(op, params, out, SHORT)
    }

    fn op(&self, op: u16, params: &[u32]) -> Result<(u16, Vec<u8>), TransportError> {
        self.exec(op, params, None)
    }

    fn read(&self, op: u16, group: u32, code: u32) -> Option<Vec<u8>> {
        let (c, d) = self.op(op, &[group]).ok()?;
        (c == OK).then(|| member(&d, code).map(<[u8]>::to_vec)).flatten()
    }

    fn write(&self, op: u16, param: u32, data: &[u8]) -> Result<(), String> {
        for attempt in 0..4 {
            match self.exec(op, &[param], Some(data)) {
                Ok((OK, _)) => return Ok(()),
                // Shortly after a change the camera rejects commands for a moment.
                Ok((BUSY | INVALID_PARAMETER, _)) if attempt < 3 => {
                    // The picture keeps running while we wait.
                    let end = Instant::now() + Duration::from_millis(300);
                    while Instant::now() < end {
                        if self.pull().is_err() {
                            return Err(tr!("No answer from the camera"));
                        }
                    }
                }
                Ok((c, _)) => return Err(tr!("The camera refuses ({code})", code = format!("0x{c:04X}"))),
                Err(_) => return Err(tr!("No answer from the camera")),
            }
        }
        Err(tr!("The camera refuses"))
    }

    /// Fetches one live view frame. Short pause if the camera has none right now.
    fn pull(&self) -> Result<(), TransportError> {
        match self.op(0x9706, &[])? {
            (OK, d) => match jpeg_in_frame(&d) {
                Some(j) => self.cam.push_frame(j.to_vec()),
                None => thread::sleep(Duration::from_millis(15)),
            },
            _ => thread::sleep(Duration::from_millis(20)),
        }
        Ok(())
    }

    /// Reads all known value groups three times, one second apart, and reports what changes.
    fn scan(&self) -> Result<Vec<String>, String> {
        if self.cam.is_rec() {
            return Err(tr!("Not while recording"));
        }
        let step = |op: u16, base: u32, n: u32| (1..=n).map(move |i| (op, base + i * 0x10));
        let codes: Vec<(u16, u32)> = step(0x9402, 0x0200_0000, 0x2F)
            .chain(step(0x9408, 0x0600_0000, 0x2F))
            .chain(step(0x940A, 0x0800_0000, 0x0F))
            .chain(step(0x9414, 0x1200_0000, 0x0F))
            .chain(step(0x9414, 0x1201_0000, 0x0F))
            .chain(step(0x9414, 0x1600_0000, 4))
            .chain([(0x9414, 0x15C0_0010), (0x9401, 0x0100_0010)])
            .collect();
        let mut seen: Vec<(u16, u32, Vec<Vec<u8>>)> = Vec::new();
        let mut heads: Vec<Vec<u8>> = Vec::new();
        let mut timeouts = 0;
        for pass in 0..3 {
            let start = Instant::now();
            // Head of the live view frame: everything before the JPEG.
            if let Ok((OK, d)) = self.op(0x9706, &[]) {
                if let Some(i) = d.windows(3).position(|w| w == [0xFF, 0xD8, 0xFF]) {
                    heads.push(d[..i].to_vec());
                }
            }
            for &(op, code) in &codes {
                if pass > 0 && !seen.iter().any(|s| s.0 == op && s.1 == code) {
                    continue;
                }
                match self.op(op, &[code]) {
                    Ok((OK, d)) => match seen.iter_mut().find(|s| s.0 == op && s.1 == code) {
                        Some(s) => s.2.push(d),
                        None => seen.push((op, code, vec![d])),
                    },
                    Ok(_) => {}
                    Err(TransportError::Gone) => return Err(tr!("USB connection lost")),
                    Err(TransportError::Timeout) => {
                        timeouts += 1;
                        if timeouts > 1 {
                            return Err(tr!("Stopped, the camera does not answer to {code}", code = format!("{op:04X}/{code:08X}")));
                        }
                    }
                }
            }
            while start.elapsed() < Duration::from_millis(1200) {
                self.pull().ok();
            }
        }
        seen.push((0x9706, 0, heads));
        let hex = |d: &[u8]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let mut out = vec![format!(
            "Timecode search: {} groups read: {}",
            seen.len(),
            seen.iter().map(|s| format!("{:04X}/{:08X}:{}", s.0, s.1, s.2.first().map_or(0, Vec::len))).collect::<Vec<_>>().join(" ")
        )];
        for (op, code, v) in &seen {
            let n = v.iter().map(Vec::len).min().unwrap_or(0);
            let mut runs: Vec<(usize, usize)> = Vec::new();
            for i in (0..n).filter(|i| v.iter().any(|d| d[*i] != v[0][*i])) {
                match runs.last_mut() {
                    Some(r) if i <= r.1 + 4 => r.1 = i,
                    _ => runs.push((i, i)),
                }
            }
            if !runs.is_empty() {
                let t: Vec<String> = runs
                    .iter()
                    .take(12)
                    .map(|(a, b)| {
                        let b = (*b + 1).min(a + 24);
                        format!("@{a}: {}", v.iter().map(|d| hex(&d[*a..b])).collect::<Vec<_>>().join(" > "))
                    })
                    .collect();
                out.push(format!("Changing {op:04X}/{code:08X} ({} places): {}", runs.len(), t.join("  ")));
            }
        }
        Ok(out)
    }

    fn choose_size(&self) {
        let Some(b) = self.read(0x9414, 0x0D80_0012, 0x0D80_0012) else { return };
        let n = u16_at(&b, 0).unwrap_or(0) as usize;
        // Largest picture the camera offers: {height, width, KB, fps}
        if let Some(e) = (0..n).filter_map(|i| b.get(4 + i * 8..12 + i * 8)).max_by_key(|e| u16_at(e, 2)) {
            let mut d = 0x0D80_0011u32.to_le_bytes().to_vec();
            d.extend_from_slice(&8u32.to_le_bytes());
            d.extend_from_slice(e);
            self.write(0x9415, 0x0D80_0011, &d).ok();
        }
    }

    fn setting(&self, p: &Prop, with_options: bool) {
        let Some(v) = self.read(0x9402, p.group, p.code).and_then(|b| uint(&b, 0, p.size as usize)) else { return };
        let known = self.cam.state.lock().unwrap().settings.iter().find(|(k, _)| *k == p.key).map(|(_, s)| s.options.clone()).unwrap_or_default();
        let options = if with_options || known.is_empty() {
            self.op(0x9108, &[p.code])
                .ok()
                .filter(|r| r.0 == OK)
                .and_then(|r| descriptor(&r.1, p.size as usize))
                .map(|(_, a)| a.into_iter().filter_map(|x| Some((x.to_string(), label(p.key, x)?))).collect())
                .unwrap_or(known)
        } else {
            known
        };
        self.cam.put_setting(p.key, Setting { value: v.to_string(), label: label(p.key, v).unwrap_or_else(|| format!("0x{v:X}")), options });
    }

    fn rec_state(&self) {
        if let Some(v) = self.read(0x9414, 0x1200_0013, 0x1200_0013).and_then(|b| u16_at(&b, 0)) {
            self.cam.set_rec(v == 1);
        }
    }

    fn format(&self) {
        let Some((f, raw)) = self.op(0x9408, &[0x0600_0010]).ok().filter(|r| r.0 == OK).and_then(|r| movie_format(&r.1)) else { return };
        let old = self.cam.state.lock().unwrap().format.replace(f.clone());
        if old.as_ref() != Some(&f) {
            self.cam.notes.lock().unwrap().push(format!("{} {} {} {} ({raw})", tr!("Recording format"), f.fps(), f.res, f.file));
        }
    }

    fn supply(&self) {
        let remain = self.read(0x9414, 0x1200_0012, 0x1200_0012).and_then(|b| u32_at(&b, 0)).filter(|v| *v < 999 * 3600).map(u64::from);
        let batt = self.read(0x9414, 0x1600_0010, 0x1600_0011).and_then(|b| u32_at(&b, 0)).filter(|v| *v <= 100);
        let mut s = self.cam.state.lock().unwrap();
        s.remain_s = remain;
        if let Some(b) = batt {
            s.battery = format!("{b} %");
        }
    }

    fn rec(&self, on: bool, at: Instant) -> RecResult {
        thread::sleep(at.saturating_duration_since(Instant::now()));
        let sent = now_ms();
        let r = self.op(0x940C, &[if on { 0x0700_0011 } else { 0x0700_0012 }]);
        let acked = now_ms();
        let fail = |message: String| RecResult { ok: false, message, sent, acked: 0.0, confirmed: None };
        match r {
            Ok((OK, _)) => {}
            Ok((BUSY, _)) => return fail(tr!("The camera is busy right now")),
            Ok((c, _)) => return fail(tr!("The camera refuses ({code}). Check video mode and memory card.", code = format!("0x{c:04X}"))),
            Err(_) => return fail(tr!("No answer from the camera")),
        }
        let end = Instant::now() + Duration::from_secs(if on { 4 } else { 7 });
        while Instant::now() < end {
            if self.read(0x9414, 0x1200_0013, 0x1200_0013).and_then(|b| u16_at(&b, 0)).is_some_and(|v| (v == 1) == on) {
                self.cam.set_rec(on);
                return RecResult { ok: true, message: String::new(), sent, acked, confirmed: Some(now_ms()) };
            }
            // Keep the picture running while waiting for the confirmation.
            if self.pull().is_err() {
                break;
            }
        }
        RecResult { ok: false, message: tr!("The camera acknowledged, but its recording state does not match"), sent, acked, confirmed: None }
    }

    /// Writes once, without retry. Returns the response code.
    fn code(&self, op: u16, param: u32, data: Option<&[u8]>) -> Result<u16, String> {
        self.exec(op, &[param], data).map(|r| r.0).map_err(|_| tr!("No answer from the camera"))
    }

    fn set_area(&self, area: u32) -> Result<bool, String> {
        let c = self.code(0x9403, 0x0200_0072, Some(&encode(0x0200_0072, area, 2)))?;
        // Give the camera a moment, the picture keeps running.
        let end = Instant::now() + Duration::from_millis(200);
        while Instant::now() < end {
            self.pull().map_err(|_| tr!("No answer from the camera"))?;
        }
        Ok(c == OK)
    }

    /// Sets the AF point. Two spellings are documented: LUMIX Tether on the S5II (A1, then A4)
    /// and the one of the S5 (26). Only the camera can tell which one applies and whether the AF area fits.
    fn aim(&self, x: u16, y: u16, trace: &mut String) -> Result<bool, String> {
        let block = |code: u32, v: &[u16]| {
            let mut d = code.to_le_bytes().to_vec();
            d.extend_from_slice(&(v.len() as u32 * 2).to_le_bytes());
            v.iter().for_each(|n| d.extend_from_slice(&n.to_le_bytes()));
            d
        };
        let a1 = self.code(0x9416, 0x0300_00A1, Some(&block(0x0300_00A1, &[x, y])))?;
        *trace += &format!(" A1={a1:04X}");
        if a1 == OK {
            let a4 = self.code(0x9416, 0x0300_00A4, Some(&block(0x0300_00A4, &[])))?;
            *trace += &format!(" A4={a4:04X}");
            return Ok(true);
        }
        let s5 = self.code(0x9416, 0x0300_0026, Some(&block(0x0300_0026, &[x, y, 1])))?;
        *trace += &format!(" 26={s5:04X}");
        Ok(s5 == OK)
    }

    /// Video: only move the focus point, the camera's continuous AF follows (smoothly, also while recording).
    /// `once` additionally triggers single AF, which equals the half-pressed shutter button.
    fn touch_af(&mut self, x: f32, y: f32, once: bool) -> Result<(), String> {
        let get = |code| self.read(0x9402, 0x0200_0070, code).and_then(|b| u16_at(&b, 0)).map(u32::from);
        let mode = get(0x0200_0071);
        if mode == Some(3) {
            return Err(tr!("The camera is set to manual focus"));
        }
        let area = get(0x0200_0072).ok_or_else(|| tr!("AF area not readable"))?;
        let offered = self.op(0x9108, &[0x0200_0072]).ok().filter(|r| r.0 == OK).and_then(|r| descriptor(&r.1, 2)).map(|d| d.1).unwrap_or_default();
        let mut trace = format!("AF mode {mode:?}, area {area}, offered {offered:?};");
        let p = |v: f32| ((v * 1000.0).round() as i32).clamp(20, 980) as u16;
        let mut done = false;
        if self.af_refused != Some(area) {
            // First with the selected area. Others only when not recording and only those the camera offers.
            let mut areas = vec![area];
            if !self.cam.is_rec() {
                areas.extend(offered.iter().copied().filter(|a| *a != area).take(16));
            }
            for a in areas {
                if a != area && !self.set_area(a)? {
                    trace += &format!(" [{a} refused]");
                    continue;
                }
                trace += &format!(" [{a}]");
                if self.aim(p(x), p(y), &mut trace)? {
                    if a != area {
                        self.af_area.get_or_insert(area);
                    }
                    done = true;
                    break;
                }
            }
            if !done && !self.cam.is_rec() {
                self.set_area(area)?;
                self.af_refused = Some(area);
            }
        }
        if let Some(b) = self.read(0x9402, 0x0200_01D0, 0x0200_01D1) {
            let v: Vec<u16> = (0..4).filter_map(|i| u16_at(&b, i * 2)).collect();
            trace += &format!(" target {},{} frame {v:?}", p(x), p(y));
        }
        let mut go = OK;
        if once {
            go = self.code(0x9405, 0x0300_0024, None)?;
            trace += &format!(" single AF={go:04X}");
        }
        *self.cam.trace.lock().unwrap() = trace;
        match (done, go == OK) {
            (true, true) => Ok(()),
            (false, _) => Err(tr!("The camera accepts no focus point in this AF area")),
            _ => Err(tr!("Single AF not triggered ({code})", code = format!("0x{go:04X}"))),
        }
    }
}

/// Runs a USB connection until it ends, then switches live view off and says goodbye.
pub fn run<T: Transport>(cam: &Camera, t: &T, rx: Receiver<Cmd>) {
    let mut u = Usb { t, cam, af_area: None, af_refused: None };
    let end = session(&mut u, rx);
    if let Some(a) = u.af_area {
        u.write(0x9403, 0x0200_0072, &encode(0x0200_0072, a, 2)).ok();
    }
    u.op(0x9412, &[0x0D00_0011]).ok();
    u.op(0x9103, &[0x0001_0001]).ok();
    cam.set_rec(false);
    match end {
        Ok(()) => cam.set_status(Status::Off, tr!("Disconnected")),
        Err(m) => cam.set_status(Status::Error, m),
    }
}

fn session<T: Transport>(u: &mut Usb<T>, rx: Receiver<Cmd>) -> Result<(), String> {
    let cam = u.cam;
    match u.op(0x9102, &[0x0001_0001]) {
        Ok(_) => {}
        Err(_) => return Err(tr!("The camera does not answer. Is the USB mode set to \"PC (Tether)\"?")),
    }
    u.choose_size();
    match u.op(0x9412, &[0x0D00_0010]) {
        Ok((OK, _)) => {}
        Ok((c, _)) => return Err(tr!("No live view ({code}). Set the USB mode to \"PC (Tether)\" and reconnect.", code = format!("0x{c:04X}"))),
        Err(_) => return Err(tr!("The camera does not answer to live view")),
    }
    thread::sleep(Duration::from_millis(200));
    PROPS.iter().for_each(|p| u.setting(p, true));
    u.rec_state();
    u.supply();
    u.format();
    cam.reset_meter();
    cam.set_status(Status::Ready, tr!("Connected"));
    // Only one query between two frames, otherwise the live view stutters.
    let (mut next_poll, mut turn) = (Instant::now(), 0usize);
    let mut timeouts = 0;
    loop {
        if cam.stopping() {
            return Ok(());
        }
        match rx.try_recv() {
            Ok(Cmd::Rec { on, at, reply }) => {
                reply.send(u.rec(on, at)).ok();
            }
            Ok(Cmd::Set { key, value, reply }) => {
                let prop = PROPS.iter().find(|p| p.key == key);
                let r = match (prop, value.parse::<u32>()) {
                    (Some(p), Ok(v)) => {
                        // The camera acknowledges nonsense values with OK too, so check first.
                        let allowed = cam.state.lock().unwrap().settings.iter().any(|(k, s)| *k == p.key && s.options.iter().any(|(o, _)| *o == value));
                        if allowed {
                            u.write(0x9403, p.code, &encode(p.code, v, p.size))
                        } else {
                            Err(tr!("The camera does not offer this value"))
                        }
                    }
                    _ => Err(tr!("Unknown setting")),
                };
                if let Some(p) = prop {
                    u.setting(p, false);
                }
                reply.send(r).ok();
            }
            Ok(Cmd::Af { x, y, once, reply }) => {
                reply.send(u.touch_af(x, y, once)).ok();
            }
            Ok(Cmd::Unlock) => {}
            Ok(Cmd::Scan { reply }) => {
                reply.send(u.scan()).ok();
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => return Ok(()),
        }
        if Instant::now() >= next_poll {
            next_poll = Instant::now() + Duration::from_millis(350);
            match turn % 20 {
                n if n % 2 == 0 => u.rec_state(),
                9 => u.supply(),
                19 => u.format(),
                n => u.setting(&PROPS[n % 10 / 2], false),
            }
            turn += 1;
        }
        match u.pull() {
            Ok(()) => {
                if timeouts > 0 {
                    timeouts = 0;
                    cam.set_status(Status::Ready, tr!("Connected"));
                }
            }
            Err(TransportError::Gone) => return Err(tr!("USB connection lost")),
            Err(TransportError::Timeout) => {
                timeouts += 1;
                cam.set_status(Status::Silent, tr!("The camera does not answer"));
                if timeouts > 4 {
                    return Err(tr!("The camera no longer answers. Check the cable and reconnect."));
                }
            }
        }
        // Asking for repeated frames without a pause loads the camera for nothing.
        if cam.frame_age().is_some_and(|a| a > Duration::from_secs(5)) && cam.status() == Status::Ready {
            cam.set_status(Status::Ready, tr!("Connected, but no picture (camera in the menu or in playback?)"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeState {
        rec: bool,
        iso: u32,
        log: Vec<(u16, Vec<u32>, Vec<u8>)>,
        area: u32,
    }
    struct Fake(Mutex<FakeState>);

    fn desc(code: u32, cur: u32, allowed: &[u32], size: usize) -> Vec<u8> {
        let mut d = code.to_le_bytes().to_vec();
        d.extend(2u32.to_le_bytes());
        d.extend([0; 8]);
        d.extend(&cur.to_le_bytes()[..size]);
        d.extend((allowed.len() as u32).to_le_bytes());
        for a in allowed {
            d.extend(&a.to_le_bytes()[..size]);
        }
        d
    }

    impl Transport for Fake {
        fn exec(&self, op: u16, p: &[u32], out: Option<&[u8]>, _: Duration) -> Result<(u16, Vec<u8>), TransportError> {
            let mut s = self.0.lock().unwrap();
            if op != 0x9706 {
                s.log.push((op, p.to_vec(), out.unwrap_or(&[]).to_vec()));
            }
            let d = match (op, p.first().copied().unwrap_or(0)) {
                (0x9414, 0x1200_0013) => encode(0x1200_0013, s.rec as u32, 2),
                (0x9414, 0x0D80_0012) => {
                    let mut b = vec![0x12, 0, 0x80, 0x0D, 20, 0, 0, 0, 2, 0, 8, 0];
                    for v in [480u16, 640, 32, 30, 960, 1280, 450, 30] {
                        b.extend(v.to_le_bytes());
                    }
                    b
                }
                (0x9402, 0x0200_0020) => encode(0x0200_0021, s.iso, 4),
                (0x9402, 0x0200_0070) => [encode(0x0200_0071, 4, 2), encode(0x0200_0072, s.area, 2)].concat(),
                (0x9108, 0x0200_0072) => desc(0x0200_0072, s.area, &[17, 5, 1], 2),
                (0x9416, 0x0300_00A1) if s.area == 1 => vec![],
                (0x9416, 0x0300_00A1 | 0x0300_0026) => return Ok((INVALID_PARAMETER, vec![])),
                (0x9108, 0x0200_0021) => desc(0x0200_0021, s.iso, &[0xFFFF_FFFF, 400, 640], 4),
                (0x9403, 0x0200_0021) => {
                    s.iso = u32_at(out.unwrap(), 8).unwrap();
                    vec![]
                }
                (0x9403, 0x0200_0072) => {
                    s.area = u16_at(out.unwrap(), 8).unwrap() as u32;
                    vec![]
                }
                (0x940C, v) => {
                    s.rec = v == 0x0700_0011;
                    vec![]
                }
                (0x9706, _) => {
                    thread::sleep(Duration::from_millis(5));
                    let mut b = encode(0x1700_0001, 0, 4);
                    b.truncate(8);
                    b[4] = 8;
                    b.extend([1, 0, 1, 0, 24, 0, 0, 0]);
                    b.extend([0; 8]);
                    b.extend([0xFF, 0xD8, 0xFF, 1]);
                    b
                }
                _ => vec![],
            };
            Ok((OK, d))
        }
    }

    #[test]
    fn usb_sequence_with_a_fake_camera() {
        let (tx, rx) = channel();
        let cam = Camera::new(1, "usb", "USB".into(), "Test".into(), tx.clone());
        let fake = std::sync::Arc::new(Fake(Mutex::new(FakeState { iso: 400, area: 17, ..Default::default() })));
        let h = {
            let (c, f) = (cam.clone(), fake.clone());
            thread::spawn(move || run(&c, &*f, rx))
        };
        assert_eq!(&cam.frame(0, Duration::from_secs(3))[16..18], &[0xFF, 0xD8]);
        let (a, b) = channel();
        tx.send(Cmd::Rec { on: true, at: Instant::now(), reply: a }).ok();
        assert!(b.recv_timeout(Duration::from_secs(3)).unwrap().ok && cam.is_rec());
        let set = |v: &str| {
            let (a, b) = channel();
            tx.send(Cmd::Set { key: "iso".into(), value: v.into(), reply: a }).ok();
            b.recv_timeout(Duration::from_secs(3)).unwrap()
        };
        assert!(set("640").is_ok() && set("12345").is_err());
        assert_eq!(fake.0.lock().unwrap().iso, 640);
        let af = |once| {
            let (a, b) = channel();
            tx.send(Cmd::Af { x: 0.5, y: 0.25, once, reply: a }).ok();
            b.recv_timeout(Duration::from_secs(5)).unwrap()
        };
        assert!(af(false).is_err());
        assert_eq!(fake.0.lock().unwrap().area, 17, "AF area stays while recording");
        let (a, b) = channel();
        tx.send(Cmd::Rec { on: false, at: Instant::now(), reply: a }).ok();
        assert!(b.recv_timeout(Duration::from_secs(3)).unwrap().ok && !cam.is_rec());
        assert_eq!(af(false), Ok(()));
        assert!(!fake.0.lock().unwrap().log.iter().any(|l| l.0 == 0x9405), "a click does not trigger photo AF");
        assert_eq!(af(true), Ok(()));
        assert!(fake.0.lock().unwrap().log.iter().any(|l| l.0 == 0x9405));
        assert_eq!(fake.0.lock().unwrap().area, 1);
        cam.stop.store(true, std::sync::atomic::Ordering::Relaxed);
        h.join().unwrap();
        let s = fake.0.lock().unwrap();
        assert_eq!(s.area, 17, "the AF area is restored");
        let aim = s.log.iter().rfind(|l| l.0 == 0x9416 && l.1 == [0x0300_00A1]).unwrap();
        assert_eq!(aim.2, [0xA1, 0, 0, 3, 4, 0, 0, 0, 0xF4, 1, 0xFA, 0]);
        assert!(s.log.iter().any(|l| l.0 == 0x9416 && l.2 == [0xA4, 0, 0, 3, 0, 0, 0, 0]));
        let size = s.log.iter().find(|l| l.0 == 0x9415).unwrap();
        assert_eq!(u16_at(&size.2, 10), Some(1280));
        assert!(s.log.iter().any(|l| l.0 == 0x9412 && l.1 == [0x0D00_0011]), "live view is switched off");
    }

    #[test]
    fn recording_format() {
        let hex = |s: &str| (0..s.len() / 2).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<_>>();
        // Row 0x0348 of an S1RII (MP4 Lite, 25p), as documented by the project anamorphic-monitor-for-lumix.
        let row = hex("48034803C40900801D001001320000000100000001000100");
        let table = [&[1u8, 0, 24, 0][..], &row, &[0, 0]].concat();
        let tlv = |c: u32, b: &[u8]| [&c.to_le_bytes()[..], &(b.len() as u32).to_le_bytes(), b].concat();
        let d = [tlv(0x0600_0013, &[0x48, 3]), tlv(0x0600_0014, &[7, 0]), tlv(0x0600_001A, &table)].concat();
        let (f, _) = movie_format(&d).unwrap();
        assert_eq!((f.fps().as_str(), f.res.as_str(), f.file.as_str()), ("25p", "format 29", "MP4 Lite"));
        assert_eq!(Format { fps100: 2997, ..Default::default() }.fps(), "29.97p");
        assert!(movie_format(&[]).is_none());
        // GH5: number only, no table.
        let f = movie_format(&[tlv(0x0600_0013, &[0xE4, 0]), tlv(0x0600_0014, &[3, 0])].concat()).unwrap().0;
        assert_eq!((f.fps().as_str(), f.res.as_str(), f.file.as_str()), ("25p", "4K", "MOV"));
        // A foreign number another camera has already named, and an unknown one.
        assert_eq!(movie_format(&tlv(0x0600_0013, &[0x48, 3])).unwrap().0.fps(), "25p");
        assert_eq!(movie_format(&tlv(0x0600_0013, &[0xFE, 0x7F])).unwrap().0, Format::default());
    }

    #[test]
    fn containers_and_labels() {
        assert_eq!(command(0x9412, &[0x0D00_0010]), [0x10, 0, 0, 0, 1, 0, 0x12, 0x94, 0, 0, 0, 0, 0x10, 0, 0, 0x0D]);
        assert_eq!(response_code(&[12, 0, 0, 0, 3, 0, 1, 0x20, 0, 0, 0, 0]), Some(OK));
        assert_eq!(label("shutter", 160_000).as_deref(), Some("1/160"));
        assert_eq!(label("iris", 37).as_deref(), Some("f/3.7"));
        assert_eq!(label("iso", 0xFFFF_FFFF).as_deref(), Some("Auto"));
        assert!(member(&[1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF], 1).is_none());
    }
}
