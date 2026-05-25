use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde::Serialize;
use tokio::{fs::File, io::AsyncWriteExt, sync::Mutex};

use crate::{
    domain::measurement::{Measurement, MeasurementKind},
    error::StorageError,
};

use super::StorageWriter;

pub struct FileWriter {
    file: Mutex<File>,
}

#[derive(Serialize)]
struct FileRecord {
    sensor_id: String,
    kind: &'static str,
    value: f64,
    meter_timestamp: Option<DateTime<Utc>>,
    received_at: DateTime<Utc>,
}

impl FileWriter {
    pub fn new(path: String) -> Result<Self, StorageError> {
        let std_path = std::path::PathBuf::from(path);
        if let Some(parent) = std_path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                StorageError::Permanent(format!("failed to create output directory: {e}"))
            })?;
        }
        let std_file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&std_path)
            .map_err(|e| StorageError::Permanent(format!("failed to open output file: {e}")))?;
        let file = File::from_std(std_file);
        Ok(Self {
            file: Mutex::new(file),
        })
    }

    fn to_record(m: &Measurement) -> FileRecord {
        let kind = match m.kind {
            MeasurementKind::PowerW => "power_w",
            MeasurementKind::EnergyWh => "energy_wh",
        };

        FileRecord {
            sensor_id: m.sensor_id.clone(),
            kind,
            value: m.value,
            meter_timestamp: m.meter_timestamp,
            received_at: m.received_at,
        }
    }
}

#[async_trait]
impl StorageWriter for FileWriter {
    async fn write_measurement(&self, measurement: &Measurement) -> Result<(), StorageError> {
        let record = Self::to_record(measurement);
        let mut line = serde_json::to_vec(&record)
            .map_err(|e| StorageError::Permanent(format!("failed to serialize record: {e}")))?;
        line.push(b'\n');

        let mut guard = self.file.lock().await;
        guard
            .write_all(&line)
            .await
            .map_err(|e| StorageError::Temporary(format!("failed to write record: {e}")))?;
        guard
            .flush()
            .await
            .map_err(|e| StorageError::Temporary(format!("failed to flush record: {e}")))?;
        Ok(())
    }
}
