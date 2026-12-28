use crate::logic::{self, Cpu, Reading};
use std::{
    fs::File,
    io,
    os::windows::{ffi::OsStrExt, io::AsRawHandle},
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        System::{SystemInformation::*, Threading::*, IO::DeviceIoControl},
        UI::WindowsAndMessaging::*,
    },
};
pub type Res<T> = Result<T, String>;
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn path_w(p: &Path) -> Vec<u16> {
    p.as_os_str().encode_wide().chain([0]).collect()
}
pub fn message(text: &str, style: u32) -> i32 {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(text).as_ptr(),
            w!("AIO-Temp 1.0.2"),
            style | MB_SETFOREGROUND,
        )
    }
}
pub fn error(context: &str) -> String {
    let err = io::Error::last_os_error();
    let why=match err.raw_os_error(){
 Some(577|1275|4551|1277|1058)=>"\nWindows отклонила запуск. Проверьте журнал CodeIntegrity. Сохраните настройки защиты Windows.",
 Some(1060)=>"\nЗапустите установщик AIO-Temp.",
 Some(50)=>"\nДатчик или операция не поддерживаются на этом ПК.",
 _=>""
 };
    format!("{context} — {err}{why}")
}
struct Lock(HANDLE);
pub struct Instance {
    _machine: Lock,
    _session: Lock,
}
impl Instance {
    pub fn acquire() -> Res<Self> {
        Ok(Self {
            _machine: Lock::take(w!("Global\\AioTempRustInstance"))?,
            _session: Lock::take(w!("AIO-Temp-SingleInstance"))?,
        })
    }
}
impl Lock {
    fn take(name: *const u16) -> Res<Self> {
        unsafe {
            let h = CreateMutexW(null(), 0, name);
            if h.is_null() {
                return Err(error("Блокировка запуска"));
            }
            let exists = GetLastError() == ERROR_ALREADY_EXISTS;
            let s = Self(h);
            if exists {
                return Err(
                    "Закройте AIO-Temp через меню значка в трее и повторите попытку.".into(),
                );
            }
            Ok(s)
        }
    }
}
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
pub fn cpu() -> Res<(String, Cpu)> {
    use std::arch::x86_64::__cpuid;
    unsafe {
        let c = __cpuid(0);
        if c.eax < 1 {
            return Err("CPUID недоступен.".into());
        }
        let mut vendor = [0u8; 12];
        for (bytes, reg) in vendor.chunks_exact_mut(4).zip([c.ebx, c.edx, c.ecx]) {
            bytes.copy_from_slice(&reg.to_le_bytes());
        }
        let id = __cpuid(1);
        let thermal = if c.eax >= 6 { __cpuid(6).eax } else { 0 };
        let kind=logic::detect(&vendor,id.eax,id.edx,thermal).ok_or_else(||format!("CPUID {:08X} — нет подходящего датчика. Требуется Intel с DTS или AMD семейства 17h, 19h, 1Ah.",id.eax))?;
        let mut len = 0;
        GetLogicalProcessorInformationEx(RelationProcessorPackage, null_mut(), &mut len);
        if !(8..=1048576).contains(&len) {
            return Err(error("Топология CPU"));
        }
        let mut buf = vec![0u64; (len as usize).div_ceil(8)];
        let info = buf
            .as_mut_ptr()
            .cast::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX>();
        if GetLogicalProcessorInformationEx(RelationProcessorPackage, info, &mut len) == 0 {
            return Err(error("Топология CPU"));
        }
        if (*info).Size != len || GetActiveProcessorGroupCount() != 1 {
            return Err("Поддерживается один сокет и одна группа процессоров.".into());
        }
        let mut brand = Vec::new();
        if __cpuid(0x80000000).eax >= 0x80000004 {
            for i in 2..=4 {
                let r = __cpuid(0x80000000 + i);
                for v in [r.eax, r.ebx, r.ecx, r.edx] {
                    brand.extend(v.to_le_bytes());
                }
            }
        }
        let source = match kind {
            Cpu::Intel { .. } => "Intel DTS",
            Cpu::Zen => "AMD Tctl",
        };
        Ok((
            format!(
                "{} · CPUID {:08X} · {source}",
                String::from_utf8_lossy(&brand).trim_matches('\0').trim(),
                id.eax
            ),
            kind,
        ))
    }
}
pub struct Sensor {
    device: File,
    cpu: Cpu,
    target: u32,
}
const INTEL: &[u8] = include_bytes!("../third-party/PawnIO.Modules/IntelMSR.bin");
const AMD: &[u8] = include_bytes!("../third-party/PawnIO.Modules/AMDFamily17.bin");

// The signed SMN module uses a shared PCI index/data pair. Hold the cross-session
// mutex on the sampling thread for exactly one read, including the error path.
struct PciGuard(Lock);
impl PciGuard {
    fn acquire() -> Res<Self> {
        Self::named(w!("Global\\Access_PCI"))
    }
    fn named(name: *const u16) -> Res<Self> {
        unsafe {
            let h = CreateMutexExW(
                null(),
                name,
                0,
                SYNCHRONIZATION_SYNCHRONIZE | MUTEX_MODIFY_STATE,
            );
            if h.is_null() {
                return Err(error("Мьютекс PCI"));
            }
            let lock = Lock(h);
            match WaitForSingleObject(h, 250) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(lock)),
                WAIT_TIMEOUT => {
                    Err("Доступ к PCI занят другим приложением. Повторите проверку.".into())
                }
                _ => Err(error("Ожидание PCI")),
            }
        }
    }
}
impl Drop for PciGuard {
    fn drop(&mut self) {
        unsafe {
            ReleaseMutex(self.0 .0);
        }
    }
}
fn connect() -> io::Result<File> {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(r"\\?\GLOBALROOT\Device\PawnIO")
}
pub fn missing() -> bool {
    matches!(connect(),Err(e) if matches!(e.raw_os_error(),Some(2|3)))
}
impl Sensor {
    pub fn open(cpu: Cpu) -> Res<Self> {
        let (module, label) = match cpu {
            Cpu::Intel { .. } => (INTEL, "Загрузка IntelMSR"),
            Cpu::Zen => (AMD, "Загрузка AMDFamily17"),
        };
        let f=connect().map_err(|e|format!("Доступ к PawnIO — {e}. Проверьте установку и перезагрузите ПК, если этого требует PawnIO."))?;
        let mut bytes = 0;
        if unsafe {
            DeviceIoControl(
                f.as_raw_handle(),
                (41394 << 16) | (0x821 << 2),
                module.as_ptr().cast(),
                module.len() as u32,
                null_mut(),
                0,
                &mut bytes,
                null_mut(),
            )
        } == 0
        {
            return Err(error(label));
        }
        let mut s = Self {
            device: f,
            cpu,
            target: 0,
        };
        if matches!(cpu, Cpu::Intel { .. }) {
            s.target = s.reg(Reading::Target)?;
            if !(50..=125).contains(&((s.target >> 16) & 255)) {
                return Err("Нет достоверного TjMax.".into());
            }
        }
        Ok(s)
    }
    fn reg(&self, id: Reading) -> Res<u32> {
        let buf = logic::request(id);
        let mut value = 0u64;
        let mut len = 0;
        if unsafe {
            DeviceIoControl(
                self.device.as_raw_handle(),
                (41394 << 16) | (0x841 << 2),
                buf.as_ptr().cast(),
                40,
                (&mut value as *mut u64).cast(),
                8,
                &mut len,
                null_mut(),
            )
        } == 0
        {
            return Err(error(match id {
                Reading::Tctl => "Датчик AMD Tctl",
                _ => "Датчик Intel DTS",
            }));
        }
        if len != 8 {
            return Err("Неполный ответ PawnIO".into());
        }
        Ok(value as u32)
    }
    pub fn read(&self) -> Res<(u32, &'static str)> {
        let (package, cores) = match self.cpu {
            Cpu::Zen => {
                let raw = {
                    let _lock = PciGuard::acquire()?;
                    self.reg(Reading::Tctl)?
                };
                return logic::tctl(raw)
                    .map(|t| (t, "AMD Tctl"))
                    .ok_or_else(|| "Недопустимое показание AMD Tctl.".into());
            }
            Cpu::Intel { package, cores } => (package, cores),
        };
        let package = if package {
            let value = self.reg(Reading::Package);
            if !cores {
                Some(
                    logic::temperature(self.target, value?)
                        .ok_or("Недостоверное показание CPU Package")?,
                )
            } else {
                value.ok().and_then(|v| logic::temperature(self.target, v))
            }
        } else {
            None
        };
        let mut mask = 0;
        let mut system = 0;
        unsafe {
            if package.is_none()
                && GetProcessAffinityMask(GetCurrentProcess(), &mut mask, &mut system) == 0
            {
                return Err(error("Маска процессоров"));
            }
            let thread = GetCurrentThread();
            let mut original = 0;
            let hot = logic::measure(package, mask, |bit| {
                let previous = SetThreadAffinityMask(thread, bit);
                if previous == 0 {
                    return None;
                }
                if original == 0 {
                    original = previous
                }
                logic::temperature(self.target, self.reg(Reading::Core).ok()?)
            });
            if original != 0 && SetThreadAffinityMask(thread, original) == 0 {
                return Err(error("Восстановление привязки потока"));
            }
            hot.and_then(|pair| crate::decode(8, pair))
                .ok_or("Нет показаний CPU Package и ядер через PawnIO".into())
        }
    }
}

#[cfg(test)]
#[test]
fn pci_lock_is_released_after_read_error() {
    fn attempt() -> Res<()> {
        let _held = PciGuard::named(w!("AIO-Temp.UnitTest.PCI"))?;
        assert!(
            std::thread::spawn(|| PciGuard::named(w!("AIO-Temp.UnitTest.PCI")).is_err())
                .join()
                .unwrap()
        );
        Err("неудачная выборка".into())
    }
    assert_eq!(attempt().unwrap_err(), "неудачная выборка");
    assert!(
        std::thread::spawn(|| PciGuard::named(w!("AIO-Temp.UnitTest.PCI")).is_ok())
            .join()
            .unwrap()
    );
}
