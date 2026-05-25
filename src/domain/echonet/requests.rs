use crate::domain::echonet::frame::{EchonetFrame, EchonetProperty, Eoj, Epc, Esv, Tid};

pub fn build_get_now_power_frame() -> EchonetFrame {
    EchonetFrame {
        ehd1: 0x10,
        ehd2: 0x81,
        tid: Tid(0x1234),
        seoj: Eoj::Controller { instance: 0x01 },
        deoj: Eoj::LowVoltageSmartMeter { instance: 0x01 },
        esv: Esv::Get,
        opc: 1,
        properties: vec![EchonetProperty {
            epc: Epc(0xE7),
            pdc: 0,
            edt: vec![],
        }],
    }
}

pub fn build_get_coefficient_and_unit_frame() -> EchonetFrame {
    EchonetFrame {
        ehd1: 0x10,
        ehd2: 0x81,
        tid: Tid(0x1234),
        seoj: Eoj::Controller { instance: 0x01 },
        deoj: Eoj::LowVoltageSmartMeter { instance: 0x01 },
        esv: Esv::Get,
        opc: 2,
        properties: vec![
            EchonetProperty {
                epc: Epc(0xD3),
                pdc: 0,
                edt: vec![],
            },
            EchonetProperty {
                epc: Epc(0xE1),
                pdc: 0,
                edt: vec![],
            },
        ],
    }
}
