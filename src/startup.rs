// MIT. One interactive task for the protected machine-wide installation.
// Task Scheduler supplies the token. No passwords, shell commands or scripts.
use crate::win::{error, path_w, Res};
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
    ptr::null_mut,
};
use windows::{
    core::{ComInterface, BSTR, PCWSTR},
    Win32::{
        System::{Com::*, TaskScheduler::*},
        UI::Shell::{IShellLinkW, ShellLink},
    },
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::ConvertSidToStringSidW, *},
    System::Threading::*,
    UI::{
        Shell::{SHGetFolderPathW, CSIDL_COMMON_PROGRAMS, CSIDL_PROGRAM_FILES},
        WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId},
    },
};

pub const APP: &str = "AIO-Temp.exe";
pub const SETUP: &str = "Setup.exe";
pub const NAME: &str = "AIO-Temp Rust + PawnIO";
const TASK: &str = "AIO-Temp Rust";
const SOURCE: &str = "GR0YZ.AioTemp.Logon.";
fn folder(csidl: u32) -> Res<PathBuf> {
    let mut buf = [0; 260];
    if unsafe { SHGetFolderPathW(null_mut(), csidl as i32, null_mut(), 0, buf.as_mut_ptr()) } != 0
        || buf[0] == 0
    {
        return Err("Не удалось определить системную папку Windows.".into());
    }
    Ok(PathBuf::from(OsString::from_wide(
        &buf[..buf
            .iter()
            .position(|v| *v == 0)
            .ok_or("Слишком длинный путь")?],
    )))
}
pub fn destination() -> Res<PathBuf> {
    Ok(folder(CSIDL_PROGRAM_FILES)?.join(NAME))
}
struct Com;
impl Com {
    fn enter() -> Res<Self> {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).map_err(reason)?;
        }
        Ok(Self)
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
fn reason(e: windows::core::Error) -> String {
    format!("Windows — {e}")
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn sid_for(process: HANDLE) -> Res<String> {
    unsafe {
        let mut h = null_mut();
        if OpenProcessToken(process, TOKEN_QUERY, &mut h) == 0 {
            return Err(error("Учётная запись"));
        }
        let token = Handle(h);
        let mut buf = [0usize; 64];
        let mut size = 0;
        if GetTokenInformation(
            token.0,
            TokenUser,
            buf.as_mut_ptr().cast(),
            std::mem::size_of_val(&buf) as u32,
            &mut size,
        ) == 0
        {
            return Err(error("Владелец токена"));
        }
        let mut s = null_mut();
        if ConvertSidToStringSidW((*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut s) == 0 {
            return Err(error("SID"));
        }
        let result = PCWSTR(s).to_string().map_err(|e| e.to_string());
        LocalFree(s.cast());
        result
    }
}
fn user() -> Res<String> {
    sid_for(unsafe { GetCurrentProcess() })
}
fn require_desktop_user(sid: &str) -> Res<()> {
    unsafe {
        let shell = GetShellWindow();
        if shell.is_null() {
            return Err("Войдите в Windows под своей учётной записью администратора и откройте мастер снова.".into());
        }
        let mut pid = 0;
        GetWindowThreadProcessId(shell, &mut pid);
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return Err(error("Владелец рабочего стола"));
        }
        let process = Handle(h);
        if sid_for(process.0)? != sid {
            return Err("Войдите под своей учётной записью администратора. Мастер запущен от имени другого пользователя.".into());
        }
        Ok(())
    }
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn definition(dir: &Path, sid: &str) -> String {
    let exe = escape(&dir.join(APP).to_string_lossy());
    let cwd = escape(&dir.to_string_lossy());
    format!(
        r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
 <RegistrationInfo><Author>AIO-Temp</Author><Description>Показывать температуру процессора в трее</Description><Source>{SOURCE}{sid}</Source></RegistrationInfo>
 <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{sid}</UserId><Delay>PT8S</Delay></LogonTrigger></Triggers>
 <Principals><Principal id="User"><UserId>{sid}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
 <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>true</StartWhenAvailable><Enabled>true</Enabled><ExecutionTimeLimit>PT0S</ExecutionTimeLimit></Settings>
 <Actions Context="User"><Exec><Command>{exe}</Command><Arguments>--startup</Arguments><WorkingDirectory>{cwd}</WorkingDirectory></Exec></Actions>
</Task>"#
    )
}
struct Scheduler {
    root: ITaskFolder,
    name: BSTR,
    dir: PathBuf,
    _com: Com,
}
impl Scheduler {
    fn open() -> Res<Self> {
        unsafe {
            let com = Com::enter()?;
            let service: ITaskService =
                CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER).map_err(reason)?;
            service
                .Connect(
                    Default::default(),
                    Default::default(),
                    Default::default(),
                    Default::default(),
                )
                .map_err(reason)?;
            let root = service.GetFolder(&BSTR::from("\\")).map_err(reason)?;
            Ok(Self {
                root,
                name: BSTR::from(TASK),
                dir: destination()?,
                _com: com,
            })
        }
    }
    // Never replace a foreign task with the same display name.
    fn inspect(&self) -> Res<Option<(String, bool)>> {
        unsafe {
            let task = match self.root.GetTask(&self.name) {
                Ok(t) => t,
                Err(e) if e.code().0 as u32 == 0x80070002 => return Ok(None),
                Err(e) => return Err(reason(e)),
            };
            let conflict = "Имя задачи уже используется другой программой. Задача не изменена.";
            let def = task.Definition().map_err(reason)?;
            let mut source = BSTR::new();
            def.RegistrationInfo()
                .map_err(reason)?
                .Source(&mut source)
                .map_err(reason)?;
            let owner = source
                .to_string()
                .strip_prefix(SOURCE)
                .ok_or(conflict)?
                .to_owned();
            let actions = def.Actions().map_err(reason)?;
            let mut count = 0;
            actions.Count(&mut count).map_err(reason)?;
            if count != 1 {
                return Err(conflict.into());
            }
            let exec: IExecAction = actions
                .get_Item(1)
                .map_err(reason)?
                .cast()
                .map_err(reason)?;
            let mut exe = BSTR::new();
            let mut arg = BSTR::new();
            exec.Path(&mut exe).map_err(reason)?;
            exec.Arguments(&mut arg).map_err(reason)?;
            if Path::new(&exe.to_string()) != self.dir.join(APP) || arg.to_string() != "--startup" {
                return Err(conflict.into());
            }
            let triggers = def.Triggers().map_err(reason)?;
            triggers.Count(&mut count).map_err(reason)?;
            let mut enabled = windows::Win32::Foundation::VARIANT_BOOL::default();
            if count == 1 {
                let trigger: ILogonTrigger = triggers
                    .get_Item(1)
                    .map_err(reason)?
                    .cast()
                    .map_err(reason)?;
                trigger.Enabled(&mut enabled).map_err(reason)?;
            }
            Ok(Some((
                owner,
                task.Enabled().map_err(reason)?.as_bool() && enabled.as_bool(),
            )))
        }
    }
    fn status(&self, sid: &str) -> Res<bool> {
        match self.inspect()? {
            None => Ok(false),
            Some((owner, value)) if owner == sid => Ok(value),
            Some(_) => Err("Автозапуск уже настроен для другой учётной записи Windows.".into()),
        }
    }
    fn delete(&self) -> Res<()> {
        if self.inspect()?.is_some() {
            unsafe {
                self.root.DeleteTask(&self.name, 0).map_err(reason)?;
            }
            if self.inspect()?.is_some() {
                return Err("Не удалось удалить задачу.".into());
            }
        }
        Ok(())
    }
    fn set(&self, sid: &str, on: bool) -> Res<()> {
        let state = self.status(sid)?;
        if !on {
            return self.delete();
        }
        if !self.dir.join(APP).is_file() {
            return Err("Сначала установите AIO-Temp.".into());
        }
        if state {
            return Ok(());
        }
        let update = self.inspect()?.is_some();
        let xml = BSTR::from(definition(&self.dir, sid));
        unsafe {
            self.root
                .RegisterTask(
                    &self.name,
                    &xml,
                    if update { TASK_UPDATE.0 } else { TASK_CREATE.0 },
                    Default::default(),
                    Default::default(),
                    TASK_LOGON_INTERACTIVE_TOKEN,
                    Default::default(),
                )
                .map_err(reason)?;
        }
        if self.status(sid)? {
            Ok(())
        } else {
            Err("Планировщик не подтвердил включение автозапуска.".into())
        }
    }
}
pub fn enabled() -> Res<bool> {
    Scheduler::open()?.status(&user()?)
}
pub fn configure(on: bool) -> Res<()> {
    let sid = user()?;
    if on {
        require_desktop_user(&sid)?;
    }
    Scheduler::open()?.set(&sid, on)
}
pub fn remove() -> Res<()> {
    Scheduler::open()?.delete()
}
pub fn shortcuts(create: bool) -> Res<()> {
    let _com = Com::enter()?;
    let menu = folder(CSIDL_COMMON_PROGRAMS)?.join("AIO-Temp Rust");
    let dir = destination()?;
    if create {
        std::fs::create_dir_all(&menu).map_err(|e| e.to_string())?;
    }
    for (label, file) in [("AIO-Temp", APP), ("Настройка AIO-Temp", SETUP)] {
        let path = menu.join(format!("{label}.lnk"));
        if !create {
            if let Err(e) = std::fs::remove_file(path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(e.to_string());
                }
            }
            continue;
        }
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(reason)?;
            link.SetPath(PCWSTR(path_w(&dir.join(file)).as_ptr()))
                .map_err(reason)?;
            link.SetWorkingDirectory(PCWSTR(path_w(&dir).as_ptr()))
                .map_err(reason)?;
            let persist: IPersistFile = link.cast().map_err(reason)?;
            persist
                .Save(PCWSTR(path_w(&path).as_ptr()), true)
                .map_err(reason)?;
        }
    }
    if !create {
        let _ = std::fs::remove_dir(menu);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logon_definition() {
        let xml = definition(Path::new(r"C:\Program Files\R&D"), "S-1-5-21-99");
        assert!(xml.contains(r"<Command>C:\Program Files\R&amp;D\AIO-Temp.exe</Command>"));
        assert_eq!(xml.matches("<UserId>S-1-5-21-99</UserId>").count(), 2);
        assert!(xml.contains("<Delay>PT8S</Delay>"));
        assert!(xml.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
        assert!(xml.contains("<LogonType>InteractiveToken</LogonType>"));
    }
    #[test]
    #[ignore = "Disposable Windows CI runner only"]
    fn scheduler_roundtrip() {
        assert_eq!(std::env::var("GITHUB_ACTIONS").unwrap(), "true");
        assert_eq!(std::env::var("RUNNER_OS").unwrap(), "Windows");
        let mut s = Scheduler::open().unwrap();
        let id = format!("AIO-Temp CI {}", std::process::id());
        s.name = BSTR::from(id.as_str());
        s.dir = s.dir.with_file_name(&id);
        let sid = user().unwrap();
        assert!(s.inspect().unwrap().is_none());
        std::fs::create_dir(&s.dir).unwrap();
        let path = s.dir.join(APP);
        std::fs::copy(
            std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
                .join("System32/whoami.exe"),
            &path,
        )
        .unwrap();
        s.set(&sid, true).unwrap();
        assert!(s.status(&sid).unwrap());
        assert!(s.status("different").is_err());
        s.set(&sid, true).unwrap();
        s.set(&sid, false).unwrap();
        assert!(s.inspect().unwrap().is_none());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(&s.dir).unwrap();
    }
}
