use crate::logic;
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
            w!("AIO-Temp Rust + PawnIO · 2.0.0"),
            style | MB_SETFOREGROUND,
        )
    }
}
pub fn error(context: &str) -> String {
    let err = io::Error::last_os_error();
    let why=match err.raw_os_error(){
 Some(577|1275|4551|1277|1058)=>"\nWindows отклонила запуск. Проверьте журнал CodeIntegrity. Сохраните настройки защиты Windows.",
 Some(1060)=>"\nЗапустите установщик AIO-Temp Rust + PawnIO.",
 Some(50)=>"\nНужен поддерживаемый Intel с термодатчиком.",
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
pub fn cpu() -> Res<String> {
    use std::arch::x86_64::__cpuid;
    unsafe {
        let c = __cpuid(0);
        if c.eax < 6 || (c.ebx, c.edx, c.ecx) != (0x756e6547, 0x49656e69, 0x6c65746e) {
            return Err("Нужен процессор Intel Xeon E5 v3/v4.".into());
        }
        let id = __cpuid(1);
        if !logic::supported(id.eax) || id.edx & 32 == 0 || __cpuid(6).eax & 65 == 0 {
            return Err(format!(
                "CPUID {:08X} не поддерживается. Нужен Intel 06_3F или 06_4F с DTS.",
                id.eax
            ));
        }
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
        Ok(format!(
            "{} · CPUID {:08X}",
            String::from_utf8_lossy(&brand).trim_matches('\0').trim(),
            id.eax
        ))
    }
}

pub struct Sensor(File, u32);
const MODULE: &[u8] = include_bytes!("../../lite/third-party/PawnIO.Modules/IntelMSR.bin");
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
    pub fn open() -> Res<Self> {
        let f=connect().map_err(|e|format!("Доступ к PawnIO — {e}. Проверьте установку и перезагрузите ПК, если этого требует PawnIO."))?;
        let mut bytes = 0;
        if unsafe {
            DeviceIoControl(
                f.as_raw_handle(),
                (41394 << 16) | (0x821 << 2),
                MODULE.as_ptr().cast(),
                MODULE.len() as u32,
                null_mut(),
                0,
                &mut bytes,
                null_mut(),
            )
        } == 0
        {
            return Err(error("Загрузка IntelMSR"));
        }
        let mut s = Self(f, 0);
        s.1 = s.reg(0x1a2)?;
        if !(50..=125).contains(&((s.1 >> 16) & 255)) {
            return Err("Нет достоверного TjMax.".into());
        }
        Ok(s)
    }
    fn reg(&self, id: u16) -> Res<u32> {
        let buf = logic::request(id);
        let mut value = 0u64;
        let mut len = 0;
        if unsafe {
            DeviceIoControl(
                self.0.as_raw_handle(),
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
            return Err(error("Датчик IntelMSR"));
        }
        if len != 8 {
            return Err("Неполный ответ PawnIO".into());
        }
        Ok(value as u32)
    }
    pub fn read(&self) -> Res<(u32, &'static str)> {
        let package = self
            .reg(0x1b1)
            .ok()
            .and_then(|v| logic::temperature(self.1, v));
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
                logic::temperature(self.1, self.reg(0x19c).ok()?)
            });
            if original != 0 && SetThreadAffinityMask(thread, original) == 0 {
                return Err(error("Восстановление привязки потока"));
            }
            hot.and_then(|pair| crate::decode(8, pair))
                .ok_or("Нет показаний CPU Package и ядер через PawnIO".into())
        }
    }
}
