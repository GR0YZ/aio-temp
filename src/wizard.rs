// MIT. Native Win32 controls with a DPI-scaled GDI background.
use super::{error, wide, Res, TITLE};
use std::{
    cell::Cell,
    ptr::{null, null_mut},
};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Controls::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const WIDTH: i32 = 580;
const HEIGHT: i32 = 454;
const INK: u32 = 0x142c33;
const MUTED: u32 = 0x536973;
const GREEN: u32 = 0x007859;
const PAPER: u32 = 0xffffff;
const FOOT: u32 = 0xf5f8f8;
const CARD: u32 = 0xecf8f3;
const CHOOSE: u32 = WM_APP + 4;
pub const OK: usize = 10;
pub const CANCEL: usize = 11;
pub const MORE: usize = 12;
const AUTO: usize = 13;

pub struct Page<'a> {
    pub title: &'a str,
    pub summary: &'a str,
    pub detail: &'a str,
    pub hint: &'a str,
    pub primary: &'a str,
    pub secondary: &'a str,
    pub extra: &'a str,
    pub option: Option<bool>,
}
struct View<'a> {
    page: Page<'a>,
    dpi: i32,
    tick: Cell<i32>,
    card: HBRUSH,
}
fn rgb(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
fn scale(n: i32, dpi: i32) -> i32 {
    (n * dpi + 48) / 96
}
fn font(size: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -size,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            w!("Segoe UI"),
        )
    }
}
struct Canvas {
    dc: HDC,
    dpi: i32,
}
impl Canvas {
    fn px(&self, n: i32) -> i32 {
        scale(n, self.dpi)
    }
    fn rect(&self, x: i32, y: i32, w: i32, h: i32) -> RECT {
        RECT {
            left: self.px(x),
            top: self.px(y),
            right: self.px(x + w),
            bottom: self.px(y + h),
        }
    }
    fn block(&self, mut r: RECT, c: u32, rad: i32) {
        unsafe {
            let b = CreateSolidBrush(rgb(c));
            if rad == 0 {
                FillRect(self.dc, &r, b);
            } else {
                let old = SelectObject(self.dc, b);
                let pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
                r.right += 1;
                r.bottom += 1;
                RoundRect(
                    self.dc,
                    r.left,
                    r.top,
                    r.right,
                    r.bottom,
                    self.px(rad * 2),
                    self.px(rad * 2),
                );
                SelectObject(self.dc, pen);
                SelectObject(self.dc, old);
            }
            DeleteObject(b);
        }
    }
    fn label(&self, mut r: RECT, text: &str, sz: i32, weight: i32, c: u32, flags: u32) {
        unsafe {
            let f = font(self.px(sz), weight);
            let old = SelectObject(self.dc, f);
            SetBkMode(self.dc, TRANSPARENT as i32);
            SetTextColor(self.dc, rgb(c));
            DrawTextW(
                self.dc,
                wide(text).as_ptr(),
                -1,
                &mut r,
                flags | DT_NOPREFIX,
            );
            SelectObject(self.dc, old);
            DeleteObject(f);
        }
    }
    // Decorative temperature trace. Render at device resolution, including edge coverage.
    fn banner(&self) {
        let w = self.px(WIDTH);
        let h = self.px(106);
        let mut pixels = vec![0u32; (w * h) as usize];
        let points = [
            (235., 90.),
            (282., 76.),
            (308., 82.),
            (352., 51.),
            (382., 63.),
            (410., 43.),
            (445., 69.),
            (476., 57.),
            (514., 26.),
            (540., 38.),
            (581., 21.),
        ];
        for i in 0..w {
            let x = i as f32 * 96. / self.dpi as f32;
            let pair = points.windows(2).find(|p| x <= p[1].0).unwrap();
            let ((a, b), (c, d)) = (pair[0], pair[1]);
            let t = ((x - a) / (c - a)).clamp(0., 1.);
            let line = b + (d - b) * t * t * (3. - 2. * t);
            let fade = ((x - 235.) / 190.).clamp(0., 1.);
            for j in 0..h {
                let y = j as f32 * 96. / self.dpi as f32;
                let area = if y > line { (106. - y) * 0.003 } else { 0. };
                let grid = if x % 32. < 1. || y % 28. < 1. {
                    0.045
                } else {
                    0.
                };
                let trace = (1.9 - (y - line).abs()).clamp(0., 1.);
                let dot = (6. - (x - 514.).hypot(y - 26.)).clamp(0., 1.);
                let light = (area + grid + trace).min(1.) * fade;
                let channel = |base: f32, end: f32| {
                    ((base + (end - base) * light) * (1. - dot) + 255. * dot) as u32
                };
                pixels[(j * w + i) as usize] = (channel(11., 80.) << 16)
                    | (channel(45. + x / 16., 227.) << 8)
                    | channel(48. + x / 40., 169.);
            }
        }
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        };
        unsafe {
            SetDIBitsToDevice(
                self.dc,
                0,
                0,
                w as u32,
                h as u32,
                0,
                0,
                0,
                h as u32,
                pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
            );
        }
        self.label(
            self.rect(30, 18, 230, 43),
            "AIO-Temp",
            32,
            700,
            PAPER,
            DT_SINGLELINE | DT_VCENTER,
        );
        self.label(
            self.rect(32, 62, 212, 23),
            &format!("Версия {}   ·   Windows x64", env!("CARGO_PKG_VERSION")),
            14,
            400,
            0xb6e5d7,
            DT_SINGLELINE,
        );
    }
    fn paint(&self, v: &View) {
        let p = &v.page;
        self.block(self.rect(0, 0, WIDTH, HEIGHT), PAPER, 0);
        self.banner();
        self.label(
            self.rect(32, 127, 516, 37),
            p.title,
            24,
            700,
            INK,
            DT_SINGLELINE | DT_VCENTER,
        );
        self.label(
            self.rect(32, 172, 516, 48),
            p.summary,
            16,
            400,
            MUTED,
            DT_WORDBREAK,
        );
        if p.option.is_some() {
            self.block(self.rect(32, 222, 516, 76), CARD, 10);
            self.label(
                self.rect(70, 263, 470, 28),
                "Через 8 секунд после входа в вашу учётную запись",
                14,
                400,
                MUTED,
                DT_SINGLELINE,
            );
            self.label(
                self.rect(32, 316, 516, 24),
                p.detail,
                14,
                500,
                INK,
                DT_SINGLELINE | DT_PATH_ELLIPSIS,
            );
        } else if p.primary.is_empty() {
            self.block(self.rect(32, 242, 516, 7), 0xdde8e6, 4);
            let t = v.tick.get() % 90;
            self.block(
                self.rect(32 + (45 - (t - 45).abs()) * 9, 242, 111, 7),
                GREEN,
                4,
            );
            self.label(
                self.rect(32, 275, 516, 55),
                p.detail,
                15,
                400,
                MUTED,
                DT_WORDBREAK,
            );
        } else {
            self.block(self.rect(32, 221, 516, 104), CARD, 10);
            self.label(
                self.rect(48, 233, 486, 84),
                p.detail,
                16,
                500,
                INK,
                DT_WORDBREAK | DT_END_ELLIPSIS,
            );
        }
        self.label(
            self.rect(32, 342, 516, 35),
            p.hint,
            14,
            400,
            MUTED,
            DT_WORDBREAK,
        );
        self.block(self.rect(0, 378, WIDTH, 76), FOOT, 0);
        self.block(self.rect(0, 378, WIDTH, 1), 0xe0e8e7, 0);
    }
    fn button(&self, v: &View, d: &DRAWITEMSTRUCT) {
        let id = d.CtlID as usize;
        let primary = id == OK;
        let pressed = d.itemState & ODS_SELECTED != 0;
        let hot = d.itemState & ODS_HOTLIGHT != 0;
        let (txt, ink) = match id {
            OK => (v.page.primary, PAPER),
            MORE => (
                v.page.extra,
                if v.page.extra == "Удалить" {
                    0xab3634
                } else {
                    GREEN
                },
            ),
            _ => (v.page.secondary, INK),
        };
        let mut r = d.rcItem;
        self.block(r, FOOT, 0);
        if id == CANCEL {
            self.block(r, 0xcad8d7, 8);
            unsafe {
                InflateRect(&mut r, -1, -1);
            }
        }
        let bg = if primary {
            if pressed {
                0x005940
            } else if hot {
                0x00694e
            } else {
                GREEN
            }
        } else if pressed || hot {
            0xe0efea
        } else if id == CANCEL {
            PAPER
        } else {
            FOOT
        };
        self.block(r, bg, 7);
        self.label(r, txt, 15, 600, ink, DT_SINGLELINE | DT_CENTER | DT_VCENTER);
        if d.itemState & ODS_FOCUS != 0 && d.itemState & ODS_NOFOCUSRECT == 0 {
            unsafe {
                InflateRect(&mut r, -4, -4);
                DrawFocusRect(self.dc, &r);
            }
        }
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const View;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let v = &*ptr;
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mem = CreateCompatibleDC(dc);
            let w = scale(WIDTH, v.dpi);
            let h = scale(HEIGHT, v.dpi);
            let bmp = CreateCompatibleBitmap(dc, w, h);
            let old = SelectObject(mem, bmp);
            Canvas {
                dc: mem,
                dpi: v.dpi,
            }
            .paint(v);
            BitBlt(dc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
            SelectObject(mem, old);
            DeleteObject(bmp);
            DeleteDC(mem);
            EndPaint(hwnd, &ps);
            return 0;
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            SetBkColor(wp as HDC, rgb(CARD));
            SetTextColor(wp as HDC, rgb(INK));
            return v.card as isize;
        }
        WM_DRAWITEM => {
            let d = &*(lp as *const DRAWITEMSTRUCT);
            Canvas {
                dc: d.hDC,
                dpi: v.dpi,
            }
            .button(v, d);
            return 1;
        }
        WM_COMMAND | WM_CLOSE => {
            let id = if msg == WM_CLOSE { 0 } else { wp & 65535 };
            if !v.page.primary.is_empty() && matches!(id, 0 | OK | MORE | CANCEL) {
                PostMessageW(hwnd, CHOOSE, id, 0);
            }
            return 0;
        }
        _ => {}
    }
    DefWindowProcW(hwnd, msg, wp, lp)
}

pub fn show(page: Page) -> Res<(usize, bool)> {
    display(page, || false)
}
pub fn busy<T: Send>(job: impl FnOnce() -> Res<T> + Send) -> Res<T> {
    std::thread::scope(|scope| {
        let worker = scope.spawn(job);
        let progress = Page {
            title: "Установка и проверка",
            summary: "Подготавливаем файлы и проверяем показания датчика.",
            detail:
                "Если откроется мастер PawnIO, завершите установку драйвера и вернитесь в это окно.",
            hint: "",
            primary: "",
            secondary: "",
            extra: "",
            option: None,
        };
        // A display error must never detach a deployment or lose its result.
        let _ = display(progress, || worker.is_finished());
        worker.join().map_err(|_| "Ошибка установки")?
    })
}
fn display(page: Page, finished: impl Fn() -> bool) -> Res<(usize, bool)> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = w!("AIO-Temp.Setup");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(instance, 1 as _),
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            return Err(error("Регистрация окна"));
        }
        let screen = GetDC(null_mut());
        let dpi = GetDeviceCaps(screen, LOGPIXELSX as i32).max(96);
        ReleaseDC(null_mut(), screen);
        let px = |n| scale(n, dpi);
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: px(WIDTH),
            bottom: px(HEIGHT),
        };
        AdjustWindowRect(&mut r, style, 0);
        let width = r.right - r.left;
        let height = r.bottom - r.top;
        let mut desktop = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut desktop as *mut RECT).cast(), 0);
        let hwnd = CreateWindowExW(
            0,
            class,
            wide(TITLE).as_ptr(),
            style,
            (desktop.right + desktop.left - width) / 2,
            (desktop.top + desktop.bottom - height) / 2,
            width,
            height,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(error("Окно установки"));
        }
        let view = View {
            page,
            dpi,
            tick: Cell::new(0),
            card: CreateSolidBrush(rgb(CARD)),
        };
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, &view as *const _ as isize);
        let p = &view.page;
        let f = font(px(16), 600);
        let result = (|| -> Res<(usize, bool)> {
            let mut focus = Vec::new();
            for (id, text, x, y, w, h) in [
                (
                    AUTO,
                    if p.option.is_some() {
                        "Запускать при входе в Windows"
                    } else {
                        ""
                    },
                    48,
                    231,
                    476,
                    30,
                ),
                (MORE, p.extra, 22, 396, 146, 40),
                (CANCEL, p.secondary, 274, 396, 112, 40),
                (OK, p.primary, 398, 396, 150, 40),
            ] {
                if text.is_empty() {
                    continue;
                }
                let kind = if id == AUTO {
                    BS_AUTOCHECKBOX
                } else {
                    BS_OWNERDRAW
                };
                let b = CreateWindowExW(
                    0,
                    w!("BUTTON"),
                    wide(text).as_ptr(),
                    WS_CHILD | WS_VISIBLE | WS_TABSTOP | kind as u32,
                    px(x),
                    px(y),
                    px(w),
                    px(h),
                    hwnd,
                    id as HMENU,
                    instance,
                    null(),
                );
                if b.is_null() {
                    return Err(error("Элементы мастера"));
                }
                SendMessageW(b, WM_SETFONT, f as usize, 0);
                if id == AUTO {
                    SendMessageW(b, BM_SETCHECK, p.option.unwrap_or(false) as usize, 0);
                }
                focus.push(b);
            }
            let busy = p.primary.is_empty();
            if busy && SetTimer(hwnd, 1, 45, None) == 0 {
                return Err(error("Индикатор выполнения"));
            }
            ShowWindow(hwnd, SW_SHOWNORMAL);
            UpdateWindow(hwnd);
            if !busy {
                SetFocus(GetDlgItem(hwnd, OK as i32));
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                if msg.hwnd == hwnd && msg.message == CHOOSE {
                    let checked = SendDlgItemMessageW(hwnd, AUTO as i32, BM_GETCHECK, 0, 0) == 1;
                    return Ok((msg.wParam, checked));
                }
                if busy && msg.message == WM_TIMER {
                    if finished() {
                        return Ok((0, false));
                    }
                    view.tick.set(view.tick.get() + 1);
                    let strip = RECT {
                        left: px(32),
                        top: px(240),
                        right: px(548),
                        bottom: px(252),
                    };
                    InvalidateRect(hwnd, &strip, 0);
                    continue;
                }
                if !busy && msg.message == WM_KEYDOWN {
                    let key = msg.wParam as u16;
                    if key == VK_ESCAPE {
                        return Ok((0, false));
                    }
                    if key == VK_TAB {
                        let n = focus.len();
                        let i = focus.iter().position(|&b| b == GetFocus()).unwrap_or(0);
                        let step = if GetKeyState(VK_SHIFT as i32) < 0 {
                            n - 1
                        } else {
                            1
                        };
                        SetFocus(focus[(i + step) % n]);
                        continue;
                    }
                    if key == VK_RETURN {
                        let id = GetDlgCtrlID(GetFocus()) as usize;
                        PostMessageW(
                            hwnd,
                            CHOOSE,
                            if matches!(id, CANCEL | MORE) { id } else { OK },
                            0,
                        );
                        continue;
                    }
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            Err(error("Окно установки"))
        })();
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        DestroyWindow(hwnd);
        DeleteObject(f);
        DeleteObject(view.card);
        result
    }
}
