use crate::{
    domain::{
        echonet::{
            frame::{EchonetFrame, Eoj},
            handlers::handle_meter_to_controller_payload,
        },
        measurement::Measurement,
    },
    error::ProtocolError,
};

pub fn route_echonet_payload(
    frame: &EchonetFrame,
    payload_hex: &str,
    coefficient: &mut Option<u32>,
    unit: &mut Option<f64>,
    sensor_id: &str,
) -> Result<Option<Vec<Measurement>>, ProtocolError> {
    match (&frame.seoj, &frame.deoj) {
        (Eoj::LowVoltageSmartMeter { .. }, Eoj::Controller { .. }) => {
            let measurements =
                handle_meter_to_controller_payload(payload_hex, coefficient, unit, sensor_id)?;
            Ok(Some(measurements))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::echonet::frame::EchonetFrame;

    #[test]
    fn routes_meter_to_controller_payload() {
        let payload_hex = "1081123402880105FF017201E7040000012C";
        let frame = EchonetFrame::from_hex(payload_hex).expect("frame parse");
        let mut coefficient = None;
        let mut unit = None;
        let sensor_id = "sensor-1";

        let result =
            route_echonet_payload(&frame, payload_hex, &mut coefficient, &mut unit, sensor_id)
                .expect("route failed");

        assert!(matches!(result, Some(v) if v.len() == 1));
    }

    #[test]
    fn skips_unsupported_route() {
        let payload_hex = "1081123405FF010288017201E7040000012C";
        let frame = EchonetFrame::from_hex(payload_hex).expect("frame parse");
        let mut coefficient = None;
        let mut unit = None;
        let sensor_id = "sensor-1";

        let result =
            route_echonet_payload(&frame, payload_hex, &mut coefficient, &mut unit, sensor_id)
                .expect("route failed");

        assert!(result.is_none());
    }
}
