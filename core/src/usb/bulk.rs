// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Raw USB pipes of a camera through nusb.
#[cfg(not(target_os = "macos"))]
use super::stream::Direct;
use super::stream::Pipe;
use crate::ptp::TransportError;
use crate::tr;
use nusb::transfer::{Buffer, Bulk, In, Interrupt, Out, TransferError};
use nusb::{Endpoint, ErrorKind, MaybeFuture};
use std::time::Duration;

pub struct Bus {
    out: Endpoint<Bulk, Out>,
    inp: Endpoint<Bulk, In>,
    events: Option<Endpoint<Interrupt, In>>,
    // Keeps the interface claimed as long as the endpoints live.
    _interface: nusb::Interface,
}

pub enum OpenError {
    Busy,
    Other(String),
}

fn fail(e: nusb::Error) -> OpenError {
    if e.kind() == ErrorKind::Busy {
        OpenError::Busy
    } else {
        OpenError::Other(e.to_string())
    }
}

#[cfg(not(target_os = "android"))]
pub fn open(info: &nusb::DeviceInfo) -> Result<Bus, OpenError> {
    claim(info.open().wait().map_err(fail)?)
}

/// Android opens the device after asking the user and hands over the file descriptor.
#[cfg(target_os = "android")]
pub fn open_fd(fd: std::os::fd::OwnedFd) -> Result<Bus, OpenError> {
    claim(nusb::Device::from_fd(fd).wait().map_err(fail)?)
}

/// Every Lumix in tether mode, on Windows only those with the WinUSB driver.
#[cfg(any(target_os = "linux", target_os = "windows"))]
pub fn list() -> Vec<super::hub::Found> {
    use super::hub::{Found, Opener};
    use std::time::Instant;
    let Ok(all) = nusb::list_devices().wait() else { return Vec::new() };
    let mut found = Vec::new();
    for d in all.filter(|d| d.vendor_id() == super::PANASONIC && d.product_id() == super::TETHER) {
        #[cfg(windows)]
        if !d.driver().is_some_and(|n| n.eq_ignore_ascii_case("winusb")) {
            continue;
        }
        let port: Vec<String> = d.port_chain().iter().map(u8::to_string).collect();
        let (key, instance) = (format!("{}-{}", d.bus_id(), port.join(".")), d.device_address().to_string());
        let name = d.product_string().unwrap_or("Lumix").to_string();
        let open: Opener = Box::new(move |cam| {
            // Another program, e.g. the file manager, may hold the camera for a moment.
            let end = Instant::now() + Duration::from_secs(15);
            loop {
                match open(&d) {
                    Ok(bus) => return Ok(Box::new(Direct::open(bus)?)),
                    Err(OpenError::Busy) if Instant::now() < end && !cam.stopping() => std::thread::sleep(Duration::from_millis(500)),
                    Err(e) => return Err(explain(e)),
                }
            }
        });
        found.push(Found { key, instance, name, open });
    }
    found
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "android"))]
pub fn explain(e: OpenError) -> String {
    match e {
        OpenError::Busy => tr!("Another program is holding this camera. Close photo and tethering programs, then reconnect."),
        OpenError::Other(e) => tr!("USB connection failed: {error}", error = e),
    }
}

#[cfg(any(target_os = "linux", target_os = "windows", target_os = "android"))]
impl super::hub::Session for Direct<Bus> {
    fn close(&self) {
        Direct::close(self);
    }
}

fn claim(dev: nusb::Device) -> Result<Bus, OpenError> {
    let number = dev.active_configuration().ok().and_then(|c| c.interface_alt_settings().find(|i| i.class() == 6).map(|i| i.interface_number())).unwrap_or(0);
    let intf = dev.claim_interface(number).wait().map_err(fail)?;
    let (mut o, mut i, mut e) = (None, None, None);
    for ep in intf.descriptor().into_iter().flat_map(|d| d.endpoints().collect::<Vec<_>>()) {
        use nusb::descriptors::TransferType as T;
        use nusb::transfer::Direction as D;
        match (ep.transfer_type(), ep.direction()) {
            (T::Bulk, D::Out) => o = Some(ep.address()),
            (T::Bulk, D::In) => i = Some(ep.address()),
            (T::Interrupt, D::In) => e = Some(ep.address()),
            _ => {}
        }
    }
    let (Some(o), Some(i)) = (o, i) else { return Err(OpenError::Other(tr!("the camera offers no control interface"))) };
    Ok(Bus { out: intf.endpoint(o).map_err(fail)?, inp: intf.endpoint(i).map_err(fail)?, events: e.and_then(|a| intf.endpoint(a).ok()), _interface: intf })
}

fn map(e: TransferError) -> TransportError {
    match e {
        TransferError::Disconnected => TransportError::Gone,
        _ => TransportError::Timeout,
    }
}

impl Bus {
    /// Collect and drop the camera's events so that nothing piles up.
    fn drain(&mut self) {
        let Some(ep) = self.events.as_mut() else { return };
        if ep.pending() > 0 && ep.wait_next_complete(Duration::ZERO).is_none() {
            return;
        }
        let n = ep.max_packet_size();
        let b = ep.allocate(n);
        ep.submit(b);
    }
}

impl Pipe for Bus {
    fn send(&mut self, d: &[u8], timeout: Duration) -> Result<(), TransportError> {
        self.drain();
        let c = self.out.transfer_blocking(Buffer::from(d.to_vec()), timeout);
        if c.status == Err(TransferError::Stall) {
            self.out.clear_halt().wait().ok();
        }
        c.status.map_err(map)?;
        // An exact multiple of the packet size is terminated by an empty packet.
        if d.len().is_multiple_of(self.out.max_packet_size()) {
            self.out.transfer_blocking(Buffer::new(0), timeout).status.map_err(map)?;
        }
        Ok(())
    }

    fn recv(&mut self, timeout: Duration) -> Result<Vec<u8>, TransportError> {
        let b = self.inp.allocate(1 << 20);
        let c = self.inp.transfer_blocking(b, timeout);
        if c.status == Err(TransferError::Stall) {
            self.inp.clear_halt().wait().ok();
        }
        c.status.map_err(map)?;
        Ok(c.buffer.into_vec())
    }
}
