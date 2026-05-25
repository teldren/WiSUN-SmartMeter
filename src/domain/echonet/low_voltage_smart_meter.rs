use chrono::{DateTime, TimeZone, Utc};
use tracing::info;

use crate::{
    domain::echonet::frame::{EchonetFrame, Esv},
    error::ProtocolError,
};

#[derive(Debug, Clone)]
pub enum LowVoltageSmartMeterPayload {
    InstantPowerW(u32),
    EnergyRaw {
        meter_timestamp: DateTime<Utc>,
        raw_value: u32,
    },
    Coefficient(u32),
    Unit(f64),
}

pub fn parse_low_voltage_smart_meter_hex(
    packet_hex: &str,
) -> Result<Vec<LowVoltageSmartMeterPayload>, ProtocolError> {
    let frame = EchonetFrame::from_hex(packet_hex)?;
    let mut out = Vec::new();

    for prop in &frame.properties {
        match (frame.esv, prop.epc.0) {
            (Esv::GetRes, 0xE7) => {
                if prop.edt.len() != 4 {
                    return Err(ProtocolError::InvalidPacket(
                        "E7 edt length must be 4".into(),
                    ));
                }
                let w = u32::from_be_bytes([prop.edt[0], prop.edt[1], prop.edt[2], prop.edt[3]]);
                out.push(LowVoltageSmartMeterPayload::InstantPowerW(w));
            }
            (Esv::Inf, 0xEA) => {
                if prop.edt.len() != 11 {
                    return Err(ProtocolError::InvalidPacket(
                        "EA edt length must be 11".into(),
                    ));
                }
                let year = u16::from_be_bytes([prop.edt[0], prop.edt[1]]) as i32;
                let month = prop.edt[2] as u32;
                let day = prop.edt[3] as u32;
                let hour = prop.edt[4] as u32;
                let minute = prop.edt[5] as u32;
                let second = prop.edt[6] as u32;
                let raw_value =
                    u32::from_be_bytes([prop.edt[7], prop.edt[8], prop.edt[9], prop.edt[10]]);
                let meter_timestamp = Utc
                    .with_ymd_and_hms(year, month, day, hour, minute, second)
                    .single()
                    .ok_or_else(|| ProtocolError::InvalidPacket("invalid EA timestamp".into()))?;
                out.push(LowVoltageSmartMeterPayload::EnergyRaw {
                    meter_timestamp,
                    raw_value,
                });
            }
            (Esv::GetRes, 0xD3) => {
                if prop.edt.len() != 4 {
                    return Err(ProtocolError::InvalidPacket(
                        "D3 edt length must be 4".into(),
                    ));
                }
                let coeff =
                    u32::from_be_bytes([prop.edt[0], prop.edt[1], prop.edt[2], prop.edt[3]]);

                info!("parsed D3 coefficient: {coeff}");
                out.push(LowVoltageSmartMeterPayload::Coefficient(coeff));
            }
            (Esv::GetRes, 0xE1) => {
                if prop.edt.len() != 1 {
                    return Err(ProtocolError::InvalidPacket(
                        "E1 edt length must be 1".into(),
                    ));
                }
                let unit = match prop.edt[0] {
                    0x00 => 1.0,
                    0x01 => 0.1,
                    0x02 => 0.01,
                    0x03 => 0.001,
                    0x04 => 0.0001,
                    0x0A => 10.0,
                    0x0B => 100.0,
                    0x0C => 1000.0,
                    0x0D => 10000.0,
                    code => {
                        return Err(ProtocolError::InvalidPacket(format!(
                            "unknown E1 unit: {code:#x}"
                        )));
                    }
                };

                info!("parsed E1 unit: {unit} kWh");
                out.push(LowVoltageSmartMeterPayload::Unit(unit));
            }
            _ => {}
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_e7() {
        let p = "1081123402880105FF017201E7040000012C";
        let parsed = parse_low_voltage_smart_meter_hex(p).expect("parse failed");
        assert!(matches!(
            parsed.first(),
            Some(LowVoltageSmartMeterPayload::InstantPowerW(300))
        ));
    }
}
