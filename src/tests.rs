use super::{logic::*, *};
#[test]
fn all_thermal_fields() {
    let mut n = 0;
    for limit in 0..=255u32 {
        for delta in 0..128u32 {
            for valid in [0, 1u32] {
                let result = temperature(
                    (limit << 16) | 0xff00ffff,
                    (valid << 31) | (delta << 16) | 0x7f80ffff,
                );
                let actual = limit as i32 - delta as i32;
                let expected = if valid == 1 && limit >= 50 && limit <= 125 && actual >= 1 {
                    Some(actual as u32)
                } else {
                    None
                };
                assert_eq!(result, expected);
                n += 1;
            }
        }
    }
    assert_eq!(n, 65536);
}
#[test]
fn xeon_models() {
    for id in [0x306f2, 0x406f1] {
        assert!(supported(id));
    }
    for id in [0x306e4, 0x906ea, 0x406e3, 0x806f1, 0x40ff1] {
        assert!(!supported(id));
    }
}
#[test]
fn package_skips_core_loop() {
    assert_eq!(
        measure(Some(51), usize::MAX, |_| panic!()),
        Some([51, PACKAGE])
    );
}
#[test]
fn sparse_cpu_mask_and_invalid_samples() {
    let high = 1usize << (usize::BITS - 1);
    let mut visited = Vec::new();
    let t = measure(None, high | 0x15, |bit| {
        visited.push(bit);
        match bit {
            1 => Some(42),
            4 => None,
            16 => Some(57),
            _ => Some(45),
        }
    });
    assert_eq!(visited, [1, 4, 16, high]);
    assert_eq!(t, Some([57, CORES]));
    assert_eq!(measure(None, 0, |_| panic!()), None);
    assert_eq!(measure(None, 0xfffffff, |_| None), None);
}
#[test]
fn malformed_driver_replies() {
    for len in [0, 4, 7, 9, u32::MAX] {
        assert_eq!(decode(len, [42, PACKAGE]), None)
    }
    for bad in [
        [0, CORES],
        [126, PACKAGE],
        [43, 3],
        [u32::MAX, CORES],
        [42, 0],
    ] {
        assert_eq!(decode(8, bad), None)
    }
    assert_eq!(decode(8, [1, PACKAGE]), Some((1, "CPU Package")));
    assert_eq!(decode(8, [125, CORES]).unwrap().0, 125);
}
#[test]
fn lovingcool_packet() {
    let time = [20, 26, 12, 31, 23, 59, 58, 4];
    let p = report(56, time).unwrap();
    let data: Vec<_> = p.into_iter().enumerate().filter(|&(_, v)| v != 0).collect();
    assert_eq!(
        data,
        [
            (0, 1),
            (2, 1),
            (3, 2),
            (4, 56),
            (26, 20),
            (27, 26),
            (28, 12),
            (29, 31),
            (30, 23),
            (31, 59),
            (32, 58),
            (33, 4),
            (38, 5),
            (40, 1)
        ]
    );
    for t in 0..256 {
        assert_eq!(report(t, time).is_some(), (1..=125).contains(&t));
    }
}
#[test]
fn tray_renders_each_reading() {
    let images: std::collections::HashSet<_> = (1..=125)
        .map(|t| pixels(Some(t)))
        .chain([pixels(None)])
        .collect();
    assert_eq!(images.len(), 126);
    for (t, c) in [
        (None, 0xffbec5d0),
        (Some(64), 0xff58efb9),
        (Some(65), 0xffffc34f),
        (Some(80), 0xffff6363),
    ] {
        assert!(pixels(t).contains(&c));
    }
}
#[cfg(windows)]
#[test]
fn win32_probe_without_driver() {
    use win::*;
    let first = Instance::acquire().unwrap();
    assert!(Instance::acquire().is_err());
    drop(first);
    assert!(Instance::acquire().is_ok());
    println!("CPU: {:?}", cpu());
    println!("USB: {:?}", usb::Display::find().map(|_| ()));
    assert_eq!(std::mem::size_of::<windows_sys::Win32::Devices::DeviceAndDriverInstallation::SP_DEVICE_INTERFACE_DETAIL_DATA_W>(),8);
}
#[test]
fn pawnio_layout() {
    let r = request(0x1b1);
    assert_eq!(&r[..15], b"ioctl_read_msr\0");
    assert_eq!(&r[15..32], &[0; 17]);
    assert_eq!(&r[32..], &[177, 1, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn release_metadata_matches_cargo() {
    let v = env!("CARGO_PKG_VERSION");
    let resources = include_str!("../assets.rc");
    for key in ["FILEVERSION", "PRODUCTVERSION"] {
        assert!(resources.contains(&format!("{key} {},0", v.replace('.', ","))));
    }
    assert!(include_str!("../app.manifest").contains(&format!("version=\"{v}.0\"")));
    assert!(include_str!("bin/setup.rs").contains(&format!("PawnIO · {v}")));
    assert!(include_str!("win.rs").contains(&format!("PawnIO · {v}")));
}

#[test]
fn source_archive_includes_licenses_and_omits_installers() {
    let names: Vec<_> = include_str!("../source-files.txt").lines().collect();
    for file in [
        "LICENSE",
        "THIRD-PARTY.txt",
        "Rust-licenses.html",
        "third-party/PawnIO.Modules/COPYING",
        "third-party/PawnIO.Modules/PawnIO.Modules-0.2.12/IntelMSR.p",
        "src/bin/setup.rs",
        "src/bin/tray.rs",
        "build.ps1",
        "Cargo.lock",
    ] {
        assert!(names.contains(&file), "{file}");
    }
    for file in names {
        assert!(!file.starts_with('/') && !file.contains(".."));
        assert!(![".exe", ".sys", ".dll", ".zip", ".msi", ".cab"]
            .iter()
            .any(|ext| file.to_lowercase().ends_with(ext)));
    }
}
