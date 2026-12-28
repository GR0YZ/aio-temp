#![cfg_attr(not(test), windows_subsystem = "windows")]
use aio_temp_rust::{pixels, startup, usb::Display, win::*};
use std::{
    mem::size_of,
    ptr::{null, null_mut},
    sync::{mpsc, Mutex},
    time::{Duration, Instant},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
};

const EVENT: u32 = WM_APP + 10;
const RESET: u32 = WM_APP + 11;
const AUTO: u32 = WM_APP + 13;
const DETAILS: u32 = WM_APP + 12;
const INTERVAL: Duration = Duration::from_secs(5);
unsafe fn make_icon(t: Option<u32>) -> HICON {
    let size = GetSystemMetrics(SM_CXSMICON).clamp(16, 96) as usize;
    let mut info = BITMAPINFO::default();
    let h = &mut info.bmiHeader;
    h.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    h.biWidth = size as i32;
    h.biHeight = -h.biWidth;
    h.biPlanes = 1;
    h.biBitCount = 32;
    let mut bits = null_mut();
    let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bitmap.is_null() {
        return null_mut();
    }
    std::ptr::copy_nonoverlapping(pixels(t, size).as_ptr(), bits.cast(), size * size);
    let opaque = vec![0u8; size.div_ceil(16) * 2 * size];
    let mask = CreateBitmap(size as i32, size as i32, 1, 1, opaque.as_ptr().cast());
    let icon = CreateIconIndirect(&ICONINFO {
        fIcon: 1,
        hbmColor: bitmap,
        hbmMask: mask,
        ..Default::default()
    });
    DeleteObject(mask);
    DeleteObject(bitmap);
    icon
}
fn notify(hwnd: HWND, t: Option<u32>, tip: &str, action: u32) -> bool {
    unsafe {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: EVENT,
            ..Default::default()
        };
        if action != NIM_DELETE {
            data.hIcon = make_icon(t);
            if data.hIcon.is_null() {
                return false;
            }
            for (dst, c) in data.szTip.iter_mut().take(127).zip(tip.encode_utf16()) {
                *dst = c;
            }
        }
        let ok = Shell_NotifyIconW(action, &data) != 0;
        if !data.hIcon.is_null() {
            DestroyIcon(data.hIcon);
        }
        ok
    }
}
enum Signal {
    Exit,
    Reset,
}
fn monitor(window: usize, sensor: Sensor, details: &Mutex<String>, rx: mpsc::Receiver<Signal>) {
    let hwnd = window as HWND;
    let mut screen = None;
    let mut usb = String::new();
    let mut next = Instant::now();
    let mut reconnect = next;
    let mut reading = Err(String::new());
    let mut shown = None;
    loop {
        let now = Instant::now();
        if now >= next {
            reading = sensor.read();
            next = now + INTERVAL;
        }
        if screen.is_none() && now >= reconnect {
            match Display::find() {
                Ok(d) => {
                    screen = Some(d);
                    usb = "USB 5131:2007 подключён".into()
                }
                Err(e) => usb = e,
            }
            reconnect = now + INTERVAL;
        }
        if let (Ok((t, _)), Some(d)) = (&reading, screen.as_mut()) {
            if let Err(e) = d.send(*t) {
                usb = e;
                screen = None;
                reconnect = now + INTERVAL;
            }
        }
        let (temp, desc) = match &reading {
            Ok((v, src)) => (Some(*v), format!("{v} °C · {src}")),
            Err(e) => (None, e.to_owned()),
        };
        let text = format!("{desc}\n{usb}");
        if shown.as_ref() != Some(&text) {
            *details.lock().unwrap() = text.clone();
            let action = if shown.is_some() { NIM_MODIFY } else { NIM_ADD };
            shown = notify(hwnd, temp, &text, action).then_some(text);
        }
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Signal::Exit) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Signal::Reset) => shown = None,
            _ => {}
        }
    }
    notify(hwnd, None, "", NIM_DELETE);
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        EVENT => {
            match lp as u32 {
                WM_LBUTTONDBLCLK => {
                    PostMessageW(hwnd, DETAILS, 0, 0);
                }
                WM_RBUTTONUP => {
                    let menu = CreatePopupMenu();
                    AppendMenuW(menu, MF_STRING, 1, w!("Температура и экран"));
                    let flag = if startup::enabled().unwrap_or(false) {
                        MF_CHECKED
                    } else {
                        MF_UNCHECKED
                    };
                    AppendMenuW(
                        menu,
                        MF_STRING | flag,
                        3,
                        w!("Запускать при входе в Windows"),
                    );
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                    AppendMenuW(menu, MF_STRING, 2, w!("Выход"));
                    let mut pt = POINT::default();
                    GetCursorPos(&mut pt);
                    SetForegroundWindow(hwnd);
                    let n = TrackPopupMenu(
                        menu,
                        TPM_RETURNCMD | TPM_RIGHTBUTTON,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        null(),
                    );
                    DestroyMenu(menu);
                    PostMessageW(
                        hwnd,
                        match n {
                            1 => DETAILS,
                            2 => WM_CLOSE,
                            3 => AUTO,
                            _ => WM_NULL,
                        },
                        0,
                        0,
                    );
                }
                _ => {}
            }
            0
        }
        WM_CLOSE | WM_ENDSESSION => {
            if msg == WM_CLOSE || wp != 0 {
                PostQuitMessage(0)
            }
            0
        }
        _ if msg >= 0xc000 && msg == RegisterWindowMessageW(w!("TaskbarCreated")) => {
            PostMessageW(hwnd, RESET, 0, 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
fn run() -> Res<()> {
    let startup = std::env::args_os().any(|a| a == "--startup");
    let _instance = match Instance::acquire() {
        Ok(lock) => lock,
        Err(_) if startup => return Ok(()),
        Err(e) => return Err(e),
    };
    let (cpu, kind) = cpu()?;
    // PawnIO can still be starting just after logon.
    let mut retries = if startup { 6 } else { 0 };
    let sensor = loop {
        match Sensor::open(kind) {
            Ok(sensor) => break sensor,
            Err(_) if retries > 0 => {
                retries -= 1;
                std::thread::sleep(Duration::from_secs(3));
            }
            Err(e) => return Err(e),
        }
    };
    if std::env::args_os().any(|a| a == "--check") {
        let (t, source) = sensor.read()?;
        let usb = Display::find()
            .and_then(|mut s| s.send(t))
            .map(|_| "USB — отчёт передан".into())
            .unwrap_or_else(|e| e);
        message(&format!("{cpu}\n{t} °C · {source}\n{usb}"), MB_OK);
        return Ok(());
    }
    unsafe {
        let h = GetModuleHandleW(null());
        let name = w!("AioTempRustWindow");
        let class = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: h,
            lpszClassName: name,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(error("Регистрация окна"));
        }
        let hwnd = CreateWindowExW(
            0,
            name,
            name,
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            h,
            null(),
        );
        if hwnd.is_null() {
            return Err(error("Создание окна"));
        }
        let details = Mutex::new("Запрос температуры…".to_string());
        let id = hwnd as usize;
        let (tx, rx) = mpsc::channel();
        std::thread::scope(|scope| {
            let info = &details;
            scope.spawn(move || monitor(id, sensor, info, rx));
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                match msg.message {
                    AUTO => {
                        let result = startup::enabled().and_then(|on| startup::configure(!on));
                        if let Err(e) = result {
                            message(
                                &format!("Не удалось изменить автозапуск.\n\n{e}"),
                                MB_ICONWARNING,
                            );
                        }
                    }
                    RESET => {
                        let _ = tx.send(Signal::Reset);
                    }
                    DETAILS => {
                        let text = info.lock().unwrap().clone();
                        message(&format!("{cpu}\n\n{text}"), MB_OK | MB_ICONINFORMATION);
                    }
                    _ => {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
            let _ = tx.send(Signal::Exit);
        });
        DestroyWindow(hwnd);
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        message(&e, MB_ICONERROR);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tray_icons_use_gdi() {
        unsafe {
            for temp in [None, Some(7), Some(56), Some(99), Some(105)] {
                let icon = make_icon(temp);
                assert!(!icon.is_null());
                assert_ne!(DestroyIcon(icon), 0);
            }
        }
    }
}
