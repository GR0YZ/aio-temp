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
fn intel_uses_capabilities() {
    let intel = b"GenuineIntel";
    for signature in [0x306f2, 0x406f1, 0x906ea, 0x806f1, 0xb0671, 0xc0662] {
        assert_eq!(
            detect(intel, signature, 32, 65),
            Some(Cpu::Intel {
                package: true,
                cores: true
            })
        );
    }
    assert_eq!(
        detect(intel, 0x906ea, 32, 1),
        Some(Cpu::Intel {
            package: false,
            cores: true
        })
    );
    assert_eq!(
        detect(intel, 0x906ea, 32, 64),
        Some(Cpu::Intel {
            package: true,
            cores: false
        })
    );
    assert_eq!(detect(intel, 0x906ea, 0, 65), None);
    assert_eq!(detect(intel, 0x906ea, 32, 0), None);
    assert_eq!(detect(b"UnknownCPU12", 0x906ea, 32, 65), None);
}
#[test]
fn amd_family_selection() {
    for family in 15..=31 {
        let id = ((family - 15) << 20) | 0xf00;
        let expected = matches!(family, 0x17 | 0x19 | 0x1a).then_some(Cpu::Zen);
        assert_eq!(detect(b"AuthenticAMD", id, 0, 0), expected);
    }
    assert_eq!(detect(b"AuthenticAMD", 0x806f1, 32, 65), None);
}
#[test]
fn amd_range_rounding_and_invalid_data() {
    for mode in [0, 1 << 19, 3 << 16, (1 << 19) | (3 << 16)] {
        for n in 0..2048u32 {
            let x = n as i32 - if mode == 0 { 0 } else { 392 };
            let expected = if (8..=1000).contains(&x) {
                Some(((x + 4) / 8) as u32)
            } else {
                None
            };
            assert_eq!(tctl((n << 21) | mode), expected);
        }
    }
    assert_eq!(tctl(u32::MAX), None);
    assert_eq!(tctl(0), None);
    assert_eq!(tctl((100 * 8 << 21) | (1 << 19)), Some(51));
}
#[test]
fn amd_read_layout() {
    let r = request(Reading::Tctl);
    assert_eq!(&r[..15], b"ioctl_read_smn\0");
    assert_eq!(&r[15..32], &[0; 17]);
    assert_eq!(&r[32..], &[0, 0x98, 5, 0, 0, 0, 0, 0]);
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
    for size in [16, 20, 24, 32, 48] {
        let mut images = std::collections::HashSet::new();
        for t in (1..=125).map(Some).chain([None]) {
            let icon = pixels(t, size);
            assert_eq!(icon.len(), size * size);
            assert!(images.insert(icon.clone()));
            assert!(icon.iter().any(|v| *v == 0xffffffff));
            assert!(icon[0] >> 24 < 255);
            for argb in icon {
                for shift in [0, 8, 16] {
                    assert!((argb >> shift) & 255 <= argb >> 24);
                }
            }
        }
    }
    for (t, c) in [
        (None, 0xff585c68),
        (Some(51), 0xff2cac66),
        (Some(64), 0xff2cac66),
        (Some(65), 0xffe28e18),
        (Some(80), 0xfff04e4e),
    ] {
        assert_eq!(pixels(t, 16)[8], c);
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
    let r = request(Reading::Package);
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
    assert!(include_str!("bin/setup.rs").contains(&format!("AIO-Temp {v}")));
    assert!(include_str!("win.rs").contains(&format!("AIO-Temp {v}")));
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
        "third-party/PawnIO.Modules/PawnIO.Modules-0.2.12/AMDFamily17.p",
        "third-party/PawnIO.Modules/AMDFamily17.bin",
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
