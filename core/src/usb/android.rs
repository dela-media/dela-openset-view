// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Android: the app shell asks the user for permission, opens the camera through `UsbManager` and
//! hands over the file descriptor. From there on it is the same raw USB as on Linux.
use super::hub::{self, Found, Opener};
use super::stream::Direct;
use super::{bulk, PANASONIC, TETHER};
use crate::Engine;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::sync::Arc;

/// A USB device as Android describes it.
pub struct Device {
    /// Path of the device, e.g. "/dev/bus/usb/001/004". Changes with every connection.
    pub path: String,
    /// Product name of the camera.
    pub name: String,
    /// USB manufacturer number.
    pub vendor: u16,
    /// USB product number.
    pub product: u16,
}

/// What the app shell has to provide.
pub trait Host: Send + Sync + 'static {
    /// All USB devices plugged in right now.
    fn list(&self) -> Vec<Device>;
    /// Blocks until the user has answered. The descriptor stays open until [`Host::close`].
    fn open(&self, path: &str) -> Result<i32, String>;
    /// Closes the connection opened with [`Host::open`].
    fn close(&self, path: &str);
}

struct Session<H: Host> {
    direct: Direct<bulk::Bus>,
    host: Arc<H>,
    path: String,
}

impl<H: Host> crate::ptp::Transport for Session<H> {
    fn exec(&self, op: u16, params: &[u32], out: Option<&[u8]>, timeout: std::time::Duration) -> Result<(u16, Vec<u8>), crate::ptp::TransportError> {
        self.direct.exec(op, params, out, timeout)
    }
}

impl<H: Host> hub::Session for Session<H> {
    fn close(&self) {
        self.direct.close();
        self.host.close(&self.path);
    }
}

/// Starts the USB search. The app shell calls it once and provides access to `UsbManager`.
pub fn start<H: Host>(engine: Arc<Engine>, host: H) {
    let host = Arc::new(host);
    hub::start(engine, move || {
        let lumix = host.list().into_iter().filter(|d| d.vendor == PANASONIC && d.product == TETHER);
        lumix
            .map(|d| {
                let (host, path) = (host.clone(), d.path.clone());
                let open: Opener = Box::new(move |_| {
                    let fd = host.open(&path)?;
                    // SAFETY: the app shell keeps the descriptor open until `close`; we work on a copy.
                    let own: OwnedFd = unsafe { BorrowedFd::borrow_raw(fd) }.try_clone_to_owned().map_err(|e| e.to_string())?;
                    let direct = bulk::open_fd(own).map_err(bulk::explain).and_then(Direct::open);
                    match direct {
                        Ok(direct) => Ok(Box::new(Session { direct, host, path })),
                        Err(e) => {
                            host.close(&path);
                            Err(e)
                        }
                    }
                });
                Found { key: d.path.clone(), instance: d.path, name: d.name, open }
            })
            .collect()
    });
}
