use std::net::Ipv6Addr;

use tracing::{debug, warn};

use crate::error::ProtocolError;

#[derive(Debug, Clone)]
pub enum WisunLineEvent {
    Event22, // This means the scan is ended
    Event24, // This means the PANA connection is failed
    Event25, // This means the PANA connection is successful
    ScanField { key: String, value: String },
    Ipv6Addr(String),
    ErxUdp { payload_hex: String },
    Other,
}

pub fn parse_line(line: &str) -> Result<WisunLineEvent, ProtocolError> {
    let line = line.trim_end_matches(['\r', '\n']);

    debug!(raw = %line, "received line");

    if line.starts_with("EVENT 22") {
        return Ok(WisunLineEvent::Event22);
    }
    if line.starts_with("EVENT 24") {
        return Ok(WisunLineEvent::Event24);
    }
    if line.starts_with("EVENT 25") {
        return Ok(WisunLineEvent::Event25);
    }
    // Read active scan result after received "EPANDESC"
    if let Some(rest) = line.strip_prefix("  ") {
        let mut parts = rest.splitn(2, ':');
        let key = parts.next().unwrap_or_default().trim().to_string();
        let value = parts.next().unwrap_or_default().trim().to_string();
        if key.is_empty() {
            return Err(ProtocolError::InvalidPacket("scan key empty".into()));
        }
        return Ok(WisunLineEvent::ScanField { key, value });
    }
    // For response of SKLL64 command. The line is just the IPv6 address, so we can parse it directly.
    if line.parse::<Ipv6Addr>().is_ok() {
        return Ok(WisunLineEvent::Ipv6Addr(line.to_string()));
    }
    if line.starts_with("ERXUDP") {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 9 {
            return Err(ProtocolError::InvalidPacket(
                "invalid ERXUDP columns".into(),
            ));
        }
        // Check port number is 0E1A (3610) which is used for echonet lite
        if cols[3] == "0E1A" {
            return Ok(WisunLineEvent::ErxUdp {
                payload_hex: cols[8].to_string(),
            });
        }
        warn!(raw = %line, "received ERXUDP with unsupported port, skipping");
    }

    Ok(WisunLineEvent::Other)
}

#[cfg(test)]
mod tests {
    use super::{WisunLineEvent, parse_line};

    #[test]
    fn parse_event_25() {
        let ev = parse_line("EVENT 25").expect("parse");
        assert!(matches!(ev, WisunLineEvent::Event25));
    }

    #[test]
    fn parse_erxudp() {
        let line = "ERXUDP fe80::1 fe80::2 0E1A 0E1A 1 0 0012 1081123402880105FF017201E7040000012C";
        let ev = parse_line(line).expect("parse");
        match ev {
            WisunLineEvent::ErxUdp { payload_hex } => {
                assert_eq!(payload_hex, "1081123402880105FF017201E7040000012C")
            }
            _ => panic!("unexpected event"),
        }
    }

    #[test]
    fn parse_ipv6_addr() {
        let ev = parse_line("FE80:0000:0000:0000:0280:8700:2018:1BC6").expect("parse");
        assert!(matches!(ev, WisunLineEvent::Ipv6Addr(_)));
    }

    #[test]
    fn non_ipv6_with_colon_is_other() {
        let ev = parse_line("raw=FE80:0000:0000:0000:0280:8700:2018:1BC6").expect("parse");
        assert!(matches!(ev, WisunLineEvent::Other));
    }
}
