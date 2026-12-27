pub const PACKET_BYTES: usize = 8;
pub const PACKAGE: u32 = 1;
pub const CORES: u32 = 2;

pub fn supported(id: u32) -> bool {
    let model = ((id >> 4) & 15) | ((id >> 12) & 240);
    ((id >> 8) & 15) == 6 && matches!(model, 0x3f | 0x4f)
}

pub fn temperature(target: u32, status: u32) -> Option<u32> {
    let tj = (target >> 16) & 255;
    let delta = (status >> 16) & 127;
    if (50..=125).contains(&tj) && status & 0x8000_0000 != 0 && tj > delta {
        Some(tj - delta)
    } else {
        None
    }
}

pub fn measure<F: FnMut(usize) -> Option<u32>>(
    package: Option<u32>,
    mut mask: usize,
    mut sample: F,
) -> Option<[u32; 2]> {
    if let Some(t) = package {
        return Some([t, PACKAGE]);
    }
    let mut hot = None;
    while mask != 0 {
        let bit = mask & mask.wrapping_neg();
        hot = hot.max(sample(bit));
        mask &= mask - 1;
    }
    hot.map(|t| [t, CORES])
}
pub fn request(register: u16) -> [u8; 40] {
    let mut buf = [0; 40];
    buf[..14].copy_from_slice(b"ioctl_read_msr");
    buf[32..34].copy_from_slice(&register.to_le_bytes());
    buf
}
