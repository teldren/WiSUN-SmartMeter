use std::collections::HashMap;

use tokio::{sync::mpsc, time::Duration, time::timeout};
use tracing::{error, info};

use crate::{
    error::{AppError, SerialError},
    service::orchestrator::{
        ServiceOrchestrator,
        session::{ConnectedSession, SessionState},
    },
    wisun::{
        client::{SerialEvent, WisunClient},
        commands,
        protocol::{WisunLineEvent, parse_line},
        state::{WisunEvent, WisunState},
    },
};

const PHASE: &str = "bootstrap phase";

fn io_phase_error(message: impl Into<String>) -> AppError {
    SerialError::Io(format!("{PHASE}: {}", message.into())).into()
}

/// Bootstraps the WiSUN client until it successfully joins the echonet network, returning a ConnectedSession.
/// This function handles the initial configuration, scanning, and joining process, and listens for relevant serial events to track progress.
pub async fn run_bootstrap_until_joined(
    orchestrator: &ServiceOrchestrator,
    client: &WisunClient,
    mut event_rx: mpsc::Receiver<SerialEvent>,
) -> Result<ConnectedSession, AppError> {
    let mut state = WisunState::Init;
    let mut scan_res: HashMap<String, String> = HashMap::new();
    let mut ipv6_addr: Option<String> = None;
    let bootstrap_timeout = Duration::from_secs(orchestrator.config().bootstrap_timeout_sec.max(1));

    state = state.transition(WisunEvent::Start, false)?;

    // Send initial configuration commands
    orchestrator.send_text(client, commands::skver()).await?;
    tokio::time::sleep(Duration::from_secs(1)).await;
    orchestrator
        .send_text(
            client,
            commands::sksetpwd(&orchestrator.config().b_route_password),
        )
        .await?;
    tokio::time::sleep(Duration::from_secs(1)).await;
    orchestrator
        .send_text(
            client,
            commands::sksetrbid(&orchestrator.config().b_route_id),
        )
        .await?;
    tokio::time::sleep(Duration::from_secs(1)).await;
    orchestrator.send_text(client, commands::skscan(6)).await?;

    // Main event loop to process serial events during bootstrap
    loop {
        match timeout(bootstrap_timeout, event_rx.recv()).await {
            Err(_) => {
                return Err(io_phase_error("timeout while waiting serial event"));
            }
            Ok(Some(SerialEvent::IoError(e))) => {
                return Err(io_phase_error(format!("serial io error: {e}")));
            }
            Ok(Some(SerialEvent::Line(line))) => match parse_line(&line)? {
                WisunLineEvent::ScanField { key, value } => {
                    scan_res.insert(key, value);
                }
                WisunLineEvent::Event22 => {
                    state = state.transition(WisunEvent::ScanDone, false)?;
                    orchestrator.configure_after_scan(client, &scan_res).await?;
                    state = state.transition(WisunEvent::ConfigDone, false)?;
                }
                WisunLineEvent::Ipv6Addr(addr) => {
                    if state == WisunState::ResolveIpv6 {
                        ipv6_addr = Some(addr.clone());
                        state = state.transition(WisunEvent::Ipv6Resolved, false)?;
                        orchestrator
                            .send_text(client, commands::skjoin(&addr))
                            .await?;
                    }
                }
                WisunLineEvent::Event25 => {
                    info!("pana join succeeded");
                    let addr = ipv6_addr.ok_or_else(|| {
                        SerialError::Io("joined but ipv6 address is missing".into())
                    })?;
                    return Ok(ConnectedSession {
                        event_rx,
                        ipv6_addr: addr,
                        state: SessionState {
                            coefficient: None,
                            unit: None,
                            send_failures: 0,
                        },
                    });
                }
                WisunLineEvent::Event24 => {
                    return Err(SerialError::Io("EVENT24".into()).into());
                }
                WisunLineEvent::ErxUdp { payload_hex } => {
                    // Process does NOT reach here during bootstrap in normal flow.
                    error!(
                        "received unexpected UDP packet during bootstrap: payload={payload_hex}"
                    );
                }
                WisunLineEvent::Other => {}
            },
            Ok(None) => {
                return Err(io_phase_error("serial event channel closed"));
            }
        }
    }
}
