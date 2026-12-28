#![cfg_attr(not(test), windows_subsystem = "windows")]
#[path = "../wizard.rs"]
mod wizard;
const TITLE: &str = "AIO-Temp 1.0.2";
use aio_temp_rust::{
    startup::{self, destination, APP, SETUP},
    usb::Display,
    win::*,
};
use std::{
    fs, io,
    path::Path,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*, Storage::FileSystem::*, System::Registry::*, UI::WindowsAndMessaging::*,
};
use wizard::{show, Page, MORE, OK};
const DRIVER: &str = "PawnIO_setup.exe";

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
            if name == SETUP {
                // Never schedule the live install path for deletion. It may be reused before reboot.
                let retired = dir.with_extension(format!("remove-{}.exe", std::process::id()));
                if fs::rename(&path, &retired).is_ok() {
                    if unsafe {
                        MoveFileExW(
                            path_w(&retired).as_ptr(),
                            null(),
                            MOVEFILE_DELAY_UNTIL_REBOOT,
                        )
                    } != 0
                    {
                        pending = true;
                        continue;
                    }
                    let _ = fs::rename(retired, &path);
                }
            }
            return Err(format!("{} — {e}", path.display()));
        }
    }
    fs::remove_dir(dir).map_err(|e| format!("{} — {e}", dir.display()))?;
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
fn prepare(dir: &Path) -> Res<String> {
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

        Ok(format!("{temp} °C · {src}\n{model}\n{display}"))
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
fn safe_folder(dir: &Path) -> Res<()> {
    let md = fs::symlink_metadata(dir).map_err(|e| e.to_string())?;
    use std::os::windows::fs::MetadataExt;
    if md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err("Недопустимый каталог установки.".into());
    }
    Ok(())
}
fn check(dir: &Path) -> Res<()> {
    safe_folder(dir)?;
    for (name, bytes) in FILES.iter().take(2) {
        let path = dir.join(name);
        if fs::read(&path).map_err(|e| e.to_string())? != *bytes {
            return Err(format!("Файл {name} отличается от встроенной сборки. Удалите прежнюю сборку через «Установленные приложения» и запустите этот мастер снова."));
        }
    }
    Ok(())
}

fn registered(name: &str) -> Res<String> {
    let mut data = [0u16; 512];
    let mut len = std::mem::size_of_val(&data) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(KEY).as_ptr(),
            wide(name).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut len,
        )
    };
    if rc != 0 {
        return Err(format!("Запись установки {name} недоступна ({rc})."));
    }
    Ok(String::from_utf16_lossy(
        &data[..data.iter().position(|v| *v == 0).unwrap_or(data.len())],
    ))
}
fn update_version() -> Res<()> {
    let version = wide(env!("CARGO_PKG_VERSION"));
    let rc = unsafe {
        RegSetKeyValueW(
            HKEY_LOCAL_MACHINE,
            wide(KEY).as_ptr(),
            wide("DisplayVersion").as_ptr(),
            REG_SZ,
            version.as_ptr().cast(),
            (version.len() * 2) as u32,
        )
    };
    if rc != 0 {
        return Err(format!("Обновление записи Windows — {rc}"));
    }
    Ok(())
}
fn known_files(dir: &Path) -> Res<()> {
    safe_folder(dir)?;
    for file in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = file.map_err(|e| e.to_string())?;
        if !entry.file_type().map_err(|e| e.to_string())?.is_file()
            || !FILES
                .iter()
                .map(|f| f.0)
                .chain([SETUP])
                .any(|name| entry.file_name() == name)
        {
            return Err(format!(
                "Сохраните посторонний файл вне папки установки и повторите попытку.\n{}",
                entry.path().display()
            ));
        }
    }
    Ok(())
}
fn previous(dir: &Path) -> Res<()> {
    if registered("DisplayVersion")? != "1.0.1"
        || Path::new(&registered("InstallLocation")?) != dir
        || !dir.join(APP).is_file()
        || !dir.join(SETUP).is_file()
    {
        return Err(
            "Удалите старую версию через «Установленные приложения» и повторите попытку.".into(),
        );
    }
    known_files(dir)
}
// Keep the previous install intact until the new sensor probe succeeds.
fn swap(dir: &Path, stage: &Path, backup: &Path, commit: impl FnOnce() -> Res<()>) -> Res<()> {
    fs::rename(dir, backup).map_err(|e| format!("Закройте AIO-Temp и папку установки. {e}"))?;
    let result = fs::rename(stage, dir)
        .map_err(|e| e.to_string())
        .and_then(|_| {
            commit().inspect_err(|_| {
                let _ = fs::rename(dir, stage);
            })
        });
    if let Err(e) = result {
        fs::rename(backup, dir)
            .map_err(|f| format!("{e}\nПредыдущие файлы в {}\n{f}", backup.display()))?;
        return Err(e);
    }
    Ok(())
}
fn deploy(dir: &Path, upgrade: bool, on: bool) -> Res<(String, Vec<String>)> {
    let _guard = Instance::acquire()?;
    if upgrade {
        previous(dir)?
    }
    let temp = dir.with_extension(format!("stage-{}", std::process::id()));
    let backup = dir.with_extension(format!("backup-{}", std::process::id()));
    let target = if upgrade { temp.as_path() } else { dir };
    let details = prepare(target)?;
    let result = if upgrade {
        swap(dir, &temp, &backup, update_version)
    } else {
        register(dir)
    };
    if let Err(e) = result {
        if target.exists() {
            erase(target).map_err(|f| format!("{e}\n{f}"))?;
        }
        return Err(e);
    }
    let mut warnings = Vec::new();
    if upgrade {
        if let Err(e) = erase(&backup) {
            warnings.push(format!("Очистка предыдущей версии — {e}"))
        }
    }
    if let Err(e) = startup::shortcuts(true) {
        warnings.push(format!("Ярлыки — {e}"))
    }
    if let Err(e) = startup::configure(on) {
        warnings.push(format!("Автозапуск не подтверждён.\n{e}"))
    }
    Ok((details, warnings))
}
fn remove_app(dir: &Path) -> Res<()> {
    check(dir)?;
    if message(
        "Удалить AIO-Temp, ярлыки и задачу автозапуска? Драйвер PawnIO сохранится.",
        MB_YESNO | MB_DEFBUTTON2,
    ) != IDYES
    {
        return Ok(());
    }
    let _guard = Instance::acquire()?;
    known_files(dir)?;
    // The setup shortcut may use this folder as its working directory.
    if let Some(parent) = dir.parent() {
        std::env::set_current_dir(parent).map_err(|e| e.to_string())?;
    }
    if let Err(e) = startup::remove() {
        let prompt = format!("Не удалось проверить удаление задачи автозапуска.\n{e}\n\nПродолжить удаление приложения?");
        if message(&prompt, MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING) != IDYES {
            return Ok(());
        }
    }
    startup::shortcuts(false)?;
    let later = erase(dir)?;
    unregister()?;
    message(
        if later {
            "AIO-Temp удалена. Файл мастера будет удалён при перезагрузке."
        } else {
            "AIO-Temp удалена."
        },
        MB_OK,
    );
    Ok(())
}
fn launch(dir: &Path) -> Res<()> {
    check(dir)?;
    std::process::Command::new(dir.join(APP))
        .current_dir(dir)
        .spawn()
        .map_err(|e| format!("Запуск — {e}"))?;
    Ok(())
}
fn run() -> Res<()> {
    let dir = destination()?;
    if std::env::args_os().any(|a| a == "--remove") {
        return remove_app(&dir);
    }
    let exists = dir.try_exists().map_err(|e| e.to_string())?;
    let installed = exists && check(&dir).is_ok();
    let upgrade = exists && !installed;
    if upgrade {
        previous(&dir)?
    }
    let mut auto = if installed {
        match startup::enabled() {
            Ok(value) => value,
            Err(e) => {
                message(
                    &format!("Не удалось проверить автозапуск.\n\n{e}"),
                    MB_ICONWARNING,
                );
                false
            }
        }
    } else {
        true
    };
    let location = format!("Папка установки    {}", dir.display());
    loop {
        let (action, checked) = show(Page {
            title: if installed {
                "Настройки AIO-Temp"
            } else if upgrade {
                "Обновление AIO-Temp"
            } else {
                "Установка AIO-Temp"
            },
            summary: if installed {
                "Измените автозапуск или откройте приложение в трее."
            } else if upgrade {
                "Закройте AIO-Temp через меню значка в трее. Мастер проверит датчик перед заменой версии 1.0.1."
            } else {
                "Следите за температурой процессора в трее Windows и на USB-экране системы охлаждения."
            },
            detail: &location,
            hint: if installed {
                "При удалении приложения драйвер PawnIO сохранится."
            } else {
                "Если потребуется драйвер PawnIO, откроется его мастер."
            },
            primary: if installed {
                "Сохранить"
            } else if upgrade {
                "Обновить"
            } else {
                "Установить"
            },
            secondary: if installed {
                "Запустить"
            } else {
                "Отмена"
            },
            extra: if installed {
                "Удалить"
            } else {
                "Проверить ПК"
            },
            option: Some(auto),
        })?;
        auto = checked;
        match action {
            MORE if installed => return remove_app(&dir),
            MORE => {
                let model = cpu().map(|(model, _)| model).unwrap_or_else(|e| e);
                let usb = Display::find()
                    .map(|_| "USB-экран 5131:2007 найден.".to_string())
                    .unwrap_or_else(|e| e);
                let driver = if missing() {
                    "Для чтения температуры потребуется PawnIO."
                } else {
                    "Мастер проверит температуру при установке."
                };
                let detail = format!("{model}\n{usb}");
                let (back, _) = show(Page {
                    title: "Проверка компьютера",
                    summary: "Проверили тип процессора и подключение экрана. Файлы и настройки Windows не изменились.",
                    detail: &detail,
                    hint: driver,
                    primary: "Назад",
                    secondary: "",
                    extra: "",
                    option: None,
                })?;
                if back != OK {
                    return Ok(());
                }
            }
            OK | wizard::CANCEL if installed => {
                if let Err(e) = startup::configure(auto) {
                    message(
                        &format!("Не удалось сохранить автозапуск.\n\n{e}"),
                        MB_ICONWARNING,
                    );
                    if action == OK {
                        continue;
                    }
                }
                if action == wizard::CANCEL {
                    return launch(&dir);
                }
                return Ok(());
            }
            OK => {
                let (details, warnings) = match wizard::busy(|| deploy(&dir, upgrade, auto)) {
                    Ok(v) => v,
                    Err(e) => {
                        message(&e, MB_ICONERROR);
                        continue;
                    }
                };
                if !warnings.is_empty() {
                    message(&warnings.join("\n\n"), MB_ICONWARNING);
                }
                let hint = if !warnings.is_empty() {
                    "Проверьте параметры в меню значка в трее или в мастере."
                } else if auto {
                    "Автозапуск включён. Изменить его можно в меню значка в трее."
                } else {
                    "Автозапуск выключен. Для запуска откройте AIO-Temp в меню «Пуск»."
                };
                let (choice, _) = show(Page {
                    title: if upgrade { "Обновление завершено" } else { "Установка завершена" },
                    summary: "Датчик процессора работает. После запуска температура появится рядом с часами Windows.",
                    detail: &details,
                    hint,
                    primary: "Запустить",
                    secondary: "Готово",
                    extra: "",
                    option: None,
                })?;
                if choice == OK {
                    return launch(&dir);
                }
                return Ok(());
            }

            _ => return Ok(()),
        }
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
    fn update_can_rollback_and_retry() {
        let base = std::env::temp_dir().join(format!("aio-swap-{}", std::process::id()));
        let dir = base.join("installed");
        let next = base.join("stage");
        let backup = base.join("backup");
        fs::create_dir(&base).unwrap();
        fs::create_dir(&dir).unwrap();
        fs::create_dir(&next).unwrap();
        fs::write(dir.join(APP), b"old").unwrap();
        fs::write(next.join(APP), b"new").unwrap();
        fs::write(dir.join("personal"), b"keep").unwrap();
        assert!(known_files(&dir).is_err());
        fs::remove_file(dir.join("personal")).unwrap();
        known_files(&dir).unwrap();
        assert!(swap(&dir, &next, &backup, || Err("simulated failure".into())).is_err());
        assert_eq!(fs::read(dir.join(APP)).unwrap(), b"old");
        swap(&dir, &next, &backup, || Ok(())).unwrap();
        assert_eq!(fs::read(dir.join(APP)).unwrap(), b"new");
        assert_eq!(fs::read(backup.join(APP)).unwrap(), b"old");
        erase(&dir).unwrap();
        erase(&backup).unwrap();
        fs::remove_dir(base).unwrap();
    }
    #[test]
    fn install_path_is_fixed() {
        let dir = destination().unwrap();
        assert!(dir.is_absolute() && dir.ends_with(startup::NAME));
    }
}
