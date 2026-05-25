use tokio::time::{Duration, Instant, interval, timeout};
use tracing::{info, warn};

use crate::{
    domain::echonet::requests::{build_get_coefficient_and_unit_frame, build_get_now_power_frame},
    error::{AppError, SerialError},
    service::orchestrator::{ServiceOrchestrator, session::ConnectedSession},
    wisun::{
        client::{SerialEvent, WisunClient},
        commands,
        protocol::{WisunLineEvent, parse_line},
    },
};

const PHASE: &str = "connected session phase";

fn io_phase_error(message: impl Into<String>) -> AppError {
    SerialError::Io(format!("{PHASE}: {}", message.into())).into()
}

pub async fn run_connected_session_loop(
    orchestrator: &ServiceOrchestrator,
    client: &WisunClient,
    session: &mut ConnectedSession,
) -> Result<(), AppError> {
    let mut poller = interval(Duration::from_secs(
        orchestrator.config().poll_interval_sec.max(1),
    ));
    poller.reset_at(
        Instant::now() + Duration::from_secs(orchestrator.config().poll_interval_sec.max(1)),
    );
    let join_timeout = Duration::from_secs(orchestrator.config().join_timeout_sec.max(1));

    let request_frame = build_get_coefficient_and_unit_frame();
    let payload = request_frame
        .to_bytes()
        .map_err(|e| SerialError::Io(format!("failed to build echonet request: {e}")))?;
    let cmd = commands::build_sksendto(&session.ipv6_addr, &payload);
    orchestrator.send_raw(client, cmd).await?;

    info!("entering connected session, starting poll and event receive loop");
    loop {
        tokio::select! {
            _ = poller.tick() => {
                let request_frame = build_get_now_power_frame();
                let payload = request_frame
                    .to_bytes()
                    .map_err(|e| SerialError::Io(format!("failed to build echonet request: {e}")))?;
                let cmd = commands::build_sksendto(&session.ipv6_addr, &payload);

                if let Err(e) = orchestrator.send_raw(client, cmd).await {
                    session.state.send_failures = session.state.send_failures.saturating_add(1);
                    if session.state.send_failures > orchestrator.config().max_send_failures {
                        return Err(SerialError::Io("max send failures exceeded".into()).into());
                    }
                    return Err(e);
                }
            }
            ev = timeout(join_timeout, session.event_rx.recv()) => {
                match ev {
                    Err(_) => return Err(io_phase_error("timeout while waiting serial event")),
                    Ok(Some(SerialEvent::IoError(e))) => {
                        return Err(io_phase_error(format!("serial io error: {e}")));
                    }
                    Ok(Some(SerialEvent::Line(line))) => {
                        match parse_line(&line) {
                            Ok(WisunLineEvent::ErxUdp { payload_hex }) => {
                                orchestrator
                                    .handle_echonet(&payload_hex, &mut session.state.coefficient, &mut session.state.unit)
                                    .await;
                                session.state.send_failures = 0;
                            }
                            Ok(WisunLineEvent::Event24) => {
                                warn!("pana disconnected");
                                return Err(SerialError::Io("EVENT24".into()).into());
                            }
                            Ok(_) => {}
                            Err(e) => warn!(error = %e, "failed to parse serial line"),
                        }
                    }
                    Ok(None) => return Err(io_phase_error("serial event channel closed")),
                }
            }
        }
    }
}
