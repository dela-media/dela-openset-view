// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Keeps the system from slowing the app down while a camera is connected.
//!
//! A precaution, no measured fault: a Lumix ends the session if it hears nothing for 12 s, and
//! macOS may slow down apps whose window is covered ("App Nap") or fall asleep when idle.

/// Lives in the worker thread of a camera; ends with it.
pub struct Awake {
    #[cfg(target_os = "macos")]
    token: objc2::rc::Retained<objc2::runtime::ProtocolObject<dyn objc2::runtime::NSObjectProtocol>>,
}

impl Awake {
    #[cfg(target_os = "macos")]
    pub fn new() -> Self {
        use objc2_foundation::{ns_string, NSActivityOptions, NSProcessInfo};
        // Also keeps the computer from falling asleep on its own; the display may still turn off.
        let options = NSActivityOptions::UserInitiated | NSActivityOptions::LatencyCritical;
        Self { token: NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, ns_string!("Camera connected")) }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn new() -> Self {
        Self {}
    }
}

impl Default for Awake {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(target_os = "macos")]
impl Drop for Awake {
    fn drop(&mut self) {
        // SAFETY: the token comes from beginActivityWithOptions and is given back exactly once.
        unsafe { objc2_foundation::NSProcessInfo::processInfo().endActivity(&self.token) };
    }
}
