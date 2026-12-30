use tokio_modbus::client::{Client, Reader, tcp};

use crate::types::{DeviceData, Qty};

// Common divisor for Voltage and Power
const DIVISOR_V_P: f64 = 92.16;
// Approximate divisor for Current (range 1.0 A)
const DIVISOR_I: f64 = 27648.0;
// Scales current and power to the installed current transformer
const CURRENT_FACTOR: f64 = 100.0;

/// Reads the current values from the device at the given address.
pub async fn read_current(address: &str) -> anyhow::Result<DeviceData> {
    let mut ctx = tcp::connect(address.parse()?).await?;

    println!("Fetching the device ID ...");
    let id_regs = ctx.read_input_registers(0x1000, 7).await??;
    // Two ASCII characters per register, low byte first
    let bytes: Vec<u8> = id_regs.iter().flat_map(|r| r.to_le_bytes()).collect();
    let device = String::from_utf8(bytes)?;

    println!("Fetching the current values ...");
    let raw = ctx.read_input_registers(0x0000, 7).await??;
    let v = |i: usize| f64::from(raw[i]);
    let current = |i| Qty::new(v(i) / DIVISOR_I * CURRENT_FACTOR, "A");
    let power = |i| Qty::new(v(i) / DIVISOR_V_P * CURRENT_FACTOR, "W");

    let data = DeviceData {
        device,
        voltage: Qty::new(v(0) / DIVISOR_V_P, "V"),
        current_1: current(1),
        current_2: current(2),
        current_3: current(3),
        power_1: power(4),
        power_2: power(5),
        power_3: power(6),
    };

    println!("Disconnecting");
    ctx.disconnect().await?;

    Ok(data)
}
