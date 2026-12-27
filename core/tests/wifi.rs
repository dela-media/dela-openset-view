// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Runs the real Wi-Fi path (HTTP + UDP) against simulated cameras.
use dela_core::sim::SimCamera;
use dela_core::{Engine, Reply};
use serde_json::{json, Value};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant};

fn call(e: &Arc<Engine>, c: &str, a: Value) -> Result<Value, String> {
    match e.dispatch(c, &a)? {
        Reply::Json(v) => Ok(v),
        Reply::Bytes(b) => Ok(json!(b.len())),
    }
}

fn wait(e: &Arc<Engine>, secs: u64, f: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + Duration::from_secs(secs);
    loop {
        let s = call(e, "status", json!({})).unwrap();
        if f(&s) {
            return s;
        }
        assert!(Instant::now() < end, "timed out: {s:#}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The tests run side by side. A test that measures times runs alone, otherwise it measures how busy the computer is.
static TURN: RwLock<()> = RwLock::new(());

fn together() -> RwLockReadGuard<'static, ()> {
    TURN.read().unwrap_or_else(PoisonError::into_inner)
}

fn alone() -> RwLockWriteGuard<'static, ()> {
    TURN.write().unwrap_or_else(PoisonError::into_inner)
}

/// Simulated cameras that check at the end of every test whether a camera rule was broken.
struct Cameras(Vec<SimCamera>);

impl std::ops::Deref for Cameras {
    type Target = [SimCamera];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for Cameras {
    fn drop(&mut self) {
        if std::thread::panicking() {
            return;
        }
        for c in &self.0 {
            let i = c.inner.lock().unwrap();
            assert!(!i.frozen, "{}: a real camera would be frozen now", c.name);
            assert!(i.violations.is_empty(), "{}: {:#?}", c.name, i.violations);
        }
    }
}

fn setup(n: usize) -> (Arc<Engine>, Cameras, Vec<u64>) {
    let dir = std::env::temp_dir().join(format!("dela-test-{}-{:?}", std::process::id(), std::thread::current().id()));
    let e = Engine::new(dir);
    let sims: Vec<_> = (0..n).map(|i| SimCamera::start(["DC-S5M2X", "DC-GH6", "DC-GH5", "DC-S9"][i], i).unwrap()).collect();
    let ids = sims.iter().map(|s| call(&e, "connect", json!({ "address": s.address() })).unwrap()["id"].as_u64().unwrap()).collect();
    wait(&e, 25, |s| s["cams"].as_array().unwrap().iter().all(|c| c["status"] == "ready" && c["fps"].as_f64().unwrap() > 20.0));
    (e, Cameras(sims), ids)
}

#[test]
fn four_cameras_record_together() {
    let _turn = alone();
    let (e, sims, ids) = setup(4);
    let r = call(&e, "rec", json!({ "ids": ids, "on": true })).unwrap();
    assert!(r["cams"].as_array().unwrap().iter().all(|c| c["ok"] == true), "{r:#}");
    let s = wait(&e, 3, |s| s["cams"].as_array().unwrap().iter().all(|c| c["rec"] == true));
    assert_eq!(s["takes"].as_array().unwrap().len(), 4);
    // The app decides when the commands leave. When the answers come depends on the camera, and here on how busy the computer is:
    // measured on Windows, 25 starts: sent within 23 ms, answered after 70 to 260 ms.
    let sent: Vec<f64> = s["takes"].as_array().unwrap().iter().map(|t| t["sent"].as_f64().unwrap()).collect();
    let spread = sent.iter().cloned().fold(f64::MIN, f64::max) - sent.iter().cloned().fold(f64::MAX, f64::min);
    assert!(spread < 100.0, "the start commands left {spread} ms apart: {sent:?}");
    // A second start must not trigger a new recording.
    call(&e, "rec", json!({ "ids": ids, "on": true })).unwrap();
    assert!(call(&e, "disconnect", json!({ "id": ids[0] })).is_err(), "disconnecting during REC has to be refused");
    // Longer than the session limit of 12 s: the sign of life keeps it open.
    std::thread::sleep(Duration::from_secs(14));
    wait(&e, 1, |s| s["cams"].as_array().unwrap().iter().all(|c| c["rec"] == true && c["fps"].as_f64().unwrap() > 20.0));
    let r = call(&e, "rec", json!({ "ids": ids, "on": false })).unwrap();
    assert!(r["cams"].as_array().unwrap().iter().all(|c| c["ok"] == true), "{r:#}");
    for s in sims.iter() {
        let i = s.inner.lock().unwrap();
        assert!(!i.frozen && i.rec_starts == 1);
    }
    let p = call(&e, "export", json!({})).unwrap()["path"].as_str().unwrap().to_string();
    let csv = std::fs::read_to_string(p).unwrap();
    assert!(csv.lines().filter(|l| l.starts_with("1;")).count() == 4, "{csv}");
}

#[test]
fn settings_and_iris() {
    let _turn = together();
    let (e, sims, ids) = setup(2);
    call(&e, "set", json!({ "id": ids[0], "key": "iso", "value": "1600" })).unwrap();
    let s = wait(&e, 3, |s| s["cams"][1]["settings"]["iris"]["label"] == "f/4");
    assert_eq!(s["cams"][0]["settings"]["iso"]["label"], "1600");
    assert_eq!(s["cams"][0]["settings"]["shutter"]["label"], "1/50");
    // GH6: iris read only, S5IIX: adjustable.
    assert!(s["cams"][1]["settings"]["iris"]["options"].as_array().unwrap().is_empty());
    assert!(!s["cams"][0]["settings"]["iris"]["options"].as_array().unwrap().is_empty());
    call(&e, "af", json!({ "id": ids[0], "x": 0.4, "y": 0.3 })).unwrap();
    drop(sims);
}

#[test]
fn radio_gap_while_recording() {
    let _turn = together();
    let (e, sims, ids) = setup(1);
    call(&e, "rec", json!({ "ids": ids, "on": true })).unwrap();
    sims[0].inner.lock().unwrap().silent = true;
    let s = wait(&e, 12, |s| s["cams"][0]["status"] == "silent");
    assert_eq!(s["cams"][0]["rec"], true, "the REC display stays");
    sims[0].inner.lock().unwrap().silent = false;
    // Only pairing again would end the recording, and that must not happen on its own.
    std::thread::sleep(Duration::from_secs(5));
    let i = sims[0].inner.lock().unwrap();
    assert!(i.rec && !i.frozen && i.rec_starts == 1);
}

#[test]
fn quitting_while_recording_keeps_the_recording() {
    let _turn = together();
    let (e, sims, ids) = setup(2);
    call(&e, "rec", json!({ "ids": [ids[0]], "on": true })).unwrap();
    e.shutdown();
    std::thread::sleep(Duration::from_millis(500));
    assert!(sims[0].inner.lock().unwrap().rec);
}

#[test]
fn refusal_on_the_camera_ends_the_attempt() {
    let _turn = together();
    let e = Engine::new(std::env::temp_dir().join("dela-refuse"));
    let sims = Cameras(vec![SimCamera::start("DC-GH6", 1).unwrap()]);
    sims[0].inner.lock().unwrap().refuse = true;
    call(&e, "connect", json!({ "address": sims[0].address() })).unwrap();
    wait(&e, 10, |s| s["cams"][0]["status"] == "error");
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(call(&e, "status", json!({})).unwrap()["cams"][0]["status"], "error");
}

#[test]
fn err_busy_locks_until_released() {
    let _turn = together();
    let (e, sims, ids) = setup(1);
    sims[0].inner.lock().unwrap().busy_once = true;
    assert!(call(&e, "set", json!({ "id": ids[0], "key": "iso", "value": "800" })).is_err());
    wait(&e, 1, |s| s["cams"][0]["status"] == "locked");
    let r = call(&e, "rec", json!({ "ids": ids, "on": true })).unwrap();
    assert_eq!(r["cams"][0]["ok"], false);
    assert_eq!(sims[0].inner.lock().unwrap().rec_starts, 0);
    sims[0].attend();
    call(&e, "unlock", json!({ "id": ids[0] })).unwrap();
    wait(&e, 3, |s| s["cams"][0]["status"] == "ready");
    assert_eq!(call(&e, "rec", json!({ "ids": ids, "on": true })).unwrap()["cams"][0]["ok"], true);
}

/// Seen on a real GH6 in the home network: the change to recording mode takes longer than 6 s.
fn connects_with_slow_switch(seconds: u64) {
    let e = Engine::new(std::env::temp_dir().join(format!("dela-slow-{seconds}")));
    let sims = Cameras(vec![SimCamera::start("DC-GH6", 1).unwrap()]);
    sims[0].inner.lock().unwrap().slow_switch = Duration::from_secs(seconds);
    call(&e, "connect", json!({ "address": sims[0].address() })).unwrap();
    wait(&e, 50, |s| {
        assert_ne!(s["cams"][0]["status"], "error", "{s:#}");
        s["cams"][0]["status"] == "ready" && s["cams"][0]["fps"].as_f64().unwrap() > 20.0
    });
}

#[test]
fn slow_change_to_recording_mode() {
    let _turn = together();
    connects_with_slow_switch(8);
}

/// Busy without a change of mode: no further command, and a message for the person at the camera.
#[test]
fn busy_during_connecting_is_not_pushed() {
    let _turn = together();
    let e = Engine::new(std::env::temp_dir().join("dela-busy-connect"));
    let sims = Cameras(vec![SimCamera::start("DC-S5M2X", 1).unwrap()]);
    sims[0].inner.lock().unwrap().busy_once = true;
    call(&e, "connect", json!({ "address": sims[0].address() })).unwrap();
    wait(&e, 60, |s| s["cams"][0]["status"] == "error");
}

/// Seen on GH6 and S5IIX: `recmode` is rejected, then everything is. One try, then silence.
#[test]
fn sleeping_camera_is_left_alone() {
    let _turn = together();
    let e = Engine::new(std::env::temp_dir().join("dela-asleep"));
    let sims = Cameras(vec![SimCamera::start("DC-GH6", 1).unwrap()]);
    sims[0].inner.lock().unwrap().asleep = true;
    call(&e, "connect", json!({ "address": sims[0].address() })).unwrap();
    let s = wait(&e, 20, |s| s["cams"][0]["status"] == "error");
    assert_eq!(s["events"].to_string().matches("recmode").count(), 1, "{s:#}");
    assert!(s["cams"][0]["message"].as_str().unwrap().contains("asleep"), "{s:#}");
}

/// If the camera is unclear about whether it records, the app sends nothing and says so.
#[test]
fn unclear_rec_field() {
    let _turn = together();
    let e = Engine::new(std::env::temp_dir().join("dela-odd-rec"));
    let sims = Cameras(vec![SimCamera::start("DC-GH6", 1).unwrap()]);
    sims[0].inner.lock().unwrap().odd_rec = true;
    call(&e, "connect", json!({ "address": sims[0].address() })).unwrap();
    let s = wait(&e, 30, |s| s["cams"][0]["status"] == "error");
    assert!(s["events"].to_string().contains("playback:"), "{s:#}");
}

/// An older body without a readable description still has to connect, a newer one explains why not.
#[test]
fn camera_without_description() {
    let _turn = together();
    let e = Engine::new(std::env::temp_dir().join("dela-no-description"));
    let sims = Cameras(vec![SimCamera::start("DC-GH5", 0).unwrap(), SimCamera::start("DC-GH6", 1).unwrap()]);
    for s in sims.iter() {
        s.inner.lock().unwrap().no_description = true;
        call(&e, "connect", json!({ "address": s.address() })).unwrap();
    }
    wait(&e, 30, |s| s["cams"][0]["status"] == "ready" && s["cams"][0]["fps"].as_f64().unwrap() > 20.0 && s["cams"][1]["status"] == "error");
}
