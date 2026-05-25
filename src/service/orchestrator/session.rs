use tokio::sync::mpsc;

use crate::wisun::client::SerialEvent;

pub struct ConnectedSession {
    pub event_rx: mpsc::Receiver<SerialEvent>,
    pub ipv6_addr: String,
    pub state: SessionState,
}

pub struct SessionState {
    pub coefficient: Option<u32>,
    pub unit: Option<f64>,
    pub send_failures: u32,
}
