//! C ABI. See `include/be_strom_mqtt_sub.h` for documentation.

use std::ffi::{CStr, CString, c_char, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr;

use crate::{Config, DeviceData, Event, Qty, Subscriber};

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BestromEventKind {
    Connected = 0,
    Disconnected = 1,
    Data = 2,
    Error = 3,
}

#[repr(C)]
pub struct BestromQty {
    pub value: f64,
    pub unit: *const c_char,
}

#[repr(C)]
pub struct BestromDeviceData {
    pub device: *const c_char,
    pub voltage: BestromQty,
    pub current_1: BestromQty,
    pub current_2: BestromQty,
    pub current_3: BestromQty,
    pub power_1: BestromQty,
    pub power_2: BestromQty,
    pub power_3: BestromQty,
}

#[repr(C)]
pub struct BestromEvent {
    pub kind: BestromEventKind,
    /// Non-null only for `Data`.
    pub data: *const BestromDeviceData,
    /// Non-null for `Disconnected` and `Error`.
    pub message: *const c_char,
}

pub type BestromCallback = Option<unsafe extern "C" fn(event: *const BestromEvent, user_data: *mut c_void)>;

/// Opaque handle.
pub struct BestromSubscriber(Subscriber);

struct UserData(*mut c_void);
// SAFETY: the C caller guarantees user_data may be used from the subscriber thread.
unsafe impl Send for UserData {}

fn cstring(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Owns the C strings referenced by a `BestromDeviceData` for the duration of a callback.
struct OwnedData {
    device: CString,
    units: [CString; 7],
}

impl OwnedData {
    fn new(d: &DeviceData) -> Self {
        let qs = qtys(d);
        Self {
            device: cstring(&d.device),
            units: qs.map(|q| cstring(&q.unit)),
        }
    }

    fn raw(&self, d: &DeviceData) -> BestromDeviceData {
        let qs = qtys(d);
        let q = |i: usize| BestromQty {
            value: qs[i].value,
            unit: self.units[i].as_ptr(),
        };
        BestromDeviceData {
            device: self.device.as_ptr(),
            voltage: q(0),
            current_1: q(1),
            current_2: q(2),
            current_3: q(3),
            power_1: q(4),
            power_2: q(5),
            power_3: q(6),
        }
    }
}

fn qtys(d: &DeviceData) -> [&Qty; 7] {
    [
        &d.voltage,
        &d.current_1,
        &d.current_2,
        &d.current_3,
        &d.power_1,
        &d.power_2,
        &d.power_3,
    ]
}

fn dispatch(cb: unsafe extern "C" fn(*const BestromEvent, *mut c_void), ud: &UserData, ev: Event) {
    let call = |e: &BestromEvent| unsafe { cb(e, ud.0) };
    match ev {
        Event::Connected => call(&BestromEvent {
            kind: BestromEventKind::Connected,
            data: ptr::null(),
            message: ptr::null(),
        }),
        Event::Disconnected { error } => {
            let msg = cstring(&error);
            call(&BestromEvent {
                kind: BestromEventKind::Disconnected,
                data: ptr::null(),
                message: msg.as_ptr(),
            })
        }
        Event::Error(error) => {
            let msg = cstring(&error);
            call(&BestromEvent {
                kind: BestromEventKind::Error,
                data: ptr::null(),
                message: msg.as_ptr(),
            })
        }
        Event::Data(d) => {
            let owned = OwnedData::new(&d);
            let raw = owned.raw(&d);
            call(&BestromEvent {
                kind: BestromEventKind::Data,
                data: &raw,
                message: ptr::null(),
            })
        }
    }
}

unsafe fn opt_str(p: *const c_char) -> Option<String> {
    if p.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned())
    }
}

/// # Safety
/// String arguments must be null or valid NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bestrom_subscriber_start(
    host: *const c_char,
    port: u16,
    topic: *const c_char,
    client_id: *const c_char,
    callback: BestromCallback,
    user_data: *mut c_void,
) -> *mut BestromSubscriber {
    let Some(cb) = callback else {
        return ptr::null_mut();
    };

    let mut config = Config::default();
    unsafe {
        if let Some(h) = opt_str(host) {
            config.host = h;
        }
        if let Some(t) = opt_str(topic) {
            config.topic = t;
        }
        if let Some(c) = opt_str(client_id) {
            config.client_id = c;
        }
    }
    if port != 0 {
        config.port = port;
    }

    let ud = UserData(user_data);
    let result = catch_unwind(AssertUnwindSafe(move || {
        Subscriber::start(config, move |ev| {
            // Never unwind across the FFI boundary.
            let _ = catch_unwind(AssertUnwindSafe(|| dispatch(cb, &ud, ev)));
        })
    }));

    match result {
        Ok(Ok(sub)) => Box::into_raw(Box::new(BestromSubscriber(sub))),
        _ => ptr::null_mut(),
    }
}

/// # Safety
/// `sub` must be null or a pointer returned by `bestrom_subscriber_start`
/// that has not been stopped yet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn bestrom_subscriber_stop(sub: *mut BestromSubscriber) {
    if sub.is_null() {
        return;
    }
    let sub = unsafe { Box::from_raw(sub) };
    let _ = catch_unwind(AssertUnwindSafe(move || sub.0.stop()));
}
