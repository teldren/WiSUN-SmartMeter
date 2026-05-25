use chrono::Utc;

use crate::{
    domain::{
        echonet::{LowVoltageSmartMeterPayload, parse_low_voltage_smart_meter_hex},
        measurement::{Measurement, MeasurementKind},
    },
    error::ProtocolError,
};

pub fn handle_meter_to_controller_payload(
    payload_hex: &str,
    coefficient: &mut Option<u32>,
    unit: &mut Option<f64>,
    sensor_id: &str,
) -> Result<Vec<Measurement>, ProtocolError> {
    let payloads = parse_low_voltage_smart_meter_hex(payload_hex)?;
    let mut out = Vec::new();

    for payload in payloads {
        match payload {
            LowVoltageSmartMeterPayload::InstantPowerW(w) => out.push(Measurement {
                sensor_id: sensor_id.to_string(),
                kind: MeasurementKind::PowerW,
                value: w as f64,
                meter_timestamp: None,
                received_at: Utc::now(),
            }),
            LowVoltageSmartMeterPayload::EnergyRaw {
                meter_timestamp,
                raw_value,
            } => {
                let (Some(coeff), Some(unit_value)) = (*coefficient, *unit) else {
                    continue;
                };
                let energy_wh = raw_value as f64 * coeff as f64 * unit_value;
                out.push(Measurement {
                    sensor_id: sensor_id.to_string(),
                    kind: MeasurementKind::EnergyWh,
                    value: energy_wh,
                    meter_timestamp: Some(meter_timestamp),
                    received_at: Utc::now(),
                });
            }
            LowVoltageSmartMeterPayload::Coefficient(v) => *coefficient = Some(v),
            LowVoltageSmartMeterPayload::Unit(v) => *unit = Some(v),
        }
    }

    Ok(out)
}
