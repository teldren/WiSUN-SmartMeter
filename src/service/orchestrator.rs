use std::collections::HashMap;

use tokio::time::Duration;
use tracing::{debug, error, info, warn};

use crate::{
    config::Config,
    domain::echonet::frame::EchonetFrame,
    error::{AppError, SerialError, StateMachineError},
    service::{
        pipeline::{persist::write_measurement_with_retry, router::route_echonet_payload},
        workflow::{bootstrap::run_bootstrap_until_joined, connected::run_connected_session_loop},
    },
    storage::StorageWriter,
    wisun::{
        client::{SerialCommand, WisunClient},
        commands,
    },
};

pub mod session;

/// The main orchestrator that manages the WiSUN client lifecycle,
/// including bootstrapping, event handling, and measurement processing.
/// It uses the provided configuration and storage writer to interact with the WiSUN client and persist measurements.
pub struct ServiceOrchestrator {
    config: Config,
    writer: Box<dyn StorageWriter>,
}

impl ServiceOrchestrator {
    pub fn new(config: Config, writer: Box<dyn StorageWriter>) -> Self {
        Self { config, writer }
    }

    pub async fn run(&self) -> Result<(), AppError> {
        let mut reconnect_count = 0usize;

        loop {
            if reconnect_count > self.config.reconnect_max {
                return Err(
                    StateMachineError::InvalidTransition("reconnect_max exceeded".into()).into(),
                );
            }

            let session_result = tokio::select! {
                _ = tokio::signal::ctrl_c() => {
                    info!("shutdown signal received, stopping orchestrator loop\n------------------------------");
                    return Ok(());
                }
                res = self.run_session() => res,
            };

            match session_result {
                Ok(()) => {
                    info!("session ended normally, stopping orchestrator");
                    return Ok(());
                }
                Err(e) => {
                    reconnect_count += 1;
                    error!(error = %e, reconnect_count, "orchestrator cycle failed");
                    let jitter = rand::random_range(0..250u64);
                    let wait_ms = self
                        .config
                        .reconnect_backoff_ms
                        .saturating_mul(reconnect_count as u64)
                        .saturating_add(jitter);
                    tokio::time::sleep(Duration::from_millis(wait_ms)).await;
                }
            }
        }
    }

    async fn run_session(&self) -> Result<(), AppError> {
        // Start WiSun client
        let (client, event_rx) =
            WisunClient::start(&self.config.serial_device, self.config.serial_baudrate).await?;
        info!(
            "serial client started on {} at {} baud",
            self.config.serial_device, self.config.serial_baudrate
        );

        let session_result = async {
            // Run through the bootstrap process until we have a joined session, then enter the main connected session loop
            let mut session = run_bootstrap_until_joined(self, &client, event_rx).await?;

            // If we successfully joined, reset the reconnect count and enter the main session loop
            run_connected_session_loop(self, &client, &mut session).await
        }
        .await;

        if let Err(e) = client.shutdown().await {
            warn!(error = %e, "wisun client shutdown failed");
        }

        session_result
    }

    pub(crate) fn config(&self) -> &Config {
        &self.config
    }

    pub(crate) async fn configure_after_scan(
        &self,
        client: &WisunClient,
        scan_res: &HashMap<String, String>,
    ) -> Result<(), AppError> {
        let channel = scan_res
            .get("Channel")
            .ok_or_else(|| SerialError::Io("scan result missing Channel".into()))?;
        let pan_id = scan_res
            .get("Pan ID")
            .ok_or_else(|| SerialError::Io("scan result missing Pan ID".into()))?;
        let addr = scan_res
            .get("Addr")
            .ok_or_else(|| SerialError::Io("scan result missing Addr".into()))?;

        // Send configuration commands based on scan results
        // Sleep between commands to avoid overwhelming the device, as it may need time to process each command and update its state
        self.send_text(client, commands::sksreg_s2(channel)).await?;
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.send_text(client, commands::sksreg_s3(pan_id)).await?;
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.send_text(client, commands::skll64(addr)).await?;
        tokio::time::sleep(Duration::from_secs(1)).await;

        Ok(())
    }

    /// Handles an incoming Echonet payload by parsing it,
    /// routing it to the appropriate measurement extraction logic,
    /// and writing any resulting measurements to storage.
    pub(crate) async fn handle_echonet(
        &self,
        payload_hex: &str,
        coefficient: &mut Option<u32>,
        unit: &mut Option<f64>,
    ) {
        let frame = match EchonetFrame::from_hex(payload_hex) {
            Ok(frame) => {
                debug!("Echonet frame: {}", frame);
                frame
            }
            Err(err) => {
                warn!(error = %err, "failed to parse echonet frame");
                return;
            }
        };

        match route_echonet_payload(
            &frame,
            payload_hex,
            coefficient,
            unit,
            &self.config.sensor_id,
        ) {
            Ok(Some(measurements)) => {
                for m in measurements {
                    if let Err(e) =
                        write_measurement_with_retry(self.writer.as_ref(), &self.config, &m).await
                    {
                        warn!(error = %e, "failed to write measurement");
                    }
                }
            }
            Ok(None) => {
                debug!(
                    seoj = ?frame.seoj,
                    deoj = ?frame.deoj,
                    "echonet frame skipped due to unsupported SEOJ/DEOJ route"
                );
            }
            Err(e) => warn!(error = %e, "failed to route echonet payload"),
        }
    }

    pub(crate) async fn send_text<T: Into<Vec<u8>>>(
        &self,
        client: &WisunClient,
        cmd: T,
    ) -> Result<(), AppError> {
        self.send_raw(client, cmd.into()).await
    }

    pub(crate) async fn send_raw(
        &self,
        client: &WisunClient,
        body: Vec<u8>,
    ) -> Result<(), AppError> {
        client.send(SerialCommand { body }).await?;
        Ok(())
    }
}
