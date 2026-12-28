pub mod logic;
#[cfg(windows)]
pub mod startup;
#[cfg(test)]
mod tests;
#[cfg(windows)]
pub mod usb;
#[cfg(windows)]
pub mod win;
pub fn report(t: u32, date: [u8; 8]) -> Option<[u8; 65]> {
    if !(1..=125).contains(&t) {
        return None;
    }
    let mut buf = [0; 65];
    buf[..5].copy_from_slice(&[1, 0, 1, 2, t as u8]);
    buf[26..34].copy_from_slice(&date);
    buf[38] = 5;
    buf[40] = 1;
    Some(buf)
}
pub fn decode(bytes: u32, [temp, source]: [u32; 2]) -> Option<(u32, &'static str)> {
    if bytes != logic::PACKET_BYTES as u32 || !(1..=125).contains(&temp) {
        return None;
    }
    match source {
        logic::PACKAGE => Some((temp, "CPU Package")),
        logic::CORES => Some((temp, "максимум по ядрам")),
        _ => None,
    }
}
mod icon;
pub use icon::pixels;
