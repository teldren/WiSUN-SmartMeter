use crate::error::StateMachineError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WisunState {
    Init,
    Scan,
    Configure,
    ResolveIpv6,
    Join,
}

#[derive(Debug, Clone, Copy)]
pub enum WisunEvent {
    Start,
    ScanDone,
    ConfigDone,
    Ipv6Resolved,
}

impl WisunState {
    pub fn transition(
        self,
        event: WisunEvent,
        _reconnect_exceeded: bool,
    ) -> Result<Self, StateMachineError> {
        use WisunEvent as E;
        use WisunState as S;

        let next = match (self, event) {
            (S::Init, E::Start) => S::Scan,
            (S::Scan, E::ScanDone) => S::Configure,
            (S::Configure, E::ConfigDone) => S::ResolveIpv6,
            (S::ResolveIpv6, E::Ipv6Resolved) => S::Join,
            _ => {
                return Err(StateMachineError::InvalidTransition(format!(
                    "state={self:?} event={event:?}"
                )));
            }
        };

        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::{WisunEvent, WisunState};

    #[test]
    fn bootstrap_path_works() {
        let mut s = WisunState::Init;
        s = s.transition(WisunEvent::Start, false).expect("start");
        s = s
            .transition(WisunEvent::ScanDone, false)
            .expect("scan done");
        s = s
            .transition(WisunEvent::ConfigDone, false)
            .expect("config done");
        s = s.transition(WisunEvent::Ipv6Resolved, false).expect("ipv6");
        assert_eq!(s, WisunState::Join);
    }
}
