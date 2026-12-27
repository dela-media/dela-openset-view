// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
//! USB through Apple's ImageCaptureCore (macOS, iPadOS, iOS).
//! All calls to Apple run on the main thread; the camera's worker thread does the waiting.
use super::PANASONIC;
use crate::camera::{Camera, Status};
use crate::engine::Engine;
use crate::ptp::{self, Transport, TransportError};
use crate::tr;
use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{define_class, msg_send, sel, AnyThread};
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSArray, NSData, NSDictionary, NSError, NSString};
use objc2_image_capture_core::*;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
#[cfg(target_os = "macos")]
use {
    super::{bulk, stream::Direct, TETHER},
    std::collections::HashMap,
};

struct Main<T>(T);
// Safe because the content is only used inside `on_main`.
unsafe impl<T> Send for Main<T> {}
unsafe impl<T> Sync for Main<T> {}

struct Device {
    cam: Main<Retained<ICCameraDevice>>,
    key: usize,
    /// Port on the Mac. Tells cameras apart reliably (for Apple the serial number does not).
    port: u32,
    name: String,
    gone: AtomicBool,
}

static ENGINE: OnceLock<Arc<Engine>> = OnceLock::new();
static DEVICES: Mutex<Vec<Arc<Device>>> = Mutex::new(Vec::new());
/// Cameras we talk to directly: port → (device number of the system, connection running).
#[cfg(target_os = "macos")]
static DIRECT: Mutex<Option<HashMap<u32, (u64, Arc<AtomicBool>)>>> = Mutex::new(None);
static BROWSER: OnceLock<Main<(Retained<ICDeviceBrowser>, Retained<Watcher>)>> = OnceLock::new();

/// Not every function exists on every Apple system. Calling a missing one ends the app at once.
fn can(object: &(impl NSObjectProtocol + objc2::Message), selector: objc2::runtime::Sel) -> bool {
    object.respondsToSelector(selector)
}

fn on_main(f: impl FnOnce() + Send + 'static) {
    DispatchQueue::main().exec_async(f);
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "DelaCameraWatcher"]
    struct Watcher;

    unsafe impl NSObjectProtocol for Watcher {}

    #[allow(non_snake_case)]
    unsafe impl ICDeviceBrowserDelegate for Watcher {
        #[unsafe(method(deviceBrowser:didAddDevice:moreComing:))]
        unsafe fn deviceBrowser_didAddDevice_moreComing(&self, _b: &ICDeviceBrowser, device: &ICDevice, _more: bool) {
            added(device, self);
        }
        #[unsafe(method(deviceBrowser:didRemoveDevice:moreGoing:))]
        unsafe fn deviceBrowser_didRemoveDevice_moreGoing(&self, _b: &ICDeviceBrowser, device: &ICDevice, _more: bool) {
            removed(device);
        }
    }

    #[allow(non_snake_case)]
    unsafe impl ICDeviceDelegate for Watcher {
        #[unsafe(method(device:didCloseSessionWithError:))]
        unsafe fn device_didCloseSessionWithError(&self, _d: &ICDevice, _e: Option<&NSError>) {}
        #[unsafe(method(didRemoveDevice:))]
        unsafe fn didRemoveDevice(&self, device: &ICDevice) {
            removed(device);
        }
        #[unsafe(method(device:didOpenSessionWithError:))]
        unsafe fn device_didOpenSessionWithError(&self, _d: &ICDevice, _e: Option<&NSError>) {}
    }

    // We need neither the card catalog nor thumbnails, but the methods are mandatory.
    #[allow(non_snake_case)]
    unsafe impl ICCameraDeviceDelegate for Watcher {
        #[unsafe(method(cameraDevice:didAddItems:))]
        unsafe fn cameraDevice_didAddItems(&self, _c: &ICCameraDevice, _i: &NSArray<ICCameraItem>) {}
        #[unsafe(method(cameraDevice:didRemoveItems:))]
        unsafe fn cameraDevice_didRemoveItems(&self, _c: &ICCameraDevice, _i: &NSArray<ICCameraItem>) {}
        #[unsafe(method(cameraDevice:didReceiveThumbnail:forItem:error:))]
        unsafe fn cameraDevice_didReceiveThumbnail_forItem_error(&self, _c: &ICCameraDevice, _t: Option<&CGImage>, _i: &ICCameraItem, _e: Option<&NSError>) {}
        #[unsafe(method(cameraDevice:didReceiveMetadata:forItem:error:))]
        unsafe fn cameraDevice_didReceiveMetadata_forItem_error(
            &self,
            _c: &ICCameraDevice,
            _m: Option<&NSDictionary>,
            _i: &ICCameraItem,
            _e: Option<&NSError>,
        ) {
        }
        #[unsafe(method(cameraDevice:didRenameItems:))]
        unsafe fn cameraDevice_didRenameItems(&self, _c: &ICCameraDevice, _i: &NSArray<ICCameraItem>) {}
        #[unsafe(method(cameraDeviceDidChangeCapability:))]
        unsafe fn cameraDeviceDidChangeCapability(&self, _c: &ICCameraDevice) {}
        #[unsafe(method(cameraDevice:didReceivePTPEvent:))]
        unsafe fn cameraDevice_didReceivePTPEvent(&self, _c: &ICCameraDevice, _d: &NSData) {}
        #[unsafe(method(deviceDidBecomeReadyWithCompleteContentCatalog:))]
        unsafe fn deviceDidBecomeReadyWithCompleteContentCatalog(&self, _d: &ICCameraDevice) {}
        #[unsafe(method(cameraDeviceDidRemoveAccessRestriction:))]
        unsafe fn cameraDeviceDidRemoveAccessRestriction(&self, _d: &ICDevice) {}
        #[unsafe(method(cameraDeviceDidEnableAccessRestriction:))]
        unsafe fn cameraDeviceDidEnableAccessRestriction(&self, _d: &ICDevice) {}
    }
);

/// Never log serial numbers in plain text. All that matters is whether they tell devices apart.
fn serial(s: Option<&str>) -> String {
    match s {
        None | Some("") => "no serial number".into(),
        Some(s) if s.chars().all(|c| c == '0') => format!("serial number all zeros ({})", s.len()),
        Some(s) => format!("serial number …{}", s.chars().rev().take(3).collect::<Vec<_>>().into_iter().rev().collect::<String>()),
    }
}

fn describe(d: &ICDevice) -> String {
    // SAFETY: only reads properties, on the main thread; missing methods are skipped.
    unsafe {
        let name = d.name().map(|n| n.to_string()).unwrap_or_default();
        let sn = can(d, sel!(serialNumberString)).then(|| d.serialNumberString()).flatten().map(|s| s.to_string());
        let loc = if can(d, sel!(usbLocationID)) { d.usbLocationID() } else { 0 };
        let id = can(d, sel!(UUIDString)).then(|| d.UUIDString()).flatten().map(|s| s.to_string()).unwrap_or_default();
        format!(
            "{name}, product {:04X}, port {loc:08X}, {}, id …{}",
            d.usbProductID(),
            serial(sn.as_deref()),
            id.get(id.len().saturating_sub(6)..).unwrap_or("")
        )
    }
}

fn address(port: u32) -> String {
    format!("USB {port:08X}")
}

/// Compares the USB bus with Apple's camera list. Whatever Apple leaves out is connected directly.
#[cfg(target_os = "macos")]
fn watch_bus() {
    use nusb::MaybeFuture;
    let mut last = Vec::new();
    let mut waiting: HashMap<u64, u32> = HashMap::new();
    loop {
        if let Ok(l) = nusb::list_devices().wait() {
            let bus: Vec<nusb::DeviceInfo> = l.filter(|d| d.vendor_id() == PANASONIC && d.product_id() == TETHER).collect();
            DIRECT
                .lock()
                .unwrap()
                .get_or_insert_default()
                .retain(|_, (id, run)| run.load(Ordering::Relaxed) || bus.iter().any(|d| d.registry_entry_id() == *id));
            waiting.retain(|id, _| bus.iter().any(|d| d.registry_entry_id() == *id));
            for d in &bus {
                let (id, port) = (d.registry_entry_id(), d.location_id());
                let known = DEVICES.lock().unwrap().iter().any(|x| x.port == port) || DIRECT.lock().unwrap().get_or_insert_default().contains_key(&port);
                let n = waiting.entry(id).or_insert(0);
                *n = if known { 0 } else { *n + 1 };
                // Wait and see which camera Apple takes. Otherwise both reach for the same one.
                let apple = !DEVICES.lock().unwrap().is_empty();
                if *n >= if apple { 3 } else { 15 } {
                    *n = 0;
                    attach_direct(d.clone());
                }
            }
            let mut now: Vec<String> = bus
                .iter()
                .map(|d| {
                    format!(
                        "{}, product {:04X}, port {:08X}, {}",
                        d.product_string().unwrap_or("?"),
                        d.product_id(),
                        d.location_id(),
                        serial(d.serial_number())
                    )
                })
                .collect();
            now.sort();
            if now != last {
                if let Some(e) = ENGINE.get() {
                    e.note("info", "USB", format!("{} camera(s) on the bus: {}", now.len(), now.join(" | ")));
                }
                last = now;
            }
        }
        std::thread::sleep(Duration::from_millis(1000));
    }
}

#[cfg(not(target_os = "macos"))]
fn direct_running(_: u32) -> bool {
    false
}

#[cfg(target_os = "macos")]
fn direct_running(port: u32) -> bool {
    DIRECT.lock().unwrap().get_or_insert_default().get(&port).is_some_and(|d| d.1.load(Ordering::Relaxed))
}

#[cfg(target_os = "macos")]
fn attach_direct(info: nusb::DeviceInfo) {
    let Some(engine) = ENGINE.get() else { return };
    let port = info.location_id();
    let running = Arc::new(AtomicBool::new(true));
    DIRECT.lock().unwrap().get_or_insert_default().insert(port, (info.registry_entry_id(), running.clone()));
    let (tx, rx) = channel();
    let name = info.product_string().unwrap_or("Lumix").to_string();
    engine.cams.lock().unwrap().retain(|c| c.address != address(port));
    let cam = Camera::new(engine.new_id(), "usb", address(port), name.clone(), tx);
    cam.state.lock().unwrap().model = name;
    engine.start(cam, move |cam| {
        // The camera service of macOS may still hold the interface for a moment.
        let end = std::time::Instant::now() + Duration::from_secs(15);
        let bus = loop {
            match bulk::open(&info) {
                Ok(b) => break Ok(b),
                Err(bulk::OpenError::Busy) if std::time::Instant::now() < end && !cam.stopping() => std::thread::sleep(Duration::from_millis(500)),
                Err(bulk::OpenError::Busy) => break Err(tr!("macOS is holding this camera. Close Photos, Image Capture and LUMIX Tether, then reconnect.")),
                Err(bulk::OpenError::Other(e)) => break Err(tr!("USB connection failed: {error}", error = e)),
            }
        };
        let result = bus.and_then(Direct::open);
        let failed = result.is_err();
        match result {
            Ok(t) => {
                if let Some(e) = ENGINE.get() {
                    e.note("info", &cam.address, tr!("connected directly because macOS does not report this camera"));
                }
                ptp::run(&cam, &t, rx);
                t.close();
            }
            Err(m) => cam.set_status(Status::Error, m),
        }
        running.store(false, Ordering::Relaxed);
        // Apple has taken the camera in the meantime: then go through Apple.
        if failed && !cam.stopping() {
            let d = DEVICES.lock().unwrap().iter().find(|d| d.port == port).cloned();
            if let Some(d) = d {
                attach(d);
            }
        }
    });
}

fn key(d: &ICDevice) -> usize {
    d as *const ICDevice as usize
}

fn added(device: &ICDevice, watcher: &Watcher) {
    // SAFETY: called by ImageCaptureCore on the main thread.
    unsafe {
        if device.usbVendorID() != i32::from(PANASONIC) {
            return;
        }
        if let Some(e) = ENGINE.get() {
            e.note("info", "Apple", tr!("Camera added: {device}", device = describe(device)));
        }
        let port = if can(device, sel!(usbLocationID)) { device.usbLocationID() as u32 } else { 0 };
        // Without a port the address in memory tells two cameras apart.
        let port = if port == 0 { key(device) as u32 } else { port };
        let r: Retained<ICDevice> = Retained::retain(device as *const _ as *mut ICDevice).expect("device");
        let Ok(cam) = r.downcast::<ICCameraDevice>() else { return };
        cam.setDelegate(Some(ProtocolObject::from_ref(watcher)));
        let name = device.name().map(|n| n.to_string()).unwrap_or_else(|| "Lumix".into());
        let d = Arc::new(Device { cam: Main(cam), key: key(device), port, name, gone: AtomicBool::new(false) });
        DEVICES.lock().unwrap().push(d.clone());
        // Already connected directly: two connections to one camera would disturb each other.
        if !direct_running(port) {
            attach(d);
        }
    }
}

fn removed(device: &ICDevice) {
    let k = key(device);
    if let Some(e) = ENGINE.get().filter(|_| DEVICES.lock().unwrap().iter().any(|d| d.key == k)) {
        e.note("info", "Apple", tr!("Camera gone: {device}", device = describe(device)));
    }
    DEVICES.lock().unwrap().retain(|d| {
        if d.key == k {
            d.gone.store(true, Ordering::Relaxed);
        }
        d.key != k
    });
}

fn attach(d: Arc<Device>) {
    let Some(engine) = ENGINE.get() else { return };
    let (tx, rx) = channel();
    let address = address(d.port);
    engine.cams.lock().unwrap().retain(|c| c.address != address);
    let cam = Camera::new(engine.new_id(), "usb", address, d.name.clone(), tx);
    cam.state.lock().unwrap().model = d.name.clone();
    engine.start(cam, move |cam| {
        if let Err(m) = open(&d) {
            return cam.set_status(Status::Error, m);
        }
        ptp::run(&cam, &Link(d.clone()), rx);
        let c = d.clone();
        on_main(move || unsafe { c.cam.0.requestCloseSession() });
        // Only done when macOS has really closed the session.
        for _ in 0..20 {
            std::thread::sleep(Duration::from_millis(100));
            let (tx, rx) = channel();
            let c = d.clone();
            on_main(move || {
                tx.send(unsafe { c.cam.0.hasOpenSession() }).ok();
            });
            if rx.recv_timeout(Duration::from_secs(1)) != Ok(true) {
                break;
            }
        }
    });
}

/// Reconnects all plugged-in cameras without an active connection.
pub fn rescan() {
    let Some(engine) = ENGINE.get() else { return };
    // Release finished direct connections, watch_bus then picks them up again.
    #[cfg(target_os = "macos")]
    DIRECT.lock().unwrap().get_or_insert_default().retain(|_, d| d.1.load(Ordering::Relaxed));
    let used: Vec<String> = engine.cams.lock().unwrap().iter().map(|c| c.address.clone()).collect();
    let free: Vec<_> = DEVICES.lock().unwrap().iter().filter(|d| !used.contains(&address(d.port))).cloned().collect();
    std::thread::spawn(move || {
        // Give the old connection time to say goodbye.
        std::thread::sleep(Duration::from_millis(1500));
        free.into_iter().for_each(attach);
    });
}

fn open(d: &Arc<Device>) -> Result<(), String> {
    let (tx, rx) = channel::<Option<String>>();
    let d = d.clone();
    on_main(move || {
        // `move` on the Arc: the camera is only touched here, on the main thread.
        let cam = &d.cam.0;
        unsafe {
            if cam.hasOpenSession() {
                tx.send(None).ok();
                return;
            }
            if !can(&**cam, sel!(requestOpenSessionWithOptions:completion:)) {
                tx.send(Some(tr!("This system does not support controlling the camera over USB"))).ok();
                return;
            }
            let done = RcBlock::new(move |e: *mut NSError| {
                tx.send(e.as_ref().map(|e| e.localizedDescription().to_string())).ok();
            });
            cam.requestOpenSessionWithOptions_completion(None, &done);
        }
    });
    match rx.recv_timeout(Duration::from_secs(20)) {
        Ok(None) => Ok(()),
        Ok(Some(e)) => Err(tr!("USB connection failed: {error}. Close other camera programs (Photos, LUMIX Tether).", error = e)),
        Err(_) => Err(tr!("The USB connection did not come about. Unplug the cable and plug it in again.")),
    }
}

struct Link(Arc<Device>);

impl Transport for Link {
    fn exec(&self, op: u16, params: &[u32], out: Option<&[u8]>, timeout: Duration) -> Result<(u16, Vec<u8>), TransportError> {
        if self.0.gone.load(Ordering::Relaxed) {
            return Err(TransportError::Gone);
        }
        let (tx, rx) = channel::<Option<(u16, Vec<u8>)>>();
        let (d, cmd, out) = (self.0.clone(), ptp::command(op, params), out.map(<[u8]>::to_vec));
        on_main(move || {
            let cam = &d.cam.0;
            if !can(&**cam, sel!(requestSendPTPCommand:outData:completion:)) {
                tx.send(None).ok();
                return;
            }
            let done = RcBlock::new(move |data: NonNull<NSData>, resp: NonNull<NSData>, err: *mut NSError| {
                // SAFETY: Apple passes valid objects for the duration of the call.
                let r = unsafe {
                    if err.is_null() {
                        ptp::response_code(&resp.as_ref().to_vec()).map(|c| (c, data.as_ref().to_vec()))
                    } else {
                        None
                    }
                };
                tx.send(r).ok();
            });
            let (cmd, out) = (NSData::with_bytes(&cmd), out.map(|o| NSData::with_bytes(&o)));
            unsafe { cam.requestSendPTPCommand_outData_completion(&cmd, out.as_deref(), &done) };
        });
        match rx.recv_timeout(timeout) {
            Ok(Some(r)) => Ok(r),
            _ if self.0.gone.load(Ordering::Relaxed) => Err(TransportError::Gone),
            _ => Err(TransportError::Timeout),
        }
    }
}

/// Starts the USB search. Call once at program start.
pub fn start(engine: Arc<Engine>) {
    if ENGINE.set(engine).is_err() {
        return;
    }
    #[cfg(target_os = "macos")]
    std::thread::spawn(watch_bus);
    on_main(|| unsafe {
        let browser = ICDeviceBrowser::new();
        let watcher: Retained<Watcher> = msg_send![Watcher::alloc(), init];
        browser.setDelegate(Some(ProtocolObject::from_ref(&*watcher)));
        browser.setBrowsedDeviceTypeMask(ICDeviceTypeMask(ICDeviceTypeMask::Camera.0 | ICDeviceLocationTypeMask::Local.0));
        BROWSER.set(Main((browser.clone(), watcher))).ok();
        // Only iPadOS and iOS ask for permission. There the search starts after both answers,
        // because a camera found earlier would refuse every command.
        if can(&*browser, sel!(requestControlAuthorizationWithCompletion:)) {
            let contents = RcBlock::new(|_: NonNull<NSString>| on_main(ask_for_control));
            browser.requestContentsAuthorizationWithCompletion(&contents);
        } else {
            browser.start();
        }
    });
}

/// Second question on iPadOS and iOS, then the search begins.
fn ask_for_control() {
    let Some(b) = BROWSER.get() else { return };
    let done = RcBlock::new(|status: NonNull<NSString>| {
        // SAFETY: Apple passes a valid string.
        if unsafe { status.as_ref().to_string() != ICAuthorizationStatusAuthorized.to_string() } {
            if let Some(e) = ENGINE.get() {
                e.note("error", "USB", tr!("Access to the camera was not allowed. Allow it in the system settings of this app."));
            }
        }
        on_main(|| {
            if let Some(b) = BROWSER.get() {
                unsafe { b.0 .0.start() };
            }
        });
    });
    unsafe { b.0 .0.requestControlAuthorizationWithCompletion(&done) };
}
