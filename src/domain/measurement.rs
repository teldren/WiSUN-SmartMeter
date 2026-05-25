use chrono::{DateTime, Utc};

#[derive(Debug, Clone)]
pub struct Measurement {
    pub sensor_id: String,
    pub kind: MeasurementKind,
    pub value: f64,
    pub meter_timestamp: Option<DateTime<Utc>>,
    pub received_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy)]
pub enum MeasurementKind {
    PowerW,
    EnergyWh,
}
