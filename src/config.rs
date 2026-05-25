use std::env;

use dotenvy::dotenv;

use crate::error::ConfigError;

#[derive(Debug, Clone)]
pub struct Config {
    pub sensor_id: String,
    pub serial_device: String,
    pub serial_baudrate: u32,
    pub b_route_id: String,
    pub b_route_password: String,
    pub poll_interval_sec: u64,
    pub storage_backend: StorageBackend,
    pub retry_max: usize,
    pub retry_backoff_ms: u64,
    pub reconnect_max: usize,
    pub reconnect_backoff_ms: u64,
    pub bootstrap_timeout_sec: u64,
    pub join_timeout_sec: u64,
    pub max_send_failures: u32,
    pub influxdb: Option<InfluxDbConfig>,
    pub file_output: Option<FileOutputConfig>,
}

#[derive(Debug, Clone, Copy)]
pub enum StorageBackend {
    InfluxDb,
    File,
}

#[derive(Debug, Clone)]
pub struct InfluxDbConfig {
    pub url: String,
    pub org: String,
    pub bucket: String,
    pub token: String,
}

#[derive(Debug, Clone)]
pub struct FileOutputConfig {
    pub path: String,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenv();

        let storage_backend = match env_opt("STORAGE_BACKEND")
            .unwrap_or_else(|| "influxdb".to_string())
            .to_lowercase()
            .as_str()
        {
            "influxdb" => StorageBackend::InfluxDb,
            "file" => StorageBackend::File,
            _ => return Err(ConfigError::InvalidEnv("STORAGE_BACKEND")),
        };

        let influxdb = if matches!(storage_backend, StorageBackend::InfluxDb) {
            Some(InfluxDbConfig {
                url: env_req("INFLUXDB_URL")?,
                org: env_req("INFLUXDB_ORG")?,
                bucket: env_req("INFLUXDB_BUCKET")?,
                token: env_req("INFLUXDB_TOKEN")?,
            })
        } else {
            None
        };
        let file_output = if matches!(storage_backend, StorageBackend::File) {
            Some(FileOutputConfig {
                path: env_opt("FILE_OUTPUT_PATH")
                    .unwrap_or_else(|| "log/wisun-measurements.jsonl".to_string()),
            })
        } else {
            None
        };

        Ok(Self {
            sensor_id: env_req("SENSOR_ID")?,
            serial_device: env_req("SERIAL_PORT")?,
            serial_baudrate: env_parse("SERIAL_BAUDRATE").unwrap_or(115_200),
            b_route_id: env_req("RBID")?,
            b_route_password: env_req("RBPWD")?,
            poll_interval_sec: env_parse("INTERVAL").unwrap_or(5),
            storage_backend,
            retry_max: env_parse("RETRY_MAX").unwrap_or(5),
            retry_backoff_ms: env_parse("RETRY_BACKOFF_MS").unwrap_or(500),
            reconnect_max: env_parse("RECONNECT_MAX").unwrap_or(10),
            reconnect_backoff_ms: env_parse("RECONNECT_BACKOFF_MS").unwrap_or(1_000),
            bootstrap_timeout_sec: env_parse("BOOTSTRAP_TIMEOUT_SEC").unwrap_or(120),
            join_timeout_sec: env_parse("JOIN_TIMEOUT_SEC").unwrap_or(60),
            max_send_failures: env_parse("MAX_SEND_FAILURES").unwrap_or(360),
            influxdb,
            file_output,
        })
    }
}

fn env_req(key: &'static str) -> Result<String, ConfigError> {
    env::var(key).map_err(|_| ConfigError::MissingEnv(key))
}

fn env_opt(key: &'static str) -> Option<String> {
    env::var(key).ok()
}

fn env_parse<T: std::str::FromStr>(key: &'static str) -> Option<T> {
    env::var(key).ok().and_then(|v| v.parse::<T>().ok())
}
