// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! PTP containers over raw USB pipes, for platforms (and cases) without a system camera service.
//! On the Mac it is needed from the second Lumix on: Apple builds the device id from the first 16
//! characters of the serial number. They are all "0" on Lumix, so macOS takes two cameras for one.
use crate::ptp::{self, Transport, TransportError};
use crate::tr;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Bulk pipes of one camera.
pub trait Pipe {
    fn send(&mut self, d: &[u8], timeout: Duration) -> Result<(), TransportError>;
    /// One transfer, ends with a short packet. Empty is allowed.
    fn recv(&mut self, timeout: Duration) -> Result<Vec<u8>, TransportError>;
}

struct Stream<P> {
    pipe: P,
    id: u32,
    rest: Vec<u8>,
}

impl<P: Pipe> Stream<P> {
    fn container(&mut self, end: Instant) -> Result<(u16, u16, u32, Vec<u8>), TransportError> {
        loop {
            if self.rest.len() >= 12 {
                let r = &self.rest;
                let len = u32::from_le_bytes([r[0], r[1], r[2], r[3]]) as usize;
                if !(12..=64 << 20).contains(&len) {
                    self.rest.clear();
                    return Err(TransportError::Timeout);
                }
                if r.len() >= len {
                    let kind = u16::from_le_bytes([r[4], r[5]]);
                    let code = u16::from_le_bytes([r[6], r[7]]);
                    let id = u32::from_le_bytes([r[8], r[9], r[10], r[11]]);
                    let tail = self.rest.split_off(len);
                    let mut c = std::mem::replace(&mut self.rest, tail);
                    c.drain(..12);
                    return Ok((kind, code, id, c));
                }
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(TransportError::Timeout);
            }
            let d = self.pipe.recv(left)?;
            self.rest.extend_from_slice(&d);
        }
    }

    fn exec(&mut self, op: u16, params: &[u32], out: Option<&[u8]>, timeout: Duration) -> Result<(u16, Vec<u8>), TransportError> {
        let end = Instant::now() + timeout;
        // OpenSession runs outside of a session and carries number 0.
        let id = if op == 0x1002 {
            0
        } else {
            self.id += 1;
            self.id
        };
        let mut c = ptp::command(op, params);
        c[8..12].copy_from_slice(&id.to_le_bytes());
        self.pipe.send(&c, timeout)?;
        if let Some(d) = out {
            let mut c = Vec::with_capacity(12 + d.len());
            c.extend_from_slice(&(12 + d.len() as u32).to_le_bytes());
            c.extend_from_slice(&2u16.to_le_bytes());
            c.extend_from_slice(&op.to_le_bytes());
            c.extend_from_slice(&id.to_le_bytes());
            c.extend_from_slice(d);
            self.pipe.send(&c, timeout)?;
        }
        let mut data = Vec::new();
        loop {
            match self.container(end)? {
                // Skip leftovers of an earlier operation that timed out.
                (_, _, i, _) if i != id => {}
                (2, _, _, d) => data = d,
                (3, code, _, _) => return Ok((code, data)),
                _ => {}
            }
        }
    }
}

pub struct Direct<P>(Mutex<Stream<P>>);

impl<P: Pipe> Direct<P> {
    /// Opens the session. 0x201E: there already is one, which works just as well.
    pub fn open(pipe: P) -> Result<Self, String> {
        let mut s = Stream { pipe, id: 0, rest: Vec::new() };
        // Collect leftovers of a broken connection, otherwise the camera waits for their end.
        for _ in 0..16 {
            if s.pipe.recv(Duration::from_millis(150)).is_err() {
                break;
            }
        }
        let mut answer = s.exec(0x1002, &[1], None, Duration::from_secs(3));
        if matches!(answer, Err(TransportError::Timeout)) {
            answer = s.exec(0x1002, &[1], None, Duration::from_secs(5));
        }
        match answer {
            Ok((ptp::OK | 0x201E, _)) => Ok(Self(Mutex::new(s))),
            Ok((c, _)) => Err(tr!("The camera does not accept the connection ({code})", code = format!("0x{c:04X}"))),
            Err(TransportError::Gone) => Err(tr!("USB connection lost")),
            Err(TransportError::Timeout) => Err(tr!("The camera does not answer. Switch the camera off and on again.")),
        }
    }

    /// Closes the session of the PTP standard.
    pub fn close(&self) {
        self.0.lock().unwrap().exec(0x1003, &[], None, Duration::from_secs(2)).ok();
    }
}

impl<P: Pipe> Transport for Direct<P> {
    fn exec(&self, op: u16, params: &[u32], out: Option<&[u8]>, timeout: Duration) -> Result<(u16, Vec<u8>), TransportError> {
        self.0.lock().unwrap().exec(op, params, out, timeout)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct Fake {
        sent: Vec<Vec<u8>>,
        answers: VecDeque<Vec<u8>>,
        old: u8,
    }
    impl Pipe for Fake {
        fn send(&mut self, d: &[u8], _: Duration) -> Result<(), TransportError> {
            self.sent.push(d.to_vec());
            Ok(())
        }
        fn recv(&mut self, _: Duration) -> Result<Vec<u8>, TransportError> {
            // Before the first command there are only leftovers of an old connection.
            if self.sent.is_empty() {
                return if self.old > 0 {
                    self.old -= 1;
                    Ok(vec![9; 40])
                } else {
                    Err(TransportError::Timeout)
                };
            }
            self.answers.pop_front().ok_or(TransportError::Timeout)
        }
    }
    fn box_(kind: u16, code: u16, id: u32, d: &[u8]) -> Vec<u8> {
        [&(12 + d.len() as u32).to_le_bytes()[..], &kind.to_le_bytes(), &code.to_le_bytes(), &id.to_le_bytes(), d].concat()
    }

    #[test]
    fn splits_containers_and_skips_leftovers() {
        let mut f = Fake { sent: vec![], answers: VecDeque::new(), old: 2 };
        f.answers.push_back(box_(3, 0x2001, 0, &[]));
        // Answer of an old operation, then data in two pieces, the second one glued to the answer.
        f.answers.push_back(box_(3, 0x2019, 99, &[]));
        let (d, a) = (box_(2, 0x9706, 1, &[7; 100]), box_(3, 0x2001, 1, &[]));
        f.answers.push_back(d[..64].to_vec());
        f.answers.push_back([&d[64..], &a[..]].concat());
        f.answers.push_back(box_(3, 0x201D, 2, &[]));
        let Ok(t) = Direct::open(f) else { panic!() };
        let Ok((c, d)) = t.exec(0x9706, &[], None, Duration::from_secs(1)) else { panic!() };
        assert_eq!((c, d), (0x2001, vec![7; 100]));
        let Ok((c, _)) = t.exec(0x9403, &[5], Some(&[1, 2, 3]), Duration::from_secs(1)) else { panic!() };
        assert_eq!(c, 0x201D);
        assert!(matches!(t.exec(0x9706, &[], None, Duration::from_millis(5)), Err(TransportError::Timeout)));
        let s = t.0.lock().unwrap();
        assert_eq!(s.pipe.sent[0], [16, 0, 0, 0, 1, 0, 2, 0x10, 0, 0, 0, 0, 1, 0, 0, 0]);
        assert_eq!(s.pipe.sent[3], [15, 0, 0, 0, 2, 0, 3, 0x94, 2, 0, 0, 0, 1, 2, 3]);
    }
}
