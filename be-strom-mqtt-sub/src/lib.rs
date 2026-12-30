//! MQTT subscriber for BE-Strom device data.
//!
//! Connects to a broker, subscribes to a topic carrying JSON-encoded
//! [`DeviceData`] and reports [`Event`]s to a callback running on a
//! background thread. Reconnects automatically until stopped.
//!
//! A C ABI is provided in [`ffi`] (header: `include/be_strom_mqtt_sub.h`).

pub mod ffi;
pub mod types;

use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rumqttc::{AsyncClient, Event as MqttEvent, MqttOptions, Packet, QoS};
use tokio::sync::Notify;

pub use types::{DeviceData, Qty};

/// Connection settings for a [`Subscriber`].
#[derive(Debug, Clone)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub topic: String,
    pub client_id: String,
    pub keep_alive: Duration,
    pub reconnect_delay: Duration,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            host: "localhost".into(),
            port: 1883,
            topic: "be-strom/data".into(),
            client_id: "be-strom-mqtt-sub".into(),
            keep_alive: Duration::from_secs(10),
            reconnect_delay: Duration::from_secs(5),
        }
    }
}

/// Events delivered to the subscriber callback.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum Event {
    /// Connected to the broker (subscription has been requested).
    Connected,
    /// Connection lost; will retry after `reconnect_delay`.
    Disconnected { error: String },
    /// A message was received and decoded.
    Data(DeviceData),
    /// A non-fatal error (bad payload, subscribe failure, ...).
    Error(String),
}

/// Handle to a running subscriber. Stops (and joins) its thread on drop.
pub struct Subscriber {
    stop: Arc<Notify>,
    thread: Option<JoinHandle<()>>,
}

impl Subscriber {
    /// Start the subscriber on a background thread.
    ///
    /// `on_event` is called from that thread; it must not block for long.
    pub fn start<F>(config: Config, on_event: F) -> std::io::Result<Self>
    where
        F: FnMut(Event) + Send + 'static,
    {
        let stop = Arc::new(Notify::new());
        let stop_rx = Arc::clone(&stop);

        let thread = thread::Builder::new().name("mqtt-sub".into()).spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("failed to build tokio runtime");
            rt.block_on(run(config, on_event, stop_rx));
        })?;

        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }

    /// Stop the subscriber and wait for its thread to finish.
    ///
    /// Must not be called from inside the event callback.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(t) = self.thread.take() {
            self.stop.notify_one();
            let _ = t.join();
        }
    }
}

impl Drop for Subscriber {
    fn drop(&mut self) {
        self.shutdown();
    }
}

async fn run<F>(config: Config, mut on_event: F, stop: Arc<Notify>)
where
    F: FnMut(Event),
{
    loop {
        tokio::select! {
            _ = stop.notified() => return,
            error = connection_loop(&config, &mut on_event) => {
                on_event(Event::Disconnected { error });
            }
        }

        tokio::select! {
            _ = stop.notified() => return,
            _ = tokio::time::sleep(config.reconnect_delay) => {}
        }
    }
}

/// Runs one MQTT session until the connection fails; returns the error text.
async fn connection_loop<F>(config: &Config, on_event: &mut F) -> String
where
    F: FnMut(Event),
{
    let mut opts = MqttOptions::new(&config.client_id, &config.host, config.port);
    opts.set_keep_alive(config.keep_alive);
    opts.set_clean_session(true);

    let (client, mut eventloop) = AsyncClient::new(opts, 128);

    loop {
        match eventloop.poll().await {
            Ok(MqttEvent::Incoming(Packet::ConnAck(_))) => {
                // Clean session: (re)subscribe on every connect.
                if let Err(e) = client.subscribe(&config.topic, QoS::AtMostOnce).await {
                    on_event(Event::Error(format!("subscribe: {e}")));
                }
                on_event(Event::Connected);
            }
            Ok(MqttEvent::Incoming(Packet::Publish(msg))) => {
                match serde_json::from_slice::<DeviceData>(&msg.payload) {
                    Ok(data) => on_event(Event::Data(data)),
                    Err(e) => on_event(Event::Error(format!("JSON parse error: {e}"))),
                }
            }
            Ok(_) => {} // ping/ack/outgoing — ignore
            Err(e) => return e.to_string(),
        }
    }
}
