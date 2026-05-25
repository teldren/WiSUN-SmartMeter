pub mod file;
pub mod influxdb;

use async_trait::async_trait;

use crate::{
    config::{Config, StorageBackend},
    domain::measurement::Measurement,
    error::StorageError,
    storage::{file::FileWriter, influxdb::InfluxDbWriter},
};

#[async_trait]
pub trait StorageWriter: Send + Sync {
    async fn write_measurement(&self, measurement: &Measurement) -> Result<(), StorageError>;
}

pub fn build_writer(config: &Config) -> Result<Box<dyn StorageWriter>, StorageError> {
    match config.storage_backend {
        StorageBackend::InfluxDb => {
            let influx = config
                .influxdb
                .as_ref()
                .ok_or_else(|| StorageError::Permanent("influxdb config is missing".into()))?;
            Ok(Box::new(InfluxDbWriter::new(influx.clone())))
        }
        StorageBackend::File => {
            let file_output = config
                .file_output
                .as_ref()
                .ok_or_else(|| StorageError::Permanent("file output config is missing".into()))?;
            Ok(Box::new(FileWriter::new(file_output.path.clone())?))
        }
    }
}
