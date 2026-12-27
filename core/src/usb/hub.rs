// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Watches a list of USB cameras and keeps one connection per camera.
//! The platform only says what is plugged in and how to open it.
use crate::camera::{Camera, Status};
use crate::ptp::{self, Transport, TransportError};
use crate::Engine;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::Arc;
use std::time::Duration;

pub trait Session: Transport {
    /// Release the camera. Without it, it hangs at the next start.
    fn close(&self);
}

pub type Opener = Box<dyn FnOnce(&Camera) -> Result<Box<dyn Session>, String> + Send>;

pub struct Found {
    /// Tells cameras apart, e.g. the port. Lumix serial numbers are not reliable for that.
    pub key: String,
    /// Changes when the camera is switched off and on or plugged in again.
    pub instance: String,
    pub name: String,
    pub open: Opener,
}

struct Known {
    instance: String,
    running: Arc<AtomicBool>,
    /// Somebody asked for a new attempt.
    retry: bool,
}

#[derive(Default)]
struct Hub {
    known: HashMap<String, Known>,
}

static RETRY: AtomicBool = AtomicBool::new(false);

pub fn rescan() {
    RETRY.store(true, Ordering::SeqCst);
}

pub fn start(engine: Arc<Engine>, list: impl Fn() -> Vec<Found> + Send + 'static) {
    std::thread::spawn(move || {
        let mut hub = Hub::default();
        loop {
            hub.step(&engine, list(), RETRY.swap(false, Ordering::SeqCst));
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
}

impl Hub {
    /// A finished connection is only opened again when the camera reappears or somebody asks for it.
    fn step(&mut self, engine: &Arc<Engine>, found: Vec<Found>, retry: bool) {
        self.known.values_mut().for_each(|k| k.retry |= retry);
        self.known.retain(|key, k| k.running.load(Ordering::SeqCst) || (!k.retry && found.iter().any(|f| f.key == *key && f.instance == k.instance)));
        for f in found {
            if !self.known.contains_key(&f.key) {
                let running = Arc::new(AtomicBool::new(true));
                self.known.insert(f.key.clone(), Known { instance: f.instance.clone(), running: running.clone(), retry: false });
                attach(engine, f, running);
            }
        }
    }
}

fn attach(engine: &Arc<Engine>, f: Found, running: Arc<AtomicBool>) {
    let address = format!("USB {}", f.key);
    engine.cams.lock().unwrap().retain(|c| c.address != address);
    let (tx, rx) = channel();
    let cam = Camera::new(engine.new_id(), "usb", address, f.name.clone(), tx);
    cam.state.lock().unwrap().model = f.name;
    engine.start(cam, move |cam| {
        match (f.open)(&cam) {
            Ok(session) => {
                ptp::run(&cam, &session, rx);
                session.close();
            }
            Err(m) => cam.set_status(Status::Error, m),
        }
        running.store(false, Ordering::SeqCst);
    });
}

impl Transport for Box<dyn Session> {
    fn exec(&self, op: u16, params: &[u32], out: Option<&[u8]>, timeout: Duration) -> Result<(u16, Vec<u8>), TransportError> {
        (**self).exec(op, params, out, timeout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    static OPENED: AtomicUsize = AtomicUsize::new(0);

    fn cam(key: &str, instance: &str) -> Found {
        let open: Opener = Box::new(|_| {
            OPENED.fetch_add(1, Ordering::SeqCst);
            Err("no".into())
        });
        Found { key: key.into(), instance: instance.into(), name: "DC-TEST".into(), open }
    }

    #[test]
    fn one_connection_per_camera_and_no_retry_on_its_own() {
        let e = Engine::new(std::env::temp_dir().join("dela-hub"));
        let mut h = Hub::default();
        let mut step = |found: Vec<Found>, retry, expected| {
            h.step(&e, found, retry);
            std::thread::sleep(Duration::from_millis(60));
            assert_eq!(OPENED.load(Ordering::SeqCst), expected);
        };
        step(vec![cam("1-1", "a"), cam("1-2", "a")], false, 2);
        assert_eq!(e.cams.lock().unwrap().len(), 2);
        step(vec![cam("1-1", "a"), cam("1-2", "a")], false, 2);
        // Switched off and on: new instance on the same port.
        step(vec![cam("1-1", "b"), cam("1-2", "a")], false, 3);
        step(vec![cam("1-1", "b"), cam("1-2", "a")], true, 5);
        // Unplugged and plugged in again.
        step(vec![cam("1-1", "b")], false, 5);
        step(vec![cam("1-1", "b"), cam("1-2", "a")], false, 6);
        assert_eq!(e.cams.lock().unwrap().len(), 2);
    }
}
