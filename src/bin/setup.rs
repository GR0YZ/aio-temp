#![cfg_attr(not(test), windows_subsystem = "windows")]
use aio_temp_rust::{usb::Display, win::*};
use std::{
    ffi::OsString,
    fs, io,
    mem::size_of,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::Registry::*,
        UI::{Controls::*, Shell::*, WindowsAndMessaging::*},
    },
};
const APP: &str = "AIO-Temp.exe";
const DRIVER: &str = "PawnIO_setup.exe";
const SETUP: &str = "Setup.exe";
const NAME: &str = "AIO-Temp Rust + PawnIO";
const KEY: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\AioTempRustPawnIO";
const FILES: [(&str, &[u8]); 8] = [
    (APP, include_bytes!("../../out/AIO-Temp.exe")),
    (DRIVER, include_bytes!("../../out/PawnIO_setup.exe")),
    (
        "COPYING-PawnIO-Modules.txt",
        include_bytes!("../../third-party/PawnIO.Modules/COPYING"),
    ),
    ("Source.zip", include_bytes!("../../out/Source.zip")),
    ("LICENSE", include_bytes!("../../LICENSE")),
    ("THIRD-PARTY.txt", include_bytes!("../../THIRD-PARTY.txt")),
    (
        "Rust-licenses.html",
        include_bytes!("../../Rust-licenses.html"),
    ),
    ("README.md", include_bytes!("../../README.md")),
];
fn destination() -> Res<PathBuf> {
    let mut buf = [0u16; 260];
    let hr = unsafe {
        SHGetFolderPathW(
            null_mut(),
            CSIDL_PROGRAM_FILES as i32,
            null_mut(),
            0,
            buf.as_mut_ptr(),
        )
    };
    if hr != 0 || buf[0] == 0 {
        return Err("Не удалось определить Program Files.".into());
    }
    Ok(PathBuf::from(OsString::from_wide(
        &buf[..buf
            .iter()
            .position(|v| *v == 0)
            .ok_or("Слишком длинный путь")?],
    ))
    .join(NAME))
}
fn choice(installed: bool) -> Res<i32> {
    let primary = if installed {
        w!("Запустить AIO-Temp\nПоказать температуру в трее")
    } else {
        w!("Установить и проверить\nПроверить PawnIO и запросить температуру")
    };
    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: 100,
            pszButtonText: primary,
        },
        TASKDIALOG_BUTTON {
            nButtonID: 101,
            pszButtonText: w!(
                "Проверить ПК\nОпределить датчик и проверить USB без установки драйвера"
            ),
        },
        TASKDIALOG_BUTTON {
            nButtonID: 102,
            pszButtonText: w!("Удалить\nУдалить AIO-Temp, сохранив PawnIO"),
        },
    ];
    let config=TASKDIALOGCONFIG{cbSize:size_of::<TASKDIALOGCONFIG>() as u32,dwFlags:TDF_USE_COMMAND_LINKS|TDF_ALLOW_DIALOG_CANCELLATION,dwCommonButtons:TDCBF_CANCEL_BUTTON,
 pszWindowTitle:w!("AIO-Temp 1.0.1"),
 pszMainInstruction:w!("Температура процессора"),
 pszContent:w!("Закройте другие версии AIO-Temp. Если драйвер отсутствует, откроется официальный мастер PawnIO 2.2.0. Завершите его установку со стандартными правами доступа. При удалении программы PawnIO останется в системе."),
 cButtons:if installed{3}else{2},pButtons:buttons.as_ptr(),nDefaultButton:100,cxWidth:300,..Default::default()};
    let mut action = 0;
    let hr = unsafe { TaskDialogIndirect(&config, &mut action, null_mut(), null_mut()) };
    if hr < 0 {
        return Err(format!("Ошибка мастера 0x{hr:08X}"));
    }
    Ok(action)
}
fn unregister() -> Res<()> {
    let status = unsafe { RegDeleteKeyW(HKEY_LOCAL_MACHINE, wide(KEY).as_ptr()) };
    if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
        Ok(())
    } else {
        Err(format!("Удаление записи Windows — {status}"))
    }
}
fn register(dir: &Path) -> Res<()> {
    unsafe {
        let mut key = null_mut();
        let mut disposition = 0;
        let rc = RegCreateKeyExW(
            HKEY_LOCAL_MACHINE,
            wide(KEY).as_ptr(),
            0,
            null(),
            0,
            KEY_SET_VALUE,
            null(),
            &mut key,
            &mut disposition,
        );
        if rc != 0 {
            return Err(format!("Регистрация программы — {rc}"));
        }
        if disposition != REG_CREATED_NEW_KEY {
            RegCloseKey(key);
            return Err("В реестре уже есть запись AioTempRustPawnIO.".into());
        }
        for (name, value) in [
            ("DisplayName", "AIO-Temp".to_string()),
            ("DisplayVersion", env!("CARGO_PKG_VERSION").into()),
            ("DisplayIcon", format!("{},0", dir.join(APP).display())),
            ("InstallLocation", dir.display().to_string()),
            (
                "UninstallString",
                format!("\"{}\" --remove", dir.join(SETUP).display()),
            ),
        ] {
            let data = wide(&value);
            let rc = RegSetValueExW(
                key,
                wide(name).as_ptr(),
                0,
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            );
            if rc != 0 {
                RegCloseKey(key);
                let _ = unregister();
                return Err(format!("Запись {name} — {rc}"));
            }
        }
        RegCloseKey(key);
        Ok(())
    }
}
fn erase(dir: &Path) -> Res<bool> {
    let mut pending = false;
    for name in FILES.iter().map(|f| f.0).chain([SETUP]) {
        let path = dir.join(name);
        if let Err(e) = fs::remove_file(&path) {
            if e.kind() == io::ErrorKind::NotFound {
                continue;
            }
            if name == SETUP
                && unsafe {
                    MoveFileExW(path_w(&path).as_ptr(), null(), MOVEFILE_DELAY_UNTIL_REBOOT)
                } != 0
            {
                pending = true;
                continue;
            }
            return Err(format!("{} — {e}", path.display()));
        }
    }
    if pending {
        if unsafe { MoveFileExW(path_w(dir).as_ptr(), null(), MOVEFILE_DELAY_UNTIL_REBOOT) } == 0 {
            return Err(error("Очистка каталога"));
        }
    } else {
        fs::remove_dir(dir).map_err(|e| format!("{} — {e}", dir.display()))?;
    }
    Ok(pending)
}
fn stage(dir: &Path) -> Res<()> {
    for (name, bytes) in FILES {
        fs::write(dir.join(name), bytes).map_err(|e| format!("{name} — {e}"))?;
    }
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    fs::copy(me, dir.join(SETUP)).map_err(|e| e.to_string())?;
    Ok(())
}
fn install(dir: &Path) -> Res<String> {
    let (model, kind) = cpu()?;
    fs::create_dir(dir).map_err(|e| format!("{} — {e}", dir.display()))?;

    let result = (|| -> Res<String> {
        stage(dir)?;
        if missing() {
            let status = std::process::Command::new(dir.join(DRIVER))
                .current_dir(dir)
                .status()
                .map_err(|e| format!("Запуск PawnIO — {e}"))?;
            if !status.success() && missing() {
                return Err(format!("Мастер PawnIO завершился с кодом {status}. Если требуется перезагрузка, выполните её и снова запустите установку."));
            }
        }
        let device = Sensor::open(kind)?;
        let (temp, src) = device.read()?;
        let display = Display::find()
            .and_then(|mut d| d.send(temp))
            .map(|_| "USB — отчёт передан".to_string())
            .unwrap_or_else(|e| e);
        register(dir)?;
        Ok(format!(
            "{model}\n{temp} °C · {src}\n{display}\n\n{}",
            dir.display()
        ))
    })();
    match result {
        Ok(info) => Ok(info),
        Err(e) => {
            match erase(dir) {
                Ok(_) => Err(format!(
                    "{e}\n\nУстановка отменена. Файлы приложения удалены. Установленный отдельно PawnIO сохраняется."
                )),
                Err(f) => Err(format!("{e}\nОчистка — {f}")),
            }
        }
    }
}
fn check(dir: &Path) -> Res<()> {
    let md = fs::symlink_metadata(dir).map_err(|e| e.to_string())?;
    use std::os::windows::fs::MetadataExt;
    if md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("Недопустимый каталог установки.".into());
    }
    for (name, bytes) in FILES.iter().take(2) {
        let path = dir.join(name);
        if fs::read(&path).map_err(|e| e.to_string())? != *bytes {
            return Err(format!("Файл {name} отличается от встроенной сборки. Удалите прежнюю сборку через «Установленные приложения» и запустите этот мастер снова."));
        }
    }
    Ok(())
}
fn run() -> Res<()> {
    let dir = destination()?;
    let installed = dir.try_exists().map_err(|e| e.to_string())?;
    let remove = std::env::args_os().any(|a| a == "--remove");
    loop {
        let option = if remove { 102 } else { choice(installed)? };
        if option == 101 {
            let cpu = cpu().map(|(model, _)| model).unwrap_or_else(|e| e);
            let usb = Display::find()
                .map(|_| "Экран 5131:2007 найден. Отчёт 65 байт.".into())
                .unwrap_or_else(|e| e);
            message(
                &format!(
                    "{cpu}\n\n{usb}\n\nДля проверки показаний выберите «Установить и проверить»."
                ),
                MB_ICONINFORMATION,
            );
            continue;
        }
        if option != 100 && option != 102 {
            return Ok(());
        }
        let guard = Instance::acquire()?;
        if installed {
            check(&dir)?;
        }
        if option == 102 {
            if !installed {
                return Err("Программа не установлена.".into());
            }
            if message(
                "Удалить AIO-Temp? Драйвер PawnIO сохранится.",
                MB_YESNO | MB_DEFBUTTON2,
            ) != IDYES
            {
                return Ok(());
            }

            unregister()?;
            let later = erase(&dir)?;
            message(
                if later {
                    "Программа удалена. Оставшиеся файлы установщика будут удалены после перезагрузки."
                } else {
                    "AIO-Temp удалена."
                },
                MB_OK,
            );
            return Ok(());
        }
        if !installed {
            let details = install(&dir)?;
            message(&format!("Установка завершена.\n\n{details}\n\nПосле закрытия окна приложение появится в трее."),MB_ICONINFORMATION);
        }
        drop(guard);
        std::process::Command::new(dir.join(APP))
            .current_dir(&dir)
            .spawn()
            .map_err(|e| format!("Запуск — {e}"))?;
        return Ok(());
    }
}
fn main() {
    if let Err(e) = run() {
        message(&e, MB_ICONERROR);
        std::process::exit(1)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_round_trip_without_service() {
        let dir = std::env::temp_dir().join(format!("aio-rust-{}-проверка", std::process::id()));
        fs::create_dir(&dir).unwrap();
        stage(&dir).unwrap();
        check(&dir).unwrap();
        for (name, bytes) in FILES {
            assert_eq!(fs::read(dir.join(name)).unwrap(), bytes);
        }
        fs::write(dir.join(DRIVER), b"invalid").unwrap();
        assert!(check(&dir).is_err());
        let keep = dir.join("unrelated");
        fs::write(&keep, b"keep").unwrap();
        assert!(erase(&dir).is_err());
        assert_eq!(fs::read(&keep).unwrap(), b"keep");
        fs::remove_file(keep).unwrap();
        fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn install_path_is_fixed() {
        let dir = destination().unwrap();
        assert!(dir.is_absolute() && dir.ends_with(NAME));
    }
}
