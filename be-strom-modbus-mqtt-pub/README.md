# modbus-be-strom

A small Rust service that polls a three-phase energy meter over **Modbus TCP** and
publishes the readings as **JSON over MQTT**.

The meter is a UR20-3EM I/O module (the device ID it reports starts with `UR20-3EM`).
It measures one voltage and the current and power of three phases.

## How it works

Every 3 seconds the service:

1. Opens a Modbus TCP connection to the meter at `10.234.1.82:502`.
2. Reads the **device ID**: 7 input registers starting at `0x1000`. They hold
   14 ASCII characters, low byte first.
3. Reads the **measurements**: 7 input registers starting at `0x0000`.
4. Closes the Modbus connection.
5. Scales the raw values to physical units and publishes them as JSON to the MQTT
   topic `be-strom/data` (QoS 1, not retained).

If a Modbus read or an MQTT publish fails, the service logs the error to stderr and
tries again on the next 3-second tick. The MQTT client reconnects on its own.

### Register map and scaling

| Register | Field       | Formula                    | Unit |
|----------|-------------|----------------------------|------|
| `0x0000` | `voltage`   | `raw / 92.16`              | V    |
| `0x0001` | `current_1` | `raw / 27648 * 100`        | A    |
| `0x0002` | `current_2` | `raw / 27648 * 100`        | A    |
| `0x0003` | `current_3` | `raw / 27648 * 100`        | A    |
| `0x0004` | `power_1`   | `raw / 92.16 * 100`        | W    |
| `0x0005` | `power_2`   | `raw / 92.16 * 100`        | W    |
| `0x0006` | `power_3`   | `raw / 92.16 * 100`        | W    |

`27648` is the full-scale value of the 1 A current range. The factor `100` scales
current and power up to the current-transformer ratio that is actually installed.

## MQTT payload

Example message on `be-strom/data`:

```json
{
  "device": "UR20-3EM...",
  "voltage":   {"value": 230.123, "unit": "V"},
  "current_1": {"value":   1.234, "unit": "A"},
  "current_2": {"value":   1.234, "unit": "A"},
  "current_3": {"value":   1.234, "unit": "A"},
  "power_1":   {"value": 284.000, "unit": "W"},
  "power_2":   {"value": 284.000, "unit": "W"},
  "power_3":   {"value": 284.000, "unit": "W"}
}
```

## Configuration

The MQTT broker is set with environment variables:

| Variable    | Default     | Description                  |
|-------------|-------------|------------------------------|
| `MQTT_HOST` | `localhost` | Hostname or IP of the broker |
| `MQTT_PORT` | `1883`      | TCP port of the broker       |

The MQTT client ID is `be-strom-publisher`.

The Modbus address (`MODBUS_ADDR`), the topic (`MQTT_TOPIC`) and the poll interval
(`POLL_INTERVAL`) are constants in `src/mqtt_pub.rs`. To change them, edit the file
and rebuild.

## Build and run

You need a Rust toolchain that supports edition 2024 (Rust 1.85 or newer).

```sh
cargo build --release
MQTT_HOST=broker.local MQTT_PORT=1883 cargo run --release
```

To watch the published data:

```sh
mosquitto_sub -h broker.local -t be-strom/data -v
```

## Source layout

| File                   | Purpose                                                       |
|------------------------|---------------------------------------------------------------|
| `src/main.rs`          | Entry point. Starts a single-threaded Tokio runtime.          |
| `src/mqtt_pub.rs`      | MQTT setup and the poll-and-publish loop.                     |
| `src/modbus_reader.rs` | Modbus TCP connection, register reads and scaling.            |
| `src/types.rs`         | `DeviceData` and `Qty` (value + unit), serialised with serde. |
