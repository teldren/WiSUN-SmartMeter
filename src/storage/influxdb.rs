use async_trait::async_trait;
use reqwest::{Client, StatusCode};
use tracing::debug;

use crate::{
    config::InfluxDbConfig,
    domain::measurement::{Measurement, MeasurementKind},
    error::StorageError,
};

use super::StorageWriter;

pub struct InfluxDbWriter {
    config: InfluxDbConfig,
    client: Client,
}

impl InfluxDbWriter {
    pub fn new(config: InfluxDbConfig) -> Self {
        Self {
            config,
            client: Client::new(),
        }
    }

    fn to_line_protocol(&self, m: &Measurement) -> String {
        let measurement_name = "wisun";
        let field_name = match m.kind {
            MeasurementKind::PowerW => "power_w",
            MeasurementKind::EnergyWh => "energy_wh",
        };
        let tags = format!("sensor_id={}", m.sensor_id);
        let ts_ns = m.received_at.timestamp_nanos_opt().unwrap_or(0);
        let meter_ts_ns = m
            .meter_timestamp
            .and_then(|ts| ts.timestamp_nanos_opt())
            .unwrap_or(0);
        format!(
            "{measurement_name},{tags} {field_name}={},meter_timestamp_ns={} {}",
            m.value, meter_ts_ns, ts_ns
        )
    }

    async fn write_line_protocol(&self, body: String) -> Result<(), StorageError> {
        let url = format!(
            "{}/api/v2/write?org={}&bucket={}&precision=ns",
            self.config.url.trim_end_matches('/'),
            self.config.org,
            self.config.bucket
        );

        let resp = self
            .client
            .post(url)
            .header("Authorization", format!("Token {}", self.config.token))
            .header("Content-Type", "text/plain; charset=utf-8")
            .body(body)
            .send()
            .await
            .map_err(|e| StorageError::Temporary(format!("request failed: {e}")))?;

        if resp.status().is_success() {
            return Ok(());
        }

        let status = resp.status();
        let text = resp
            .text()
            .await
            .unwrap_or_else(|_| "<body read failed>".into());
        debug!(%status, %text, "influxdb write failed");

        if is_temporary_status(status) {
            Err(StorageError::Temporary(format!(
                "influxdb temporary error {status}: {text}"
            )))
        } else {
            Err(StorageError::Permanent(format!(
                "influxdb permanent error {status}: {text}"
            )))
        }
    }
}

#[async_trait]
impl StorageWriter for InfluxDbWriter {
    async fn write_measurement(&self, measurement: &Measurement) -> Result<(), StorageError> {
        let lp = self.to_line_protocol(measurement);
        debug!(target: "storage.influxdb", "writing one measurement");
        self.write_line_protocol(lp).await
    }
}

fn is_temporary_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::TOO_MANY_REQUESTS
            | StatusCode::REQUEST_TIMEOUT
            | StatusCode::BAD_GATEWAY
            | StatusCode::SERVICE_UNAVAILABLE
            | StatusCode::GATEWAY_TIMEOUT
    ) || status.is_server_error()
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};

    use crate::{
        config::InfluxDbConfig,
        domain::measurement::{Measurement, MeasurementKind},
    };

    use super::InfluxDbWriter;

    #[test]
    fn line_protocol_contains_expected_fields() {
        let writer = InfluxDbWriter::new(InfluxDbConfig {
            url: "http://localhost:8086".into(),
            org: "org".into(),
            bucket: "bucket".into(),
            token: "token".into(),
        });
        let m = Measurement {
            sensor_id: "sensor-1".into(),
            kind: MeasurementKind::PowerW,
            value: 123.0,
            meter_timestamp: Some(Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap()),
            received_at: Utc::now(),
        };
        let lp = writer.to_line_protocol(&m);
        assert!(lp.contains("power_w=123"));
        assert!(lp.contains("meter_timestamp_ns="));
        assert!(lp.contains("sensor_id=sensor-1"));
    }
}
