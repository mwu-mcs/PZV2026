use std::sync::mpsc;
use std::time::{Duration, Instant};

use be_strom_mqtt_sub::{Config, Event, Subscriber};

#[test]
fn reports_disconnect_and_stops_promptly() {
    let (tx, rx) = mpsc::channel();
    // Port 1 on localhost: connection refused.
    let config = Config {
        host: "127.0.0.1".into(),
        port: 1,
        ..Default::default()
    };
    let mut sub = Subscriber::start(config, move |ev| {
        let _ = tx.send(ev);
    })
    .unwrap();

    let ev = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    assert!(matches!(ev, Event::Disconnected { ref error } if !error.is_empty()), "{ev:?}");

    // Stop during the reconnect delay must return quickly.
    let t = Instant::now();
    sub.stop();
    assert!(t.elapsed() < Duration::from_secs(1));
}

#[test]
fn device_data_json_roundtrip() {
    let json = r#"{"device":"d","voltage":{"value":230.0,"unit":"V"},
        "current_1":{"value":1.0,"unit":"A"},"current_2":{"value":2.0,"unit":"A"},
        "current_3":{"value":3.0,"unit":"A"},"power_1":{"value":10.0,"unit":"W"},
        "power_2":{"value":20.0,"unit":"W"},"power_3":{"value":30.0,"unit":"W"}}"#;
    let d: be_strom_mqtt_sub::DeviceData = serde_json::from_str(json).unwrap();
    assert_eq!(d.current_3.value, 3.0);
    assert_eq!(d.voltage.to_string(), "230.000 V");
}
