// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Small HTTP/1.1 client for cam.cgi: one call, one connection, hard deadline.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

/// Why a request got no usable answer.
#[derive(Debug, Clone, PartialEq)]
pub enum HttpError {
    /// No answer (radio gap, deadline, camera off).
    Unreachable(String),
    /// Something answered, but not with HTTP.
    Malformed(String),
}

/// Sends a GET request and returns status code and body. `timeout` covers the whole call.
pub fn get(host: &str, port: u16, path: &str, headers: &[(&str, &str)], timeout: Duration) -> Result<(u16, String), HttpError> {
    let gone = |e: std::io::Error| HttpError::Unreachable(e.to_string());
    let deadline = Instant::now() + timeout;
    let addr: SocketAddr = (host, port).to_socket_addrs().map_err(gone)?.next().ok_or_else(|| HttpError::Unreachable("unknown address".into()))?;
    let mut s = TcpStream::connect_timeout(&addr, timeout).map_err(gone)?;
    s.set_nodelay(true).ok();
    s.set_write_timeout(Some(timeout)).ok();
    let mut req = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nAccept: */*\r\n");
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    s.write_all(req.as_bytes()).map_err(gone)?;

    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 16384];
    loop {
        if let Some(done) = complete(&buf) {
            return done;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(HttpError::Unreachable("timed out".into()));
        }
        s.set_read_timeout(Some(left)).ok();
        match s.read(&mut chunk) {
            Ok(0) => return finish(&buf),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) => return Err(gone(e)),
        }
        if buf.len() > 4_000_000 {
            return Err(HttpError::Malformed("answer too large".into()));
        }
    }
}

fn split(buf: &[u8]) -> Option<(String, &[u8])> {
    let i = buf.windows(4).position(|w| w == b"\r\n\r\n")?;
    Some((String::from_utf8_lossy(&buf[..i]).into_owned(), &buf[i + 4..]))
}

fn header<'a>(head: &'a str, name: &str) -> Option<&'a str> {
    head.lines().skip(1).find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
    })
}

fn status(head: &str) -> Result<u16, HttpError> {
    head.split_whitespace().nth(1).and_then(|s| s.parse().ok()).ok_or_else(|| HttpError::Malformed(head.lines().next().unwrap_or("").into()))
}

/// Is the answer complete before the connection ends, judging by Content-Length?
fn complete(buf: &[u8]) -> Option<Result<(u16, String), HttpError>> {
    let (head, body) = split(buf)?;
    let len: usize = header(&head, "content-length")?.parse().ok()?;
    (body.len() >= len).then(|| Ok((status(&head)?, String::from_utf8_lossy(&body[..len]).into_owned())))
}

fn finish(buf: &[u8]) -> Result<(u16, String), HttpError> {
    let (head, body) = split(buf).ok_or_else(|| HttpError::Malformed("answer without header".into()))?;
    let chunked = header(&head, "transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked"));
    let body = if chunked { dechunk(body) } else { body.to_vec() };
    Ok((status(&head)?, String::from_utf8_lossy(&body).into_owned()))
}

fn dechunk(mut b: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(i) = b.windows(2).position(|w| w == b"\r\n") {
        let size = std::str::from_utf8(&b[..i]).ok().and_then(|s| usize::from_str_radix(s.split(';').next().unwrap_or("").trim(), 16).ok()).unwrap_or(0);
        if size == 0 || i + 2 + size > b.len() {
            break;
        }
        out.extend_from_slice(&b[i + 2..i + 2 + size]);
        b = b.get(i + 2 + size + 2..).unwrap_or(&[]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chunked_and_content_length() {
        let r = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nabcd\r\n2\r\nef\r\n0\r\n\r\n";
        assert_eq!(finish(r).unwrap(), (200, "abcdef".into()));
        assert!(complete(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nabc").is_none());
        assert_eq!(complete(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nabc").unwrap().unwrap().1, "abc");
    }
}
