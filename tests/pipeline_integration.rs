use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use async_trait::async_trait;
use chrono::{TimeZone, Utc};
use wisun_smart_meter::{
    config::{Config, StorageBackend},
    domain::echonet::frame::EchonetFrame,
    error::StorageError,
    service::pipeline::{persist::write_measurement_with_retry, router::route_echonet_payload},
    storage::StorageWriter,
};

struct FlakyWriter {
    calls: Arc<AtomicUsize>,
}

#[async_trait]
impl StorageWriter for FlakyWriter {
    async fn write_measurement(
        &self,
        _measurement: &wisun_smart_meter::domain::measurement::Measurement,
    ) -> Result<(), StorageError> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
        if call == 1 {
            return Err(StorageError::Temporary("first call fails".into()));
        }
        Ok(())
    }
}

fn test_config() -> Config {
    Config {
        sensor_id: "sensor-1".into(),
        serial_device: "dummy".into(),
        serial_baudrate: 115200,
        b_route_id: "id".into(),
        b_route_password: "pwd".into(),
        poll_interval_sec: 5,
        storage_backend: StorageBackend::File,
        retry_max: 2,
        retry_backoff_ms: 0,
        reconnect_max: 1,
        reconnect_backoff_ms: 1,
        bootstrap_timeout_sec: 1,
        join_timeout_sec: 1,
        max_send_failures: 1,
        influxdb: None,
        file_output: None,
    }
}

#[tokio::test]
async fn energy_pipeline_routes_and_persists_with_retry() {
    let sensor_id = "sensor-1";

    let mut coefficient = None;
    let mut unit = None;

    let coeff_payload = "1081123402880105FF017201D30400000002";
    let unit_payload = "1081123402880105FF017201E1010A";
    let energy_payload = "1081123402880105FF017301EA0B07E801020304050000000A";

    let coeff_frame = EchonetFrame::from_hex(coeff_payload).expect("coeff frame");
    let unit_frame = EchonetFrame::from_hex(unit_payload).expect("unit frame");
    let energy_frame = EchonetFrame::from_hex(energy_payload).expect("energy frame");

    let coeff_measurements = route_echonet_payload(
        &coeff_frame,
        coeff_payload,
        &mut coefficient,
        &mut unit,
        sensor_id,
    )
    .expect("coeff route")
    .expect("route should match");
    assert!(coeff_measurements.is_empty());
    assert_eq!(coefficient, Some(2));

    let unit_measurements = route_echonet_payload(
        &unit_frame,
        unit_payload,
        &mut coefficient,
        &mut unit,
        sensor_id,
    )
    .expect("unit route")
    .expect("route should match");
    assert!(unit_measurements.is_empty());
    assert_eq!(unit, Some(10.0));

    let measurements = route_echonet_payload(
        &energy_frame,
        energy_payload,
        &mut coefficient,
        &mut unit,
        sensor_id,
    )
    .expect("energy route")
    .expect("route should match");

    assert_eq!(measurements.len(), 1);
    assert_eq!(measurements[0].sensor_id, sensor_id);
    assert_eq!(measurements[0].value, 200.0);
    assert_eq!(
        measurements[0].meter_timestamp.unwrap(),
        Utc.with_ymd_and_hms(2024, 1, 2, 3, 4, 5).single().unwrap()
    );

    let writer_calls = Arc::new(AtomicUsize::new(0));
    let writer = FlakyWriter {
        calls: writer_calls.clone(),
    };
    let cfg = test_config();

    write_measurement_with_retry(&writer, &cfg, &measurements[0])
        .await
        .expect("write should retry then succeed");

    assert_eq!(writer_calls.load(Ordering::SeqCst), 2);
}
