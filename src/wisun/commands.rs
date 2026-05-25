pub fn build_sksendto(ipv6_addr: &str, payload: &[u8]) -> Vec<u8> {
    let mut cmd = format!("SKSENDTO 1 {} 0E1A 1 {:04X} ", ipv6_addr, payload.len()).into_bytes();
    cmd.extend_from_slice(payload);
    cmd
}

pub fn skver() -> &'static str {
    "SKVER\r\n"
}

pub fn skscan(duration: u8) -> String {
    format!("SKSCAN 2 FFFFFFFF {}\r\n", duration)
}

pub fn sksetpwd(password: &str) -> String {
    format!("SKSETPWD C {}\r\n", password)
}

pub fn sksetrbid(rbid: &str) -> String {
    format!("SKSETRBID {}\r\n", rbid)
}

pub fn skjoin(ipv6_addr: &str) -> String {
    format!("SKJOIN {}\r\n", ipv6_addr)
}

pub fn sksreg_s2(channel: &str) -> String {
    format!("SKSREG S2 {}\r\n", channel)
}

pub fn sksreg_s3(pan_id: &str) -> String {
    format!("SKSREG S3 {}\r\n", pan_id)
}

pub fn skll64(addr: &str) -> String {
    format!("SKLL64 {}\r\n", addr)
}
