// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! Windows Portable Devices: Windows' own camera driver. It passes on the camera maker's own
//! commands, so nobody has to install another driver.
//! <https://learn.microsoft.com/windows/win32/wpd_sdk/supporting-mtp-extensions>
//!
//! Not yet tried with a real Lumix.
use super::hub::{self, Found, Opener};
use crate::ptp::{self, Transport, TransportError};
use crate::tr;
use std::time::Duration;
use windows::core::{GUID, HSTRING, PCWSTR, PWSTR};
use windows::Win32::Devices::PortableDevices::*;
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};

/// SECURITY_IMPERSONATION in the upper half, as Microsoft's samples pass it.
const IMPERSONATE: u32 = 2 << 16;

type Win<T> = windows::core::Result<T>;

/// Every thread that uses COM has to say so once. It stays initialized until the thread ends.
fn com() {
    // SAFETY: may be called any number of times per thread.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

/// Takes over a text allocated by Windows.
unsafe fn take(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0 as _));
    s
}

fn ids() -> Win<Vec<(String, String)>> {
    // SAFETY: plain COM calls, all buffers live long enough.
    unsafe {
        let m: IPortableDeviceManager = CoCreateInstance(&PortableDeviceManager, None, CLSCTX_INPROC_SERVER)?;
        m.RefreshDeviceList()?;
        let mut n = 0;
        m.GetDevices(std::ptr::null_mut(), &mut n)?;
        let mut list = vec![PWSTR::null(); n as usize];
        if n == 0 {
            return Ok(Vec::new());
        }
        m.GetDevices(list.as_mut_ptr(), &mut n)?;
        let mut out = Vec::new();
        for id in list.into_iter().filter(|p| !p.is_null()).map(|p| take(p)) {
            if !is_lumix(&id) {
                continue;
            }
            let mut len = 128;
            let mut buf = [0u16; 128];
            let name = match m.GetDeviceFriendlyName(&HSTRING::from(&id), PWSTR(buf.as_mut_ptr()), &mut len) {
                Ok(()) => String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(0)]),
                Err(_) => "Lumix".into(),
            };
            out.push((id, name));
        }
        Ok(out)
    }
}

/// `\\?\usb#vid_04da&pid_2382#…`
fn is_lumix(id: &str) -> bool {
    id.to_lowercase().contains(&format!("vid_{:04x}&pid_{:04x}", super::PANASONIC, super::TETHER))
}

pub fn list() -> Vec<Found> {
    com();
    ids()
        .unwrap_or_default()
        .into_iter()
        .map(|(id, name)| {
            let path = id.clone();
            let open: Opener = Box::new(move |_| Ok(Box::new(Wpd::open(&path).map_err(|e| tr!("USB connection failed: {error}", error = e.message()))?)));
            Found { key: id.clone(), instance: id, name, open }
        })
        .collect()
}

struct Wpd(IPortableDevice);

fn values() -> Win<IPortableDeviceValues> {
    // SAFETY: plain COM call.
    unsafe { CoCreateInstance(&PortableDeviceValues, None, CLSCTX_INPROC_SERVER) }
}

impl Wpd {
    fn open(id: &str) -> Win<Self> {
        com();
        // SAFETY: plain COM calls.
        unsafe {
            let info = values()?;
            info.SetStringValue(&WPD_CLIENT_NAME, &HSTRING::from("dela OpenSet View"))?;
            info.SetUnsignedIntegerValue(&WPD_CLIENT_MAJOR_VERSION, 1)?;
            info.SetUnsignedIntegerValue(&WPD_CLIENT_MINOR_VERSION, 0)?;
            info.SetUnsignedIntegerValue(&WPD_CLIENT_SECURITY_QUALITY_OF_SERVICE, IMPERSONATE)?;
            let d: IPortableDevice = CoCreateInstance(&PortableDeviceFTM, None, CLSCTX_INPROC_SERVER)?;
            d.Open(&HSTRING::from(id), &info)?;
            Ok(Self(d))
        }
    }

    /// Sends one WPD command. Fails if Windows or its driver reports an error.
    unsafe fn send(&self, cmd: &PROPERTYKEY, fill: impl FnOnce(&IPortableDeviceValues) -> Win<()>) -> Win<IPortableDeviceValues> {
        let v = values()?;
        v.SetGuidValue(&WPD_PROPERTY_COMMON_COMMAND_CATEGORY, &cmd.fmtid as *const GUID)?;
        v.SetUnsignedIntegerValue(&WPD_PROPERTY_COMMON_COMMAND_ID, cmd.pid)?;
        fill(&v)?;
        let r = self.0.SendCommand(0, &v)?;
        r.GetErrorValue(&WPD_PROPERTY_COMMON_HRESULT)?.ok()?;
        Ok(r)
    }

    unsafe fn run(&self, op: u16, params: &[u32], out: Option<&[u8]>) -> Win<(u16, Vec<u8>)> {
        let list: IPortableDevicePropVariantCollection = CoCreateInstance(&PortableDevicePropVariantCollection, None, CLSCTX_INPROC_SERVER)?;
        for p in params {
            list.Add(&PROPVARIANT::from(*p))?;
        }
        let head = |v: &IPortableDeviceValues| {
            v.SetUnsignedIntegerValue(&WPD_PROPERTY_MTP_EXT_OPERATION_CODE, op.into())?;
            v.SetIPortableDevicePropVariantCollectionValue(&WPD_PROPERTY_MTP_EXT_OPERATION_PARAMS, &list)
        };
        let code = |v: &IPortableDeviceValues| v.GetUnsignedIntegerValue(&WPD_PROPERTY_MTP_EXT_RESPONSE_CODE).map(|c| c as u16);

        if out.is_none() && !ptp::returns_data(op) {
            let r = self.send(&WPD_COMMAND_MTP_EXT_EXECUTE_COMMAND_WITHOUT_DATA_PHASE, head)?;
            return Ok((code(&r)?, Vec::new()));
        }

        let start =
            if out.is_some() { &WPD_COMMAND_MTP_EXT_EXECUTE_COMMAND_WITH_DATA_TO_WRITE } else { &WPD_COMMAND_MTP_EXT_EXECUTE_COMMAND_WITH_DATA_TO_READ };
        let r = self.send(start, |v| {
            head(v)?;
            match out {
                Some(d) => v.SetUnsignedIntegerValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_TOTAL_DATA_SIZE, d.len() as u32),
                None => Ok(()),
            }
        })?;
        let context = HSTRING::from(take(r.GetStringValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_CONTEXT)?));
        let context = PCWSTR(context.as_ptr());
        let mut data = Vec::new();
        let transfer = match out {
            Some(d) => self.write(context, d),
            None => {
                let total = r.GetUnsignedIntegerValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_TOTAL_DATA_SIZE).unwrap_or(0) as usize;
                let step = r.GetUnsignedIntegerValue(&WPD_PROPERTY_MTP_EXT_OPTIMAL_TRANSFER_BUFFER_SIZE).unwrap_or(0).clamp(1 << 14, 1 << 20);
                self.read(context, total, step, &mut data)
            }
        };
        // Always end the operation, otherwise the camera waits for the rest.
        let end = self.send(&WPD_COMMAND_MTP_EXT_END_DATA_TRANSFER, |v| v.SetStringValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_CONTEXT, context))?;
        transfer?;
        Ok((code(&end)?, data))
    }

    unsafe fn write(&self, context: PCWSTR, d: &[u8]) -> Win<()> {
        self.send(&WPD_COMMAND_MTP_EXT_WRITE_DATA, |v| {
            v.SetStringValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_CONTEXT, context)?;
            v.SetUnsignedIntegerValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_NUM_BYTES_TO_WRITE, d.len() as u32)?;
            v.SetBufferValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_DATA, d)
        })
        .map(|_| ())
    }

    unsafe fn read(&self, context: PCWSTR, total: usize, step: u32, data: &mut Vec<u8>) -> Win<()> {
        let empty = vec![0u8; step as usize];
        while data.len() < total {
            let want = (total - data.len()).min(step as usize);
            let r = self.send(&WPD_COMMAND_MTP_EXT_READ_DATA, |v| {
                v.SetStringValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_CONTEXT, context)?;
                // Windows wants a buffer of the right size even though it only fills a copy of it.
                v.SetBufferValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_DATA, &empty[..want])?;
                v.SetUnsignedIntegerValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_NUM_BYTES_TO_READ, want as u32)
            })?;
            let (mut p, mut n) = (std::ptr::null_mut(), 0);
            r.GetBufferValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_DATA, &mut p, &mut n)?;
            let got = r.GetUnsignedIntegerValue(&WPD_PROPERTY_MTP_EXT_TRANSFER_NUM_BYTES_READ).unwrap_or(n).min(n) as usize;
            if !p.is_null() {
                data.extend_from_slice(std::slice::from_raw_parts(p, got));
                CoTaskMemFree(Some(p as _));
            }
            if got == 0 {
                break;
            }
        }
        Ok(())
    }
}

/// The camera is no longer there: device not connected, not found, removed.
fn gone(e: &windows::core::Error) -> bool {
    matches!(e.code().0 as u32, 0x8007_048F | 0x8007_0002 | 0x8007_0037 | 0x8007_0651)
}

impl Transport for Wpd {
    /// Windows sets its own time limits, `timeout` has no effect here.
    fn exec(&self, op: u16, params: &[u32], out: Option<&[u8]>, _timeout: Duration) -> Result<(u16, Vec<u8>), TransportError> {
        // SAFETY: only used on the camera's own thread, where `open` initialized COM.
        unsafe { self.run(op, params, out) }.map_err(|e| if gone(&e) { TransportError::Gone } else { TransportError::Timeout })
    }
}

impl hub::Session for Wpd {
    fn close(&self) {
        // SAFETY: plain COM call.
        unsafe { self.0.Close() }.ok();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn recognizes_lumix() {
        assert!(super::is_lumix(r"\\?\usb#vid_04da&pid_2382#0000000000000000#{6ac27878-a6fa-4155-ba85-f98f491d4f33}"));
        assert!(!super::is_lumix(r"\\?\usb#vid_04a9&pid_2382#1#{6ac27878-a6fa-4155-ba85-f98f491d4f33}"));
    }
}
