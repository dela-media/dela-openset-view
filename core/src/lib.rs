// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Core of dela OpenSet View. It knows nothing about the interface: every
//! platform talks to it through [`Engine::dispatch`].
#![warn(missing_docs)]

pub mod camera;
pub mod engine;
pub mod http;
pub mod i18n;
mod power;
pub mod ptp;
pub mod safety;
pub mod sim;
pub mod usb;
pub mod wifi;

pub use engine::{Engine, Reply};
