use crate::error::ProtocolError;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EchonetFrame {
    pub ehd1: u8,
    pub ehd2: u8,
    pub tid: Tid,
    pub seoj: Eoj,
    pub deoj: Eoj,
    pub esv: Esv,
    pub opc: u8,
    pub properties: Vec<EchonetProperty>,
}

impl fmt::Display for EchonetFrame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let props = self
            .properties
            .iter()
            .map(|p| format!("{:02X}({}):{}", p.epc.0, p.pdc, hex_upper(&p.edt)))
            .collect::<Vec<_>>()
            .join(",");

        write!(
            f,
            "EHD={:02X}{:02X} TID={:04X} SEOJ={} DEOJ={} ESV={} OPC={} EPCs=[{}]",
            self.ehd1, self.ehd2, self.tid.0, self.seoj, self.deoj, self.esv, self.opc, props
        )
    }
}

impl EchonetFrame {
    pub fn from_hex(packet_hex: &str) -> Result<Self, ProtocolError> {
        let bytes = decode_hex(packet_hex)?;
        Self::from_bytes(&bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ProtocolError> {
        if bytes.len() < 12 {
            return Err(ProtocolError::InvalidPacket(
                "echonet frame too short".into(),
            ));
        }

        let ehd1 = bytes[0];
        let ehd2 = bytes[1];

        if ehd1 != 0x10 || ehd2 != 0x81 {
            return Err(ProtocolError::InvalidPacket(format!(
                "unexpected EHD: {:02X} {:02X}",
                ehd1, ehd2
            )));
        }

        let tid = Tid(u16::from_be_bytes([bytes[2], bytes[3]]));
        let seoj = Eoj::from_bytes([bytes[4], bytes[5], bytes[6]]);
        let deoj = Eoj::from_bytes([bytes[7], bytes[8], bytes[9]]);
        let esv = Esv::from_u8(bytes[10]);
        let opc = bytes[11];

        let mut offset = 12usize;
        let mut properties = Vec::with_capacity(opc as usize);

        for idx in 0..opc {
            if bytes.len() < offset + 2 {
                return Err(ProtocolError::InvalidPacket(format!(
                    "property header is truncated at index {idx}"
                )));
            }

            let epc = Epc(bytes[offset]);
            let pdc = bytes[offset + 1];
            offset += 2;

            let edt_len = pdc as usize;
            if bytes.len() < offset + edt_len {
                return Err(ProtocolError::InvalidPacket(format!(
                    "property edt length mismatch at index {idx}: pdc={pdc}"
                )));
            }

            let edt = bytes[offset..offset + edt_len].to_vec();
            offset += edt_len;

            properties.push(EchonetProperty { epc, pdc, edt });
        }

        if offset != bytes.len() {
            return Err(ProtocolError::InvalidPacket(format!(
                "unexpected trailing bytes: {}",
                bytes.len() - offset
            )));
        }

        Ok(Self {
            ehd1,
            ehd2,
            tid,
            seoj,
            deoj,
            esv,
            opc,
            properties,
        })
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, ProtocolError> {
        let mut out = Vec::with_capacity(
            12 + self
                .properties
                .iter()
                .map(|p| 2 + p.edt.len())
                .sum::<usize>(),
        );

        out.push(self.ehd1);
        out.push(self.ehd2);
        out.extend_from_slice(&self.tid.0.to_be_bytes());
        out.extend_from_slice(&self.seoj.as_bytes());
        out.extend_from_slice(&self.deoj.as_bytes());
        out.push(self.esv.as_u8());
        out.push(self.opc);

        if self.opc as usize != self.properties.len() {
            return Err(ProtocolError::InvalidPacket(format!(
                "opc ({}) does not match properties length ({})",
                self.opc,
                self.properties.len()
            )));
        }

        for p in &self.properties {
            if p.pdc as usize != p.edt.len() {
                return Err(ProtocolError::InvalidPacket(format!(
                    "property pdc ({}) does not match edt length ({}) for epc {:02X}",
                    p.pdc,
                    p.edt.len(),
                    p.epc.0
                )));
            }
            out.push(p.epc.0);
            out.push(p.pdc);
            out.extend_from_slice(&p.edt);
        }

        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tid(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Epc(pub u8);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EchonetProperty {
    pub epc: Epc,
    pub pdc: u8,
    pub edt: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Esv {
    SetI,
    SetC,
    Get,
    InfReq,
    SetRes,
    GetRes,
    Inf,
    Unknown(u8),
}

impl Esv {
    pub fn from_u8(value: u8) -> Self {
        match value {
            0x60 => Self::SetI,
            0x61 => Self::SetC,
            0x62 => Self::Get,
            0x63 => Self::InfReq,
            0x71 => Self::SetRes,
            0x72 => Self::GetRes,
            0x73 => Self::Inf,
            other => Self::Unknown(other),
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::SetI => 0x60,
            Self::SetC => 0x61,
            Self::Get => 0x62,
            Self::InfReq => 0x63,
            Self::SetRes => 0x71,
            Self::GetRes => 0x72,
            Self::Inf => 0x73,
            Self::Unknown(v) => v,
        }
    }
}

impl fmt::Display for Esv {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SetI => write!(f, "SetI"),
            Self::SetC => write!(f, "SetC"),
            Self::Get => write!(f, "Get"),
            Self::InfReq => write!(f, "InfReq"),
            Self::SetRes => write!(f, "SetRes"),
            Self::GetRes => write!(f, "GetRes"),
            Self::Inf => write!(f, "Inf"),
            Self::Unknown(v) => write!(f, "Unknown({:02X})", v),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eoj {
    LowVoltageSmartMeter { instance: u8 },
    Controller { instance: u8 },
    NodeProfile { instance: u8 },
    Unknown([u8; 3]),
}

impl Eoj {
    pub fn from_bytes(raw: [u8; 3]) -> Self {
        match raw {
            [0x02, 0x88, instance] => Self::LowVoltageSmartMeter { instance },
            [0x05, 0xFF, instance] => Self::Controller { instance },
            [0x0E, 0xF0, instance] => Self::NodeProfile { instance },
            other => Self::Unknown(other),
        }
    }

    pub fn as_bytes(self) -> [u8; 3] {
        match self {
            Self::LowVoltageSmartMeter { instance } => [0x02, 0x88, instance],
            Self::Controller { instance } => [0x05, 0xFF, instance],
            Self::NodeProfile { instance } => [0x0E, 0xF0, instance],
            Self::Unknown(raw) => raw,
        }
    }
}

impl fmt::Display for Eoj {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LowVoltageSmartMeter { instance } => {
                write!(f, "LowVoltageSmartMeter({:02X})", instance)
            }
            Self::Controller { instance } => write!(f, "Controller({:02X})", instance),
            Self::NodeProfile { instance } => write!(f, "NodeProfile({:02X})", instance),
            Self::Unknown(raw) => write!(f, "Unknown({})", hex_upper(raw)),
        }
    }
}

fn decode_hex(packet_hex: &str) -> Result<Vec<u8>, ProtocolError> {
    if !packet_hex.len().is_multiple_of(2) {
        return Err(ProtocolError::InvalidPacket(
            "hex length must be even".into(),
        ));
    }

    let mut out = Vec::with_capacity(packet_hex.len() / 2);
    let mut i = 0usize;
    while i < packet_hex.len() {
        let part = &packet_hex[i..i + 2];
        let b = u8::from_str_radix(part, 16)
            .map_err(|_| ProtocolError::InvalidPacket(format!("invalid hex byte: {part}")))?;
        out.push(b);
        i += 2;
    }
    Ok(out)
}

fn hex_upper(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{:02X}", b))
        .collect::<String>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_single_property_e7() {
        let hex = "1081123402880105FF017201E7040000012C";
        let frame = EchonetFrame::from_hex(hex).expect("must parse");

        assert_eq!(frame.ehd1, 0x10);
        assert_eq!(frame.ehd2, 0x81);
        assert_eq!(frame.tid, Tid(0x1234));
        assert_eq!(frame.seoj, Eoj::LowVoltageSmartMeter { instance: 0x01 });
        assert_eq!(frame.deoj, Eoj::Controller { instance: 0x01 });
        assert_eq!(frame.esv, Esv::GetRes);
        assert_eq!(frame.opc, 1);
        assert_eq!(frame.properties.len(), 1);

        let p = &frame.properties[0];
        assert_eq!(p.epc, Epc(0xE7));
        assert_eq!(p.pdc, 4);
        assert_eq!(p.edt, vec![0x00, 0x00, 0x01, 0x2C]);
    }

    #[test]
    fn parse_two_properties() {
        let hex = "1081123402880105FF017202E70100E10101";
        let frame = EchonetFrame::from_hex(hex).expect("must parse");

        assert_eq!(frame.opc, 2);
        assert_eq!(frame.properties.len(), 2);
        assert_eq!(frame.properties[0].epc, Epc(0xE7));
        assert_eq!(frame.properties[0].pdc, 1);
        assert_eq!(frame.properties[1].epc, Epc(0xE1));
        assert_eq!(frame.properties[1].pdc, 1);
        assert_eq!(frame.properties[1].edt, vec![0x01]);
    }

    #[test]
    fn reject_odd_hex_length() {
        let err = EchonetFrame::from_hex("123").expect_err("must fail");
        let msg = err.to_string();
        assert!(msg.contains("hex length must be even"));
    }

    #[test]
    fn reject_truncated_property_data() {
        let hex = "1081123402880105FF017201E704000001";
        let err = EchonetFrame::from_hex(hex).expect_err("must fail");
        let msg = err.to_string();
        assert!(msg.contains("property edt length mismatch"));
    }

    #[test]
    fn reject_trailing_bytes() {
        let hex = "1081123402880105FF017201E7040000012CAA";
        let err = EchonetFrame::from_hex(hex).expect_err("must fail");
        let msg = err.to_string();
        assert!(msg.contains("unexpected trailing bytes"));
    }

    #[test]
    fn esv_round_trip() {
        assert_eq!(Esv::from_u8(0x60).as_u8(), 0x60);
        assert_eq!(Esv::from_u8(0x61).as_u8(), 0x61);
        assert_eq!(Esv::from_u8(0x72).as_u8(), 0x72);
        assert_eq!(Esv::from_u8(0xF0).as_u8(), 0xF0);
    }

    #[test]
    fn eoj_round_trip() {
        assert_eq!(
            Eoj::from_bytes([0x02, 0x88, 0x01]).as_bytes(),
            [0x02, 0x88, 0x01]
        );
        assert_eq!(
            Eoj::from_bytes([0x05, 0xFF, 0x01]).as_bytes(),
            [0x05, 0xFF, 0x01]
        );
        assert_eq!(
            Eoj::from_bytes([0x0E, 0xF0, 0x01]).as_bytes(),
            [0x0E, 0xF0, 0x01]
        );
    }

    #[test]
    fn frame_display_one_line() {
        let hex = "1081123402880105FF017201E7040000012C";
        let frame = EchonetFrame::from_hex(hex).expect("must parse");
        let line = frame.to_string();
        assert!(line.contains("SEOJ=LowVoltageSmartMeter(01)"));
        assert!(line.contains("DEOJ=Controller(01)"));
        assert!(line.contains("ESV=GetRes"));
        assert!(line.contains("EPCs=[E7(4):0000012C]"));
    }

    #[test]
    fn bytes_round_trip() {
        let hex = "1081123402880105FF017201E7040000012C";
        let frame = EchonetFrame::from_hex(hex).expect("must parse");
        let bytes = frame.to_bytes().expect("to bytes");
        let parsed = EchonetFrame::from_bytes(&bytes).expect("parse from bytes");
        assert_eq!(frame, parsed);
    }
}
