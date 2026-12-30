use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Qty {
    pub value: f64,
    pub unit: &'static str,
}

impl Qty {
    pub fn new(value: f64, unit: &'static str) -> Self {
        Self { value, unit }
    }
}

#[derive(Debug, Serialize)]
pub struct DeviceData {
    pub device: String,
    pub voltage: Qty,
    pub current_1: Qty,
    pub current_2: Qty,
    pub current_3: Qty,
    pub power_1: Qty,
    pub power_2: Qty,
    pub power_3: Qty,
}
