// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! App shell for all platforms: window, folder for logs and LUTs, orderly goodbye to the cameras.
use dela_core::{Engine, Reply};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tauri::{ipc::Response, AppHandle, Manager, RunEvent, State};
use tauri_plugin_opener::OpenerExt;

type Core<'a> = State<'a, Arc<Engine>>;

/// The only pages the app opens, always in the system browser.
const PAGES: [(&str, &str); 2] = [("home", "https://dela-media.com"), ("source", env!("CARGO_PKG_REPOSITORY"))];
/// Folder in "Movies" or "Videos", and its name before version 0.2.
const FOLDER: &str = "dela OpenSet View";
const OLD_FOLDER: &str = "dela Monitor";

async fn call(core: Arc<Engine>, cmd: String, args: Value) -> Result<Reply, String> {
    // Camera calls wait for answers, so never on the main thread.
    tauri::async_runtime::spawn_blocking(move || core.dispatch(&cmd, &args)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn api(app: AppHandle, core: Core<'_>, cmd: String, args: Value) -> Result<Value, String> {
    match cmd.as_str() {
        "open" => {
            let page = PAGES.iter().find(|p| args["page"] == p.0).ok_or("unknown page")?;
            return app.opener().open_url(page.1, None::<&str>).map(|_| json!({})).map_err(|e| e.to_string());
        }
        "reveal" => {
            #[cfg(desktop)]
            app.opener().reveal_item_in_dir(args["path"].as_str().unwrap_or("")).map_err(|e| e.to_string())?;
            return Ok(json!({}));
        }
        _ => {}
    }
    match call(core.inner().clone(), cmd, args).await? {
        Reply::Json(v) => Ok(v),
        Reply::Bytes(_) => Err("wrong call".into()),
    }
}

#[tauri::command]
async fn bytes(core: Core<'_>, cmd: String, args: Value) -> Result<Response, String> {
    match call(core.inner().clone(), cmd, args).await? {
        Reply::Bytes(b) => Ok(Response::new(b)),
        Reply::Json(_) => Err("wrong call".into()),
    }
}

/// Computers: "Movies"/"Videos". Phones: the app's own documents, on iOS visible in the Files app.
fn data_dir(app: &AppHandle) -> tauri::Result<PathBuf> {
    let p = app.path();
    #[cfg(mobile)]
    let dir = p.document_dir().or_else(|_| p.app_data_dir())?;
    #[cfg(desktop)]
    let dir = {
        let base = p.video_dir().or_else(|_| p.app_data_dir())?;
        let (new, old) = (base.join(FOLDER), base.join(OLD_FOLDER));
        // Take LUTs and logs of the first versions along.
        if old.is_dir() && !new.exists() && std::fs::rename(&old, &new).is_err() {
            old
        } else {
            new
        }
    };
    #[cfg(mobile)]
    let _ = (FOLDER, OLD_FOLDER);
    Ok(dir)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let quitting = AtomicBool::new(false);
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![api, bytes])
        .setup(|app| {
            let engine = Engine::new(data_dir(app.handle())?);
            #[cfg(target_os = "android")]
            app.handle().plugin(tauri_plugin_lumix_usb::init(engine.clone()))?;
            #[cfg(not(target_os = "android"))]
            dela_core::usb::start(engine.clone());
            app.manage(engine);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(move |app, event| {
            if let RunEvent::ExitRequested { api, code: None, .. } = event {
                // Release the cameras properly, otherwise their session stays occupied.
                api.prevent_exit();
                if !quitting.swap(true, Ordering::Relaxed) {
                    let (app, engine) = (app.clone(), app.state::<Arc<Engine>>().inner().clone());
                    std::thread::spawn(move || {
                        engine.shutdown();
                        app.exit(0);
                    });
                }
            }
        });
}
