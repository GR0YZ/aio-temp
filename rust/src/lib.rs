pub mod logic;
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
// Top-down BGRA for the 32-bit tray bitmap.
pub fn pixels(temp: Option<u32>) -> [u32; 1024] {
    const DIGITS: [[u8; 5]; 11] = [
        [7, 5, 5, 5, 7],
        [2, 6, 2, 2, 7],
        [7, 1, 7, 4, 7],
        [7, 1, 7, 1, 7],
        [5, 5, 7, 1, 1],
        [7, 4, 7, 1, 7],
        [7, 4, 7, 5, 7],
        [7, 1, 2, 2, 2],
        [7, 5, 7, 5, 7],
        [7, 5, 7, 1, 7],
        [0, 0, 7, 0, 0],
    ];
    let text = temp.map(|v| v.to_string()).unwrap_or("--".into());
    let scale = if text.len() > 2 { 2 } else { 4 };
    let col = match temp {
        None => 0xffbec5d0,
        Some(80..) => 0xffff6363,
        Some(65..) => 0xffffc34f,
        _ => 0xff58efb9,
    };
    let mut pixels = [0xff101825; 1024];
    let x = (32 - (text.len() * 4 - 1) * scale) / 2;
    let y = (32 - 5 * scale) / 2;
    for (i, c) in text.bytes().enumerate() {
        let digit = if c == b'-' { 10 } else { (c - b'0') as usize };
        for row in 0..5 * scale {
            for k in 0..3 * scale {
                if DIGITS[digit][row / scale] & (4 >> (k / scale)) != 0 {
                    pixels[(row + y) * 32 + x + i * 4 * scale + k] = col;
                }
            }
        }
    }
    pixels
}
