// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
fn main() {
    tauri_plugin::Builder::new(&[]).android_path("android").build();
}
