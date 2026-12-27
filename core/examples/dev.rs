// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Development server: runs the interface in a browser instead of the app.
//! cargo run -p dela-core --example dev  →  http://127.0.0.1:8123
use dela_core::{Engine, Reply};
use std::io::{Read, Write};
use std::net::TcpListener;

fn main() {
    let e = Engine::new(std::env::temp_dir().join("dela-dev"));
    let l = TcpListener::bind("127.0.0.1:8123").unwrap();
    println!("http://127.0.0.1:8123");
    for s in l.incoming().flatten() {
        let e = e.clone();
        std::thread::spawn(move || {
            let mut s = s;
            let (mut b, mut c) = (Vec::new(), [0u8; 65536]);
            let (head, at) = loop {
                match s.read(&mut c) {
                    Ok(n) if n > 0 => b.extend_from_slice(&c[..n]),
                    _ => return,
                }
                if let Some(i) = b.windows(4).position(|w| w == b"\r\n\r\n") {
                    break (String::from_utf8_lossy(&b[..i]).into_owned(), i + 4);
                }
            };
            let len: usize = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())).unwrap_or(0);
            while b.len() < at + len {
                match s.read(&mut c) {
                    Ok(n) if n > 0 => b.extend_from_slice(&c[..n]),
                    _ => return,
                }
            }
            let path = head.split_whitespace().nth(1).unwrap_or("/").split('?').next().unwrap().to_string();
            let (code, typ, body) = if let Some(cmd) = path.strip_prefix("/api/") {
                match e.dispatch(cmd, &serde_json::from_slice(&b[at..]).unwrap_or_default()) {
                    Ok(Reply::Json(v)) => (200, "application/json", v.to_string().into_bytes()),
                    Ok(Reply::Bytes(v)) => (200, "application/octet-stream", v),
                    Err(m) => (400, "text/plain; charset=utf-8", m.into_bytes()),
                }
            } else {
                let f = if path == "/" { "/index.html".into() } else { path };
                let t = match f.rsplit('.').next().unwrap() {
                    "js" => "text/javascript",
                    "css" => "text/css",
                    "svg" => "image/svg+xml",
                    _ => "text/html; charset=utf-8",
                };
                match std::fs::read(format!("ui{}", f.replace("..", ""))) {
                    Ok(v) => (200, t, v),
                    Err(_) => (404, "text/plain", vec![]),
                }
            };
            write!(s, "HTTP/1.1 {code} X\r\nContent-Type: {typ}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n", body.len())
                .ok();
            s.write_all(&body).ok();
        });
    }
}
