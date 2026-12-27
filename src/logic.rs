pub const PACKET_BYTES: usize = 8;
pub const PACKAGE: u32 = 1;
pub const CORES: u32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cpu {
    Intel { package: bool, cores: bool },
    Zen,
}

/// CPUID.0 vendor bytes in EBX, EDX, ECX order; leaf 1 signature and EDX, leaf 6 EAX.
pub fn detect(vendor: &[u8; 12], signature: u32, features: u32, thermal: u32) -> Option<Cpu> {
    let base = (signature >> 8) & 15;
    let family = if base == 15 {
        base + ((signature >> 20) & 255)
    } else {
        base
    };
    match vendor {
        b"GenuineIntel" if features & (1 << 5) != 0 && thermal & 65 != 0 => Some(Cpu::Intel {
            package: thermal & 64 != 0,
            cores: thermal & 1 != 0,
        }),
        b"AuthenticAMD" if matches!(family, 0x17 | 0x19 | 0x1a) => Some(Cpu::Zen),
        _ => None,
    }
}

/// THM_TCON_CUR_TMP in eighths of a degree. Tctl can include a model-specific offset.
pub fn tctl(raw: u32) -> Option<u32> {
    let shifted = raw & (1 << 19) != 0 || raw & (3 << 16) == (3 << 16);
    let eighths = (raw >> 21).checked_sub(if shifted { 49 * 8 } else { 0 })?;
    if !(8..=125 * 8).contains(&eighths) {
        return None;
    }
    Some((eighths + 4) / 8)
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
#[derive(Clone, Copy)]
pub enum Reading {
    Target,
    Package,
    Core,
    Tctl,
}
pub fn request(which: Reading) -> [u8; 40] {
    let mut buf = [0; 40];
    let (op, id): (&[u8; 14], u64) = match which {
        Reading::Target => (b"ioctl_read_msr", 0x1a2),
        Reading::Package => (b"ioctl_read_msr", 0x1b1),
        Reading::Core => (b"ioctl_read_msr", 0x19c),
        Reading::Tctl => (b"ioctl_read_smn", 0x59800),
    };
    buf[..14].copy_from_slice(op);
    buf[32..].copy_from_slice(&id.to_le_bytes());
    buf
}
