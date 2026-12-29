use crate::config::{list, names, Config, Mode};
use crate::i18n::{local_status, Lang};
use crate::windows_audio::{self, executable_dir, Shared, State};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, COLORREF, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS,
    HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{
    CreateEventW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
const CLASS: PCWSTR = w!("HushifySettingsWindow");
const EVENT: PCWSTR = w!("Local\\Hushify.Stop.v1");
const TRAY: u32 = WM_APP + 10;
const SHOW: u32 = WM_APP + 11;
const ENABLE: i32 = 100;
const AUTOSTART: i32 = 101;
const FADE_PAUSE: i32 = 102;
const THRESHOLD: i32 = 103;
const ATTACK: i32 = 104;
const RELEASE: i32 = 105;
const FADE_OUT: i32 = 106;
const FADE_IN: i32 = 107;
const PERCENT: i32 = 108;
const IGNORE: i32 = 109;
const ONLY: i32 = 110;
const SYS: i32 = 111;
const STATUS: i32 = 112;
const APPLY: i32 = 113;
const EXIT: i32 = 114;
const OPEN: i32 = 115;
const HIDE: i32 = 116;
const EN: i32 = 117;
const RU: i32 = 118;
const FADE_ONLY: i32 = 119;
const PAUSE_ONLY: i32 = 120;
const AUTOPLAY: i32 = 121;
const STATUS_DETAIL: i32 = 122;
const HEADER: i32 = 130;
const TAG: i32 = 131;
const GENERAL: i32 = 132;
const ACTION: i32 = 133;
const DETECTION: i32 = 134;
const TRANSITIONS: i32 = 135;
const FILTERS: i32 = 136;
const PEAK_L: i32 = 137;
const ATTACK_L: i32 = 138;
const RELEASE_L: i32 = 139;
const OUT_L: i32 = 140;
const IN_L: i32 = 141;
const PCT_L: i32 = 142;
const IGNORE_L: i32 = 143;
const ONLY_L: i32 = 144;
const FOOTNOTE: i32 = 145;
const TIMER: usize = 1;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}
const BG: COLORREF = rgb(30, 30, 30);
const CARD: COLORREF = rgb(42, 42, 42);
const BORDER: COLORREF = rgb(61, 61, 61);
const FIELD: COLORREF = rgb(35, 35, 35);
const FG: COLORREF = rgb(245, 245, 245);
const SUB: COLORREF = rgb(175, 181, 178);
const GREEN: COLORREF = rgb(111, 227, 169);
const DEEP: COLORREF = rgb(16, 45, 33);
const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("Hushify");

fn startup_command() -> Option<String> {
    Some(format!(
        "\"{}\" --background",
        std::env::current_exe().ok()?.display()
    ))
}
unsafe fn startup_enabled() -> bool {
    let mut buffer = [0u16; 2048];
    let mut bytes = (buffer.len() * 2) as u32;
    if RegGetValueW(
        HKEY_CURRENT_USER,
        RUN_KEY,
        RUN_VALUE,
        RRF_RT_REG_SZ,
        None,
        Some(buffer.as_mut_ptr().cast()),
        Some(&mut bytes),
    ) != ERROR_SUCCESS
    {
        return false;
    }
    let actual = String::from_utf16_lossy(&buffer[..((bytes as usize / 2).min(buffer.len()))])
        .trim_end_matches('\0')
        .to_string();
    startup_command().is_some_and(|s| s.eq_ignore_ascii_case(&actual))
}
unsafe fn set_startup(on: bool) -> bool {
    let mut h = HKEY::default();
    if RegCreateKeyExW(
        HKEY_CURRENT_USER,
        RUN_KEY,
        None,
        PCWSTR::null(),
        REG_OPTION_NON_VOLATILE,
        KEY_SET_VALUE,
        None,
        &mut h,
        None,
    ) != ERROR_SUCCESS
    {
        return false;
    }
    let result = if on {
        if let Some(cmd) = startup_command() {
            let chars = wide(&cmd);
            let bytes = std::slice::from_raw_parts(chars.as_ptr().cast::<u8>(), chars.len() * 2);
            RegSetValueExW(h, RUN_VALUE, None, REG_SZ, Some(bytes)) == ERROR_SUCCESS
        } else {
            false
        }
    } else {
        let r = RegDeleteValueW(h, RUN_VALUE);
        r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND
    };
    let _ = RegCloseKey(h);
    result
}

struct Theme {
    bg: HBRUSH,
    card: HBRUSH,
    field: HBRUSH,
    font: HFONT,
    title: HFONT,
    section: HFONT,
    small: HFONT,
}
unsafe fn font(size: i32, weight: i32) -> HFONT {
    CreateFontW(
        -size,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        CLEARTYPE_QUALITY,
        0,
        w!("Segoe UI"),
    )
}
impl Theme {
    unsafe fn new() -> Self {
        Self {
            bg: CreateSolidBrush(BG),
            card: CreateSolidBrush(CARD),
            field: CreateSolidBrush(FIELD),
            font: font(15, 400),
            title: font(29, 600),
            section: font(17, 600),
            small: font(13, 400),
        }
    }
}
impl Drop for Theme {
    fn drop(&mut self) {
        unsafe {
            for h in [
                self.bg.0,
                self.card.0,
                self.field.0,
                self.font.0,
                self.title.0,
                self.section.0,
                self.small.0,
            ] {
                if !h.is_null() {
                    let _ = DeleteObject(HGDIOBJ(h));
                }
            }
        }
    }
}
struct Ui {
    state: State,
    dir: PathBuf,
    stop: HANDLE,
    icon: HICON,
    tray: Cell<bool>,
    taskbar: u32,
    last_status: RefCell<String>,
    lang: Cell<Lang>,
    enabled: Cell<bool>,
    autostart: Cell<bool>,
    autoplay: Cell<bool>,
    system: Cell<bool>,
    mode: Cell<Mode>,
    theme: Theme,
}
unsafe fn child(
    hwnd: HWND,
    class: PCWSTR,
    text: &str,
    style: WINDOW_STYLE,
    id: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    font: HFONT,
) -> HWND {
    let b = wide(text);
    if let Ok(h) = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class,
        PCWSTR(b.as_ptr()),
        WS_VISIBLE | WS_CHILD | style,
        x,
        layout_y(y),
        width,
        layout_y(height),
        Some(hwnd),
        Some(HMENU(id as usize as *mut _)),
        None,
        None,
    ) {
        SendMessageW(
            h,
            WM_SETFONT,
            Some(WPARAM(font.0 as usize)),
            Some(LPARAM(1)),
        );
        h
    } else {
        HWND::default()
    }
}
unsafe fn label(hwnd: HWND, id: i32, x: i32, y: i32, wid: i32, hei: i32, font: HFONT) {
    child(
        hwnd,
        w!("STATIC"),
        "",
        WINDOW_STYLE(0),
        id,
        x,
        y,
        wid,
        hei,
        font,
    );
}
unsafe fn button(hwnd: HWND, id: i32, x: i32, y: i32, wid: i32, hei: i32, font: HFONT) {
    child(
        hwnd,
        w!("BUTTON"),
        "",
        WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32),
        id,
        x,
        y,
        wid,
        hei,
        font,
    );
}
unsafe fn edit(hwnd: HWND, id: i32, value: &str, x: i32, y: i32, wid: i32, hei: i32, font: HFONT) {
    child(
        hwnd,
        w!("EDIT"),
        value,
        WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        id,
        x,
        y,
        wid,
        hei,
        font,
    );
}
unsafe fn item(hwnd: HWND, id: i32) -> Option<HWND> {
    GetDlgItem(Some(hwnd), id).ok()
}
unsafe fn read(hwnd: HWND, id: i32) -> String {
    let Some(h) = item(hwnd, id) else {
        return String::new();
    };
    let len = GetWindowTextLengthW(h).max(0) as usize;
    let mut b = vec![0u16; len + 1];
    let n = GetWindowTextW(h, &mut b).max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
unsafe fn put(hwnd: HWND, id: i32, s: &str) {
    if let Some(h) = item(hwnd, id) {
        let b = wide(s);
        let _ = SetWindowTextW(h, PCWSTR(b.as_ptr()));
    }
}
unsafe fn redraw(hwnd: HWND, id: i32) {
    if let Some(h) = item(hwnd, id) {
        let _ = InvalidateRect(Some(h), None, false);
    }
}
unsafe fn translate(hwnd: HWND, ui: &Ui) {
    let l = ui.lang.get();
    for (id, en, ru) in [
        (HEADER, "Hushify", "Hushify"),
        (
            TAG,
            "Audio priority for Spotify",
            "Приоритет звука для Spotify",
        ),
        (GENERAL, "General", "Основное"),
        (
            ENABLE,
            "Automatic audio priority",
            "Автоприглушение Spotify",
        ),
        (AUTOSTART, "Start with Windows", "Запуск вместе с Windows"),
        (
            AUTOPLAY,
            "Play Spotify on next launch",
            "Запуск музыки при старте Hushify",
        ),
        (
            ACTION,
            "When other audio plays",
            "При звуке других программ",
        ),
        (FADE_PAUSE, "Fade + pause", "Затухание + пауза"),
        (FADE_ONLY, "Fade only", "Только затухание"),
        (PAUSE_ONLY, "Pause", "Пауза"),
        (DETECTION, "Detection", "Обнаружение"),
        (TRANSITIONS, "Transitions", "Переходы"),
        (PEAK_L, "Min. peak (%)", "Чувствительность (%)"),
        (ATTACK_L, "Min. sound (ms)", "Мин. звук (мс)"),
        (RELEASE_L, "Quiet delay (ms)", "Ожидание (мс)"),
        (OUT_L, "Fade out (ms)", "Затухание (мс)"),
        (IN_L, "Fade in (ms)", "Возврат (мс)"),
        (PCT_L, "Duck volume (%)", "Остаток звука (%)"),
        (FILTERS, "App filters", "Фильтры приложений"),
        (SYS, "Ignore Windows sounds", "Игнорировать звуки Windows"),
        (
            IGNORE_L,
            "Ignore apps (comma-separated .exe names)",
            "Исключить приложения (имена .exe через запятую)",
        ),
        (
            ONLY_L,
            "Only these apps (blank = any)",
            "Только эти приложения (пусто = любые)",
        ),
        (APPLY, "Apply", "Применить"),
        (HIDE, "Hide to tray", "Свернуть"),
        (EXIT, "Exit", "Выход"),
        (
            FOOTNOTE,
            "0 = immediate / maximum sensitivity. Non-zero values recommended. Apply to save.",
            "0 = мгновенно / максимальная чувствительность. Рекомендуются ненулевые значения.",
        ),
        (EN, "EN", "EN"),
        (RU, "RU", "RU"),
    ] {
        put(hwnd, id, l.text(en, ru));
    }
    let status = ui
        .state
        .lock()
        .map(|s| s.status.clone())
        .unwrap_or_default();
    let (a, b) = local_status(l, &status);
    put(hwnd, STATUS, &a);
    put(hwnd, STATUS_DETAIL, &b);
    ui.last_status.replace(status);
    let _ = InvalidateRect(Some(hwnd), None, true);
}
unsafe fn build(hwnd: HWND, ui: &Ui, c: &Config) {
    let t = &ui.theme;
    label(hwnd, HEADER, 22, 12, 370, 38, t.title);
    label(hwnd, TAG, 24, 51, 400, 21, t.small);
    button(hwnd, EN, 501, 24, 54, 30, t.font);
    button(hwnd, RU, 562, 24, 54, 30, t.font);
    label(hwnd, STATUS, 38, 86, 566, 24, t.section);
    label(hwnd, STATUS_DETAIL, 38, 111, 566, 19, t.small);
    label(hwnd, GENERAL, 27, 150, 580, 22, t.section);
    button(hwnd, ENABLE, 27, 177, 286, 34, t.font);
    button(hwnd, AUTOSTART, 322, 177, 288, 34, t.font);
    button(hwnd, AUTOPLAY, 27, 215, 583, 34, t.font);
    label(hwnd, ACTION, 27, 274, 580, 24, t.section);
    button(hwnd, FADE_PAUSE, 27, 301, 191, 36, t.font);
    button(hwnd, FADE_ONLY, 223, 301, 191, 36, t.font);
    button(hwnd, PAUSE_ONLY, 419, 301, 191, 36, t.font);
    label(hwnd, DETECTION, 27, 365, 286, 24, t.section);
    label(hwnd, TRANSITIONS, 322, 365, 286, 24, t.section);
    for (row, (id, lid, val)) in [
        (THRESHOLD, PEAK_L, (c.threshold * 100.0).to_string()),
        (ATTACK, ATTACK_L, c.attack_ms.to_string()),
        (RELEASE, RELEASE_L, c.release_ms.to_string()),
    ]
    .iter()
    .enumerate()
    {
        let y = 398 + row as i32 * 34;
        label(hwnd, *lid, 27, y + 4, 185, 24, t.font);
        edit(hwnd, *id, val, 221, y + 4, 82, 24, t.font);
    }
    for (row, (id, lid, val)) in [
        (FADE_OUT, OUT_L, c.fade_out_ms.to_string()),
        (FADE_IN, IN_L, c.fade_in_ms.to_string()),
        (PERCENT, PCT_L, c.duck_percent.to_string()),
    ]
    .iter()
    .enumerate()
    {
        let y = 398 + row as i32 * 34;
        label(hwnd, *lid, 322, y + 4, 185, 24, t.font);
        edit(hwnd, *id, val, 512, y + 4, 89, 24, t.font);
    }
    label(hwnd, FILTERS, 27, 523, 580, 24, t.section);
    button(hwnd, SYS, 27, 549, 583, 34, t.font);
    label(hwnd, IGNORE_L, 27, 590, 583, 22, t.small);
    edit(hwnd, IGNORE, &list(&c.ignore), 36, 618, 567, 25, t.font);
    label(hwnd, ONLY_L, 27, 651, 583, 22, t.small);
    edit(hwnd, ONLY, &list(&c.only), 36, 679, 567, 25, t.font);
    button(hwnd, APPLY, 22, 726, 190, 40, t.font);
    button(hwnd, HIDE, 224, 726, 190, 40, t.font);
    button(hwnd, EXIT, 426, 726, 190, 40, t.font);
    label(hwnd, FOOTNOTE, 24, 774, 590, 33, t.small);
    translate(hwnd, ui);
}
unsafe fn round(dc: HDC, r: RECT, fill: COLORREF, border: COLORREF, radius: i32) {
    let brush = CreateSolidBrush(fill);
    let pen = CreatePen(PS_SOLID, 1, border);
    let oldb = SelectObject(dc, HGDIOBJ(brush.0));
    let oldp = SelectObject(dc, HGDIOBJ(pen.0));
    let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(dc, oldp);
    SelectObject(dc, oldb);
    let _ = DeleteObject(HGDIOBJ(pen.0));
    let _ = DeleteObject(HGDIOBJ(brush.0));
}
fn rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}
fn layout_y(v: i32) -> i32 {
    v * 94 / 100
}
fn layout_rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
    rect(l, layout_y(t), r, layout_y(b))
}
unsafe fn paint(hwnd: HWND, ui: &Ui) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    FillRect(dc, &client, ui.theme.bg);
    round(dc, layout_rect(16, 76, 624, 137), CARD, BORDER, 12);
    round(dc, layout_rect(23, 88, 31, 130), GREEN, GREEN, 6);
    round(dc, layout_rect(16, 144, 624, 257), CARD, BORDER, 12);
    round(dc, layout_rect(16, 267, 624, 347), CARD, BORDER, 12);
    round(dc, layout_rect(16, 358, 315, 508), CARD, BORDER, 12);
    round(dc, layout_rect(320, 358, 624, 508), CARD, BORDER, 12);
    round(dc, layout_rect(16, 516, 624, 716), CARD, BORDER, 12);
    for row in 0..3 {
        let y = 398 + row * 34;
        round(dc, layout_rect(215, y, 308, y + 31), FIELD, BORDER, 7);
        round(dc, layout_rect(506, y, 607, y + 31), FIELD, BORDER, 7);
    }
    round(dc, layout_rect(27, 613, 611, 646), FIELD, BORDER, 7);
    round(dc, layout_rect(27, 674, 611, 707), FIELD, BORDER, 7);
    let _ = EndPaint(hwnd, &ps);
}
unsafe fn draw_button(ui: &Ui, d: &DRAWITEMSTRUCT) {
    let id = d.CtlID as i32;
    let dc = d.hDC;
    let r = d.rcItem;
    let l = ui.lang.get();
    let toggled = match id {
        ENABLE => Some(ui.enabled.get()),
        AUTOSTART => Some(ui.autostart.get()),
        AUTOPLAY => Some(ui.autoplay.get()),
        SYS => Some(ui.system.get()),
        _ => None,
    };
    let selected = match id {
        EN => l == Lang::En,
        RU => l == Lang::Ru,
        FADE_PAUSE => ui.mode.get() == Mode::FadePause,
        FADE_ONLY => ui.mode.get() == Mode::FadeOnly,
        PAUSE_ONLY => ui.mode.get() == Mode::PauseOnly,
        APPLY => true,
        _ => false,
    };
    let pushed = (d.itemState.0 & ODS_SELECTED.0) != 0;
    let focus = (d.itemState.0 & ODS_FOCUS.0) != 0;
    let mut b = vec![0u16; GetWindowTextLengthW(d.hwndItem).max(0) as usize + 1];
    let n = GetWindowTextW(d.hwndItem, &mut b).max(0) as usize;
    b.truncate(n);
    let old = SelectObject(dc, HGDIOBJ(ui.theme.font.0));
    SetBkMode(dc, TRANSPARENT);
    if let Some(on) = toggled {
        FillRect(dc, &r, ui.theme.card);
        let right = r.right - 9;
        let cy = (r.top + r.bottom) / 2;
        let switch = rect(right - 43, cy - 11, right, cy + 11);
        round(
            dc,
            switch,
            if on { GREEN } else { FIELD },
            if on {
                GREEN
            } else {
                if focus {
                    GREEN
                } else {
                    SUB
                }
            },
            22,
        );
        let cx = if on { right - 12 } else { right - 31 };
        round(
            dc,
            rect(cx - 7, cy - 7, cx + 7, cy + 7),
            if on { DEEP } else { SUB },
            if on { DEEP } else { SUB },
            14,
        );
        if focus {
            round(
                dc,
                rect(r.left + 1, r.top + 2, r.right - 53, r.bottom - 2),
                CARD,
                GREEN,
                7,
            );
        }
        SetTextColor(dc, FG);
        let mut tx = rect(r.left + 8, r.top, r.right - 62, r.bottom);
        DrawTextW(
            dc,
            &mut b,
            &mut tx,
            DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    } else {
        let bg = if id == APPLY {
            if pushed {
                rgb(87, 190, 143)
            } else {
                GREEN
            }
        } else if selected {
            DEEP
        } else if pushed {
            FIELD
        } else {
            CARD
        };
        let line = if selected || focus { GREEN } else { BORDER };
        let surrounding = if matches!(id, EN | RU | APPLY | HIDE | EXIT) {
            ui.theme.bg
        } else {
            ui.theme.card
        };
        FillRect(dc, &r, surrounding);
        round(dc, r, bg, line, 8);
        SetTextColor(
            dc,
            if id == APPLY {
                DEEP
            } else if selected {
                GREEN
            } else {
                FG
            },
        );
        let mut tx = rect(r.left + 7, r.top, r.right - 7, r.bottom);
        DrawTextW(
            dc,
            &mut b,
            &mut tx,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }
    SelectObject(dc, old);
}
unsafe fn show(hwnd: HWND) {
    let _ = ShowWindow(hwnd, SW_RESTORE);
    let _ = SetForegroundWindow(hwnd);
}
unsafe fn add_tray(hwnd: HWND, ui: &Ui) -> bool {
    let mut n = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
        uCallbackMessage: TRAY,
        hIcon: ui.icon,
        ..Default::default()
    };
    let tip = wide(ui.lang.get().text(
        "Hushify - Spotify audio priority",
        "Hushify - Приоритет звука Spotify",
    ));
    n.szTip[..tip.len()].copy_from_slice(&tip);
    ui.tray.set(Shell_NotifyIconW(NIM_ADD, &n).as_bool());
    ui.tray.get()
}
unsafe fn remove_tray(hwnd: HWND) {
    let n = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &n);
}
unsafe fn tray_menu(hwnd: HWND, lang: Lang) {
    if let Ok(menu) = CreatePopupMenu() {
        let a = wide(lang.text("Open Hushify", "Открыть Hushify"));
        let b = wide(lang.text("Exit (restore audio)", "Выход (восстановить звук)"));
        let _ = AppendMenuW(menu, MF_STRING, OPEN as usize, PCWSTR(a.as_ptr()));
        let _ = AppendMenuW(menu, MF_STRING, EXIT as usize, PCWSTR(b.as_ptr()));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, p.x, p.y, None, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
    }
}
unsafe fn message(hwnd: HWND, txt: &str, style: MESSAGEBOX_STYLE) {
    let b = wide(txt);
    let _ = MessageBoxW(Some(hwnd), PCWSTR(b.as_ptr()), w!("Hushify"), style);
}
unsafe fn apply(hwnd: HWND, ui: &Ui) {
    let lang = ui.lang.get();
    let mut cfg = ui.state.lock().unwrap().config.clone();
    fn int(s: &str, min: u64, max: u64) -> Option<u64> {
        s.trim()
            .parse::<u64>()
            .ok()
            .filter(|v| *v >= min && *v <= max)
    }
    let values = (
        read(hwnd, THRESHOLD)
            .trim()
            .replace(',', ".")
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 100.0),
        int(&read(hwnd, ATTACK), 0, 10000),
        int(&read(hwnd, RELEASE), 0, 60000),
        int(&read(hwnd, FADE_OUT), 0, 10000),
        int(&read(hwnd, FADE_IN), 0, 10000),
        int(&read(hwnd, PERCENT), 0, 100),
    );
    let (
        Some(threshold),
        Some(attack),
        Some(release),
        Some(fade_out),
        Some(fade_in),
        Some(percent),
    ) = values
    else {
        message(hwnd,lang.text("Check the values: peak 0–100%, minimum sound/fades 0–10000 ms, quiet 0–60000 ms, volume 0–100%.","Проверьте значения: чувствительность 0–100%, мин. звук/затухание 0–10000 мс, ожидание 0–60000 мс, громкость 0–100%."),MB_OK|MB_ICONWARNING);
        return;
    };
    cfg.enabled = ui.enabled.get();
    cfg.autoplay = ui.autoplay.get();
    cfg.mode = ui.mode.get();
    cfg.threshold = threshold / 100.0;
    cfg.attack_ms = attack;
    cfg.release_ms = release;
    cfg.fade_out_ms = fade_out;
    cfg.fade_in_ms = fade_in;
    cfg.duck_percent = percent as u32;
    cfg.ignore_system = ui.system.get();
    cfg.ignore = names(&read(hwnd, IGNORE));
    cfg.only = names(&read(hwnd, ONLY));
    if cfg.save(&ui.dir.join("settings.ini")).is_err() {
        message(hwnd,lang.text("Could not save settings.ini. Move Hushify to a writable folder.","Не удалось сохранить settings.ini. Переместите Hushify в папку с разрешением на запись."),MB_OK|MB_ICONERROR);
        return;
    }
    if !set_startup(ui.autostart.get()) {
        message(
            hwnd,
            lang.text(
                "Settings saved, but Windows startup could not be changed.",
                "Настройки сохранены, но изменить автозапуск Windows не удалось.",
            ),
            MB_OK | MB_ICONWARNING,
        );
    }
    {
        let mut s = ui.state.lock().unwrap();
        if s.config != cfg {
            s.config = cfg;
            s.revision = s.revision.wrapping_add(1);
        }
    }
    put(
        hwnd,
        STATUS,
        lang.text("Settings saved", "Настройки сохранены"),
    );
    ui.last_status.replace(String::new());
}
unsafe fn change_lang(hwnd: HWND, ui: &Ui, lang: Lang) {
    if ui.lang.get() != lang {
        ui.lang.set(lang);
        if std::fs::write(ui.dir.join("ui-language.txt"), lang.code()).is_err() {
            message(
                hwnd,
                lang.text(
                    "Language changed for this session; could not save preference.",
                    "Язык изменён на текущий сеанс; сохранить выбор не удалось.",
                ),
                MB_OK | MB_ICONWARNING,
            );
        }
        translate(hwnd, ui);
        if ui.tray.get() {
            remove_tray(hwnd);
            add_tray(hwnd, ui);
        }
    }
}
unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Ui;
    if p.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let ui = &*p;
    if msg == ui.taskbar && ui.taskbar != 0 {
        add_tray(hwnd, ui);
        return LRESULT(0);
    }
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint(hwnd, ui);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
            let dc = HDC(wp.0 as *mut _);
            let h = HWND(lp.0 as *mut _);
            let id = GetDlgCtrlID(h);
            let field = msg == WM_CTLCOLOREDIT;
            let root = matches!(id, HEADER | TAG | FOOTNOTE);
            let bk = if field {
                FIELD
            } else if root {
                BG
            } else {
                CARD
            };
            SetTextColor(
                dc,
                if matches!(id, TAG | STATUS_DETAIL | FOOTNOTE | IGNORE_L | ONLY_L) {
                    SUB
                } else {
                    FG
                },
            );
            SetBkColor(dc, bk);
            if !field {
                SetBkMode(dc, TRANSPARENT);
            }
            LRESULT(if field {
                ui.theme.field.0
            } else if root {
                ui.theme.bg.0
            } else {
                ui.theme.card.0
            } as isize)
        }
        WM_DRAWITEM => {
            if lp.0 != 0 {
                draw_button(ui, &*(lp.0 as *const DRAWITEMSTRUCT));
            }
            LRESULT(1)
        }
        WM_TIMER => {
            if WaitForSingleObject(ui.stop, 0) == WAIT_OBJECT_0 {
                let _ = DestroyWindow(hwnd);
            } else if IsWindowVisible(hwnd).as_bool() {
                let status = ui
                    .state
                    .lock()
                    .map(|s| s.status.clone())
                    .unwrap_or_default();
                if status != *ui.last_status.borrow() {
                    let (a, b) = local_status(ui.lang.get(), &status);
                    put(hwnd, STATUS, &a);
                    put(hwnd, STATUS_DETAIL, &b);
                    ui.last_status.replace(status);
                }
            }
            LRESULT(0)
        }
        SHOW => {
            show(hwnd);
            LRESULT(0)
        }
        TRAY => {
            let e = lp.0 as u32;
            if e == WM_LBUTTONUP || e == WM_LBUTTONDBLCLK {
                show(hwnd);
            } else if e == WM_RBUTTONUP {
                tray_menu(hwnd, ui.lang.get());
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as i32;
            match id {
                APPLY => apply(hwnd, ui),
                EXIT => {
                    let _ = SetEvent(ui.stop);
                    let _ = DestroyWindow(hwnd);
                }
                OPEN => show(hwnd),
                HIDE => {
                    let _ = ShowWindow(hwnd, if ui.tray.get() { SW_HIDE } else { SW_MINIMIZE });
                }
                EN => change_lang(hwnd, ui, Lang::En),
                RU => change_lang(hwnd, ui, Lang::Ru),
                ENABLE => {
                    ui.enabled.set(!ui.enabled.get());
                    redraw(hwnd, id);
                }
                AUTOSTART => {
                    ui.autostart.set(!ui.autostart.get());
                    redraw(hwnd, id);
                }
                AUTOPLAY => {
                    ui.autoplay.set(!ui.autoplay.get());
                    redraw(hwnd, id);
                }
                SYS => {
                    ui.system.set(!ui.system.get());
                    redraw(hwnd, id);
                }
                FADE_PAUSE | FADE_ONLY | PAUSE_ONLY => {
                    ui.mode.set(match id {
                        FADE_ONLY => Mode::FadeOnly,
                        PAUSE_ONLY => Mode::PauseOnly,
                        _ => Mode::FadePause,
                    });
                    for id in [FADE_PAUSE, FADE_ONLY, PAUSE_ONLY] {
                        redraw(hwnd, id);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = ShowWindow(hwnd, if ui.tray.get() { SW_HIDE } else { SW_MINIMIZE });
            LRESULT(0)
        }
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            if wp.0 != 0 {
                let _ = SetEvent(ui.stop);
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = SetEvent(ui.stop);
            remove_tray(hwnd);
            let _ = KillTimer(Some(hwnd), TIMER);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
unsafe fn icon(dir: &Path, hinst: HINSTANCE) -> HICON {
    if let Ok(h) = LoadIconW(Some(hinst), PCWSTR(1 as *const u16)) {
        return h;
    }
    let path = wide(&dir.join("hushify.ico").to_string_lossy());
    if let Ok(h) = LoadImageW(
        None,
        PCWSTR(path.as_ptr()),
        IMAGE_ICON,
        0,
        0,
        LR_LOADFROMFILE | LR_DEFAULTSIZE,
    ) {
        HICON(h.0)
    } else {
        LoadIconW(None, IDI_APPLICATION).unwrap_or_default()
    }
}
pub fn run() {
    unsafe {
        let args = std::env::args().collect::<Vec<_>>();
        if args.iter().any(|a| a == "--stop") {
            if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, EVENT) {
                let _ = SetEvent(h);
                let _ = CloseHandle(h);
            }
            return;
        }
        let Ok(event) = CreateEventW(None, true, false, EVENT) else {
            return;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(hwnd) = FindWindowW(CLASS, PCWSTR::null()) {
                let _ = PostMessageW(Some(hwnd), SHOW, WPARAM(0), LPARAM(0));
            } else {
                let _ = MessageBoxW(
                    None,
                    w!("Hushify is already running. Stop the previous version before updating."),
                    w!("Hushify"),
                    MB_OK,
                );
            }
            let _ = CloseHandle(event);
            return;
        }
        let dir = executable_dir();
        let config = Config::read(&dir.join("settings.ini"));
        let lang = std::fs::read_to_string(dir.join("ui-language.txt"))
            .map(|s| Lang::from_code(&s))
            .unwrap_or_default();
        let state = Arc::new(Mutex::new(Shared {
            config: config.clone(),
            revision: 0,
            status: "Starting audio monitor...".into(),
        }));
        let stopped = Arc::new(AtomicBool::new(false));
        let Ok(module) = GetModuleHandleW(PCWSTR::null()) else {
            let _ = CloseHandle(event);
            return;
        };
        let hinst = HINSTANCE(module.0);
        let logo = icon(&dir, hinst);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            lpszClassName: CLASS,
            hIcon: logo,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            let _ = CloseHandle(event);
            return;
        }
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut frame = rect(0, 0, 640, layout_y(810));
        let _ = AdjustWindowRectEx(&mut frame, style, false, WINDOW_EX_STYLE(0));
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            w!("Hushify 0.3.0"),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            frame.right - frame.left,
            frame.bottom - frame.top,
            None,
            None,
            Some(hinst),
            None,
        ) else {
            let _ = CloseHandle(event);
            return;
        };
        let dark = 1i32;
        let corner = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const i32).cast(),
            std::mem::size_of_val(&dark) as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner as *const _ as *const std::ffi::c_void,
            std::mem::size_of_val(&corner) as u32,
        );
        let mut ui = Box::new(Ui {
            state: state.clone(),
            dir: dir.clone(),
            stop: event,
            icon: logo,
            tray: Cell::new(false),
            taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
            last_status: RefCell::new(String::new()),
            lang: Cell::new(lang),
            enabled: Cell::new(config.enabled),
            autostart: Cell::new(startup_enabled()),
            autoplay: Cell::new(config.autoplay),
            system: Cell::new(config.ignore_system),
            mode: Cell::new(config.mode),
            theme: Theme::new(),
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *ui as *mut Ui) as isize);
        build(hwnd, &ui, &config);
        add_tray(hwnd, &ui);
        SetTimer(Some(hwnd), TIMER, 250, None);
        if !args.iter().any(|a| a == "--background") || !ui.tray.get() {
            show(hwnd);
        }
        let worker = std::thread::spawn({
            let stopped = stopped.clone();
            move || windows_audio::worker(state, stopped, dir)
        });
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if !IsDialogMessageW(hwnd, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        stopped.store(true, Ordering::Release);
        let _ = worker.join();
        let _ = CloseHandle(event);
    }
}
