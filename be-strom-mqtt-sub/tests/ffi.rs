use std::ffi::{CStr, c_void};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use be_strom_mqtt_sub::ffi::*;

unsafe extern "C" fn on_event(ev: *const BestromEvent, ud: *mut c_void) {
    let ev = unsafe { &*ev };
    let log = unsafe { &*(ud as *const Mutex<Vec<(BestromEventKind, String)>>) };
    let msg = if ev.message.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(ev.message) }.to_string_lossy().into_owned()
    };
    log.lock().unwrap().push((ev.kind, msg));
}

#[test]
fn reports_disconnect_and_stops_promptly() {
    let log: Mutex<Vec<(BestromEventKind, String)>> = Mutex::new(Vec::new());
    // Port 1 on localhost: connection refused.
    let sub = unsafe {
        bestrom_subscriber_start(
            c"127.0.0.1".as_ptr(),
            1,
            std::ptr::null(),
            std::ptr::null(),
            Some(on_event),
            &log as *const _ as *mut c_void,
        )
    };
    assert!(!sub.is_null());

    let deadline = Instant::now() + Duration::from_secs(10);
    while log.lock().unwrap().is_empty() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }

    // Stop during the 5 s reconnect delay must return quickly.
    let t = Instant::now();
    unsafe { bestrom_subscriber_stop(sub) };
    assert!(t.elapsed() < Duration::from_secs(1));

    let log = log.into_inner().unwrap();
    assert_eq!(log[0].0, BestromEventKind::Disconnected, "{log:?}");
    assert!(!log[0].1.is_empty());
}

#[test]
fn null_callback_returns_null() {
    let sub = unsafe {
        bestrom_subscriber_start(std::ptr::null(), 0, std::ptr::null(), std::ptr::null(), None, std::ptr::null_mut())
    };
    assert!(sub.is_null());
}
