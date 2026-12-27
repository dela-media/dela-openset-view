// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! USB access, one way per platform. All of them end in [`crate::ptp::Transport`]; what is said to
//! the camera is the same everywhere and lives in `ptp.rs`.
//!
//! | Platform | Way | File |
//! |---|---|---|
//! | macOS | ImageCaptureCore, from the second Lumix on raw USB | `apple.rs`, `bulk.rs` |
//! | iPadOS, iOS | ImageCaptureCore | `apple.rs` |
//! | Windows | Windows Portable Devices, or raw USB if WinUSB is installed | `wpd.rs`, `bulk.rs` |
//! | Linux | raw USB | `bulk.rs` |
//! | Android | raw USB on a connection opened by Android | `android.rs`, `bulk.rs` |
use crate::Engine;
use std::sync::Arc;

#[cfg(target_os = "android")]
pub mod android;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod apple;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows", target_os = "android"))]
mod bulk;
#[cfg(any(target_os = "linux", target_os = "windows", target_os = "android", test))]
// On a Mac only the tests need it.
#[cfg_attr(any(target_os = "macos", target_os = "ios"), allow(dead_code))]
mod hub;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows", target_os = "android", test))]
// On iPhone and iPad only the tests need it.
#[cfg_attr(target_os = "ios", allow(dead_code))]
mod stream;
#[cfg(windows)]
mod wpd;

/// Manufacturer number of Panasonic on USB.
pub const PANASONIC: u16 = 0x04DA;
/// Product number of every Lumix in USB mode "PC (Tether)".
pub const TETHER: u16 = 0x2382;

/// Starts the USB search. Call once at program start. Android starts it with `android::start`.
pub fn start(engine: Arc<Engine>) {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    apple::start(engine);
    #[cfg(target_os = "linux")]
    hub::start(engine, bulk::list);
    #[cfg(windows)]
    hub::start(engine, || {
        let mut all = bulk::list();
        all.extend(wpd::list());
        all
    });
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "linux", windows)))]
    drop(engine);
}

/// Reconnects all plugged-in cameras without an active connection.
pub fn rescan() {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    apple::rescan();
    #[cfg(any(target_os = "linux", windows, target_os = "android"))]
    hub::rescan();
}
