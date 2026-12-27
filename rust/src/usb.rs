use crate::{
    report,
    win::{error, Res},
};
use std::{
    ffi::OsString,
    fs::{File, OpenOptions},
    io::Write,
    mem::size_of,
    os::windows::{ffi::OsStringExt, io::AsRawHandle},
    ptr::{null, null_mut},
};
use windows_sys::{
    core::GUID,
    Win32::{
        Devices::{DeviceAndDriverInstallation::*, HumanInterfaceDevice::*},
        Foundation::*,
        System::SystemInformation::GetLocalTime,
    },
};
struct List(HDEVINFO);
impl Drop for List {
    fn drop(&mut self) {
        unsafe {
            SetupDiDestroyDeviceInfoList(self.0);
        }
    }
}
pub struct Display(File);
impl Display {
    pub fn find() -> Res<Self> {
        unsafe {
            let mut guid = GUID::default();
            HidD_GetHidGuid(&mut guid);
            let dev = SetupDiGetClassDevsW(
                &guid,
                null(),
                null_mut(),
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );
            if dev == -1 {
                return Err(error("Список HID"));
            }
            let list = List(dev);
            let mut last = "Экран USB 5131:2007 не найден.".to_string();
            for i in 0..4096 {
                let mut data = SP_DEVICE_INTERFACE_DATA {
                    cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32,
                    ..Default::default()
                };
                if SetupDiEnumDeviceInterfaces(list.0, null(), &guid, i, &mut data) == 0 {
                    if GetLastError() != ERROR_NO_MORE_ITEMS {
                        return Err(error("Поиск HID"));
                    }
                    break;
                }
                let mut len = 0;
                SetupDiGetDeviceInterfaceDetailW(
                    list.0,
                    &data,
                    null_mut(),
                    0,
                    &mut len,
                    null_mut(),
                );
                if !(8..=65536).contains(&len) {
                    continue;
                }
                let mut buf = vec![0u32; (len as usize).div_ceil(4)];
                let detail = buf.as_mut_ptr().cast::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>();
                (*detail).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
                if SetupDiGetDeviceInterfaceDetailW(
                    list.0,
                    &data,
                    detail,
                    len,
                    null_mut(),
                    null_mut(),
                ) == 0
                {
                    continue;
                }
                let units = std::slice::from_raw_parts(
                    buf.as_ptr().add(1).cast::<u16>(),
                    (len as usize - 4) / 2,
                );
                let Some(end) = units.iter().position(|v| *v == 0) else {
                    continue;
                };
                let path = OsString::from_wide(&units[..end]);
                if !path
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains("vid_5131&pid_2007")
                {
                    continue;
                }
                let f = match OpenOptions::new().read(true).write(true).open(path) {
                    Ok(f) => f,
                    Err(e) => {
                        last = format!("USB 5131:2007 — {e}");
                        continue;
                    }
                };
                let h = f.as_raw_handle();
                let mut attr = HIDD_ATTRIBUTES {
                    Size: size_of::<HIDD_ATTRIBUTES>() as u32,
                    ..Default::default()
                };
                if !HidD_GetAttributes(h, &mut attr)
                    || attr.VendorID != 0x5131
                    || attr.ProductID != 0x2007
                {
                    continue;
                }
                let mut pre = 0;
                if !HidD_GetPreparsedData(h, &mut pre) {
                    last = error("Дескриптор USB");
                    continue;
                }
                let mut caps = HIDP_CAPS::default();
                let status = HidP_GetCaps(pre, &mut caps);
                HidD_FreePreparsedData(pre);
                if status == HIDP_STATUS_SUCCESS && caps.OutputReportByteLength == 65 {
                    return Ok(Self(f));
                }
                last = "USB 5131:2007 — требуется выходной отчёт 65 байт.".into();
            }
            Err(last)
        }
    }
    pub fn send(&mut self, t: u32) -> Res<()> {
        let mut d = SYSTEMTIME::default();
        unsafe { GetLocalTime(&mut d) };
        let date = [
            (d.wYear / 100) as u8,
            (d.wYear % 100) as u8,
            d.wMonth as u8,
            d.wDay as u8,
            d.wHour as u8,
            d.wMinute as u8,
            d.wSecond as u8,
            d.wDayOfWeek as u8,
        ];
        let packet = report(t, date).ok_or("Ошибка температуры")?;
        match self.0.write(&packet) {
            Ok(65) => Ok(()),
            Ok(_) => Err("USB — неполная запись".into()),
            Err(e) => Err(format!("Запись USB — {e}")),
        }
    }
}
