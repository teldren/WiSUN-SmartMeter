use tokio::time::Duration;

use crate::{
    config::Config, domain::measurement::Measurement, error::StorageError, storage::StorageWriter,
};

pub async fn write_measurement_with_retry(
    writer: &dyn StorageWriter,
    config: &Config,
    measurement: &Measurement,
) -> Result<(), StorageError> {
    let mut attempts = 0usize;
    loop {
        match writer.write_measurement(measurement).await {
            Ok(()) => return Ok(()),
            Err(StorageError::Temporary(e)) => {
                attempts += 1;
                if attempts > config.retry_max {
                    return Err(StorageError::Temporary(format!("retry max exceeded: {e}")));
                }
                let sleep_ms = config.retry_backoff_ms.saturating_mul(attempts as u64);
                tokio::time::sleep(Duration::from_millis(sleep_ms)).await;
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use async_trait::async_trait;
    use chrono::Utc;

    use super::*;
    use crate::{
        config::{Config, StorageBackend},
        domain::measurement::{Measurement, MeasurementKind},
        error::StorageError,
        storage::StorageWriter,
    };

    struct MockWriter {
        calls: Arc<AtomicUsize>,
        fail_until: usize,
        permanent_on_first: bool,
    }

    #[async_trait]
    impl StorageWriter for MockWriter {
        async fn write_measurement(&self, _measurement: &Measurement) -> Result<(), StorageError> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            if self.permanent_on_first && call == 1 {
                return Err(StorageError::Permanent("permanent".into()));
            }
            if call <= self.fail_until {
                return Err(StorageError::Temporary("temporary".into()));
            }
            Ok(())
        }
    }

    fn test_config(retry_max: usize) -> Config {
        Config {
            sensor_id: "sensor-1".into(),
            serial_device: "dummy".into(),
            serial_baudrate: 115200,
            b_route_id: "id".into(),
            b_route_password: "pwd".into(),
            poll_interval_sec: 5,
            storage_backend: StorageBackend::File,
            retry_max,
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

    fn measurement() -> Measurement {
        Measurement {
            sensor_id: "sensor-1".into(),
            kind: MeasurementKind::PowerW,
            value: 123.0,
            meter_timestamp: None,
            received_at: Utc::now(),
        }
    }

    #[tokio::test]
    async fn retries_then_succeeds() {
        let calls = Arc::new(AtomicUsize::new(0));
        let writer = MockWriter {
            calls: calls.clone(),
            fail_until: 2,
            permanent_on_first: false,
        };
        let cfg = test_config(3);

        let result = write_measurement_with_retry(&writer, &cfg, &measurement()).await;
        assert!(result.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn returns_error_when_retry_max_exceeded() {
        let writer = MockWriter {
            calls: Arc::new(AtomicUsize::new(0)),
            fail_until: 10,
            permanent_on_first: false,
        };
        let cfg = test_config(2);

        let result = write_measurement_with_retry(&writer, &cfg, &measurement()).await;
        assert!(matches!(result, Err(StorageError::Temporary(_))));
    }

    #[tokio::test]
    async fn returns_permanent_error_without_retry() {
        let calls = Arc::new(AtomicUsize::new(0));
        let writer = MockWriter {
            calls: calls.clone(),
            fail_until: 0,
            permanent_on_first: true,
        };
        let cfg = test_config(3);

        let result = write_measurement_with_retry(&writer, &cfg, &measurement()).await;
        assert!(matches!(result, Err(StorageError::Permanent(_))));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
