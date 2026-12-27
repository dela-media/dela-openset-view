// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Protects the cameras. Every single request to a camera passes through here, no matter who wrote
//! the calling code. A wrong command can freeze a Lumix until the battery is pulled, end a running
//! recording or occupy the camera until it is switched off and on again.
//!
//! Do not relax these rules without a documented measurement on a real camera, see docs/PROTOCOL.md.
use crate::wifi::tag;
use std::time::{Duration, Instant};

/// USB: the only operations and targets that may be sent. Everything else is refused, above all
/// firmware, card formatting and power (0x9406, 0x940D, 0x9606, 0x9607).
pub fn usb_allowed(op: u16, params: &[u32]) -> bool {
    let p = params.first().copied().unwrap_or(0);
    match op {
        // Session of the PTP standard, session of Panasonic, live view frame
        0x1002 | 0x1003 | 0x9102 | 0x9103 | 0x9706 => true,
        // Reading only
        0x9108 | 0x9401 | 0x9402 | 0x9408 | 0x940A | 0x9414 => true,
        // Writing: ISO, shutter, iris, white balance, AF area
        0x9403 => matches!(p, 0x0200_0021 | 0x0200_0031 | 0x0200_0041 | 0x0200_0051 | 0x0200_0072),
        // Single AF
        0x9405 => p == 0x0300_0024,
        // Start and stop recording
        0x940C => matches!(p, 0x0700_0011 | 0x0700_0012),
        // Live view on and off
        0x9412 => matches!(p, 0x0D00_0010 | 0x0D00_0011),
        // Size of the live view
        0x9415 => p == 0x0D80_0011,
        // Focus point
        0x9416 => matches!(p, 0x0300_00A1 | 0x0300_00A4 | 0x0300_0026),
        _ => false,
    }
}

/// How long a "not recording" from the camera may be trusted.
const FRESH: Duration = Duration::from_secs(5);
/// Shortest distance between two `startstream`.
const STREAM_GAP: Duration = Duration::from_secs(8);

/// Why a request was not sent.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Blocked {
    /// The camera said err_busy. Silence until somebody has looked at it.
    Busy,
    /// The request would endanger the camera or a recording.
    Dangerous,
}

/// Wi-Fi: remembers what the camera said last and refuses requests that do not fit.
#[derive(Default)]
pub struct WifiGuard {
    /// When the camera last reported that it is not recording.
    idle: Option<Instant>,
    stream: Option<Instant>,
    refused: bool,
    busy: bool,
}

impl WifiGuard {
    /// Before sending. `query` is everything after `/cam.cgi?`.
    pub fn check(&mut self, query: &str, now: Instant) -> Result<(), Blocked> {
        let get = |key: &str| query.split('&').find_map(|p| p.strip_prefix(key)?.strip_prefix('=')).unwrap_or("");
        let mode = get("mode");
        if self.busy && mode != "getstate" {
            return Err(Blocked::Busy);
        }
        let ok = match mode {
            "getstate" | "stopstream" => true,
            "getsetting" => true,
            "getinfo" => get("type") == "lens",
            "accctrl" => !self.refused && matches!(get("type"), "req_acc_g" | "req_acc_e" | "req_acc"),
            "camctrl" => get("type") == "touch",
            "setsetting" => matches!(get("type"), "iso" | "shtrspeed" | "focal" | "whitebalance"),
            "startstream" => self.stream.is_none_or(|t| now.saturating_duration_since(t) >= STREAM_GAP),
            "camcmd" => match get("value") {
                "video_recstart" | "video_recstop" => true,
                "recmode" => self.idle.is_some_and(|t| now.saturating_duration_since(t) <= FRESH),
                _ => false,
            },
            _ => false,
        };
        if !ok {
            return Err(Blocked::Dangerous);
        }
        match (mode, get("value")) {
            ("startstream", _) => self.stream = Some(now),
            // From here on the camera may be recording until it says otherwise.
            ("camcmd", "video_recstart") => self.idle = None,
            _ => {}
        }
        Ok(())
    }

    /// After every answer.
    pub fn seen(&mut self, query: &str, body: &str, now: Instant) {
        if body.contains("err_user_refused") {
            self.refused = true;
        }
        if body.contains("err_busy") {
            self.busy = true;
        }
        if query.starts_with("mode=getstate") {
            let is = |name: &str, value: &str| tag(name, body).as_deref() == Some(value);
            // In playback the cameras leave out `rec` altogether (measured on GH6 and S5IIX).
            let idle = is("rec", "off") || (is("cammode", "play") && !body.contains("<rec"));
            self.idle = (is("result", "ok") && idle).then_some(now);
        }
    }

    /// The camera rejects everything: silence until somebody has looked at it.
    pub fn latch(&mut self) {
        self.busy = true;
    }

    /// Somebody has looked at the camera.
    pub fn release(&mut self) {
        self.busy = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OFF: &str = "<result>ok</result><rec>off</rec>";
    const ON: &str = "<result>ok</result><rec>on</rec>";

    #[test]
    fn usb_only_known_commands() {
        for op in [0x9406, 0x940D, 0x9606, 0x9607, 0x100B, 0x100F, 0x1010, 0x1016, 0x9404] {
            assert!(!usb_allowed(op, &[]), "{op:04X}");
        }
        assert!(usb_allowed(0x940C, &[0x0700_0011]) && !usb_allowed(0x940C, &[0x0700_0013]));
        assert!(usb_allowed(0x9403, &[0x0200_0021]) && !usb_allowed(0x9403, &[0x0200_0099]));
    }

    #[test]
    fn recmode_only_when_provably_idle() {
        let (mut g, t) = (WifiGuard::default(), Instant::now());
        let recmode = "mode=camcmd&value=recmode";
        assert_eq!(g.check(recmode, t), Err(Blocked::Dangerous), "state unknown");
        g.seen("mode=getstate", ON, t);
        assert_eq!(g.check(recmode, t), Err(Blocked::Dangerous), "recording");
        g.seen("mode=getstate", OFF, t);
        assert_eq!(g.check(recmode, t), Ok(()));
        assert_eq!(g.check(recmode, t + Duration::from_secs(6)), Err(Blocked::Dangerous), "state too old");
        g.check("mode=camcmd&value=video_recstart", t).unwrap();
        assert_eq!(g.check(recmode, t), Err(Blocked::Dangerous), "just started");
        g.seen("mode=getstate", OFF, t);
        g.seen("mode=getstate", "", t);
        assert_eq!(g.check(recmode, t), Err(Blocked::Dangerous), "unreadable answer");
    }

    #[test]
    fn missing_rec_field_only_counts_in_playback() {
        let t = Instant::now();
        let recmode = "mode=camcmd&value=recmode";
        let mut g = WifiGuard::default();
        for (body, allowed) in [
            // Word for word from GH6 and S5IIX, 27 Dec 2026.
            ("<camrply><result>ok</result><state><batt>5/5</batt><batt_per>-1</batt_per><cammode>play</cammode><play>stop</play></state></camrply>", true),
            ("<result>ok</result>\n<rec> off </rec><cammode>rec</cammode>", true),
            ("<result>ok</result><rec> on </rec><cammode>play</cammode>", false),
            ("<result>ok</result><rec></rec><cammode>play</cammode>", false),
            ("<result>ok</result><rec/><cammode>play</cammode>", false),
            ("<result>ok</result><cammode>rec</cammode>", false),
            ("<cammode>play</cammode>", false),
            ("", false),
        ] {
            g.seen("mode=getstate", body, t);
            assert_eq!(g.check(recmode, t).is_ok(), allowed, "{body}");
        }
    }

    #[test]
    fn no_second_startstream_within_eight_seconds() {
        let (mut g, t) = (WifiGuard::default(), Instant::now());
        assert_eq!(g.check("mode=startstream&value=1", t), Ok(()));
        g.check("mode=stopstream", t).unwrap();
        assert_eq!(g.check("mode=startstream&value=1", t + Duration::from_secs(7)), Err(Blocked::Dangerous));
        assert_eq!(g.check("mode=startstream&value=1", t + Duration::from_secs(9)), Ok(()));
    }

    #[test]
    fn silence_after_busy_and_no_knocking_after_refusal() {
        let (mut g, t) = (WifiGuard::default(), Instant::now());
        g.seen("mode=setsetting&type=iso&value=800", "<result>err_busy</result>", t);
        assert_eq!(g.check("mode=stopstream", t), Err(Blocked::Busy));
        assert_eq!(g.check("mode=getstate", t), Ok(()));
        g.release();
        assert_eq!(g.check("mode=stopstream", t), Ok(()));
        g.seen("mode=accctrl&type=req_acc_e", "err_user_refused", t);
        assert_eq!(g.check("mode=accctrl&type=req_acc_e&value=1", t), Err(Blocked::Dangerous));
    }

    #[test]
    fn wifi_only_known_commands() {
        let (mut g, t) = (WifiGuard::default(), Instant::now());
        for q in ["mode=camcmd&value=poweroff", "mode=camcmd&value=capture", "mode=setsetting&type=pasm&value=1", "mode=format", "", "mode=camcmd"] {
            assert_eq!(g.check(q, t), Err(Blocked::Dangerous), "{q}");
        }
    }
}
