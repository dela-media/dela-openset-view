// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Connects the camera core with Android's `UsbManager`, see `android/…/LumixUsbPlugin.kt`.
#![cfg(target_os = "android")]
use dela_core::usb::android::{self, Device, Host};
use dela_core::Engine;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::Runtime;

#[derive(Serialize)]
struct Path<'a> {
    path: &'a str,
}

#[derive(Deserialize)]
struct Item {
    path: String,
    name: String,
    vendor: u16,
    product: u16,
}

#[derive(Deserialize)]
struct List {
    devices: Vec<Item>,
}

#[derive(Deserialize)]
struct Opened {
    fd: i32,
}

struct Phone<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> Host for Phone<R> {
    fn list(&self) -> Vec<Device> {
        let l: List = self.0.run_mobile_plugin("list", ()).unwrap_or(List { devices: Vec::new() });
        l.devices.into_iter().map(|d| Device { path: d.path, name: d.name, vendor: d.vendor, product: d.product }).collect()
    }

    fn open(&self, path: &str) -> Result<i32, String> {
        self.0.run_mobile_plugin::<Opened>("open", Path { path }).map(|o| o.fd).map_err(|e| e.to_string())
    }

    fn close(&self, path: &str) {
        self.0.run_mobile_plugin::<()>("close", Path { path }).ok();
    }
}

/// Starts the USB search as soon as the app is ready.
pub fn init<R: Runtime>(engine: Arc<Engine>) -> TauriPlugin<R> {
    Builder::new("lumix-usb")
        .setup(move |_, api| {
            let handle = api.register_android_plugin("com.delamedia.lumixusb", "LumixUsbPlugin")?;
            android::start(engine, Phone(handle));
            Ok(())
        })
        .build()
}
