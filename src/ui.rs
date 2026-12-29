use crate::config::{list, names, Config, Mode, RECOMMENDED_POLL_MS};
use crate::i18n::{local_status, Lang};
use crate::repeat_guard::Notice;
use crate::validation::{choose, Issue, FIELDS};
use crate::windows_audio::{self, executable_dir, Shared, State};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows::core::{w, PCWSTR, PWSTR};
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
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIN_BALLOONUSERCLICK, NOTIFYICONDATAW,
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
const DEFAULTS: i32 = 148;
const ACCEPT_NOTICE: i32 = 149;
const DISMISS_NOTICE: i32 = 150;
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
const WARN_TITLE: i32 = 145;
const WARN_DETAIL: i32 = 146;
const NUM_IDS: [i32; 6] = [THRESHOLD, ATTACK, RELEASE, FADE_OUT, FADE_IN, PERCENT];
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
const AMBER: COLORREF = rgb(255, 201, 109);
const AMBER_BG: COLORREF = rgb(56, 44, 28);
const RED: COLORREF = rgb(255, 151, 154);
const RED_BG: COLORREF = rgb(61, 35, 38);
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
    amber: HBRUSH,
    red: HBRUSH,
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
            amber: CreateSolidBrush(AMBER_BG),
            red: CreateSolidBrush(RED_BG),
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
                self.amber.0,
                self.red.0,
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
    last_notice: Cell<Option<u64>>,
    notified: Cell<Option<u64>>,
    lang: Cell<Lang>,
    enabled: Cell<bool>,
    autostart: Cell<bool>,
    autoplay: Cell<bool>,
    system: Cell<bool>,
    mode: Cell<Mode>,
    theme: Theme,
    recommended_poll: Cell<bool>,
    ready: Cell<bool>,
    issues: Cell<[Issue; 6]>,
    selected_issue: Cell<Option<usize>>,
    tooltip: RefCell<Option<Tooltip>>,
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
        WINDOW_STYLE(0x0100),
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
        (DEFAULTS, "Defaults", "По умолчанию"),
        (ACCEPT_NOTICE, "Exclude", "Исключить"),
        (DISMISS_NOTICE, "Not now", "Не сейчас"),
        (HIDE, "Hide to tray", "Свернуть"),
        (EXIT, "Exit", "Выход"),
        (EN, "EN", "EN"),
        (RU, "RU", "RU"),
    ] {
        put(hwnd, id, l.text(en, ru));
    }
    for (id, en, ru) in [
        (
            IGNORE,
            "e.g. explorer.exe, discord.exe",
            "например, explorer.exe, discord.exe",
        ),
        (
            ONLY,
            "e.g. zen.exe, chrome.exe",
            "например, zen.exe, chrome.exe",
        ),
    ] {
        if let Some(h) = item(hwnd, id) {
            let b = wide(l.text(en, ru));
            SendMessageW(
                h,
                EM_SETCUEBANNER,
                Some(WPARAM(1)),
                Some(LPARAM(b.as_ptr() as isize)),
            );
        }
    }
    // Center the whole label-and-switch group, with language-specific width.
    if let Some(h) = item(hwnd, AUTOPLAY) {
        let width = if l == Lang::Ru { 330 } else { 270 };
        let _ = SetWindowPos(
            h,
            None,
            (640 - width) / 2,
            layout_y(215),
            width,
            layout_y(34),
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    update_status(hwnd, ui, true);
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
    button(hwnd, ACCEPT_NOTICE, 412, 88, 98, 36, t.font);
    button(hwnd, DISMISS_NOTICE, 516, 88, 98, 36, t.font);
    label(hwnd, GENERAL, 27, 150, 580, 22, t.section);
    button(hwnd, ENABLE, 27, 177, 286, 34, t.font);
    button(hwnd, AUTOSTART, 322, 177, 288, 34, t.font);
    button(hwnd, AUTOPLAY, 155, 215, 330, 34, t.font);
    label(hwnd, ACTION, 27, 274, 580, 24, t.section);
    button(hwnd, FADE_PAUSE, 27, 301, 191, 36, t.font);
    button(hwnd, FADE_ONLY, 223, 301, 191, 36, t.font);
    button(hwnd, PAUSE_ONLY, 419, 301, 191, 36, t.font);
    label(hwnd, DETECTION, 27, 365, 286, 24, t.section);
    label(hwnd, TRANSITIONS, 336, 365, 277, 24, t.section);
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
        label(hwnd, *lid, 336, y + 4, 185, 24, t.font);
        edit(hwnd, *id, val, 530, y + 4, 82, 24, t.font);
    }
    label(hwnd, WARN_TITLE, 29, 524, 582, 22, t.section);
    label(hwnd, WARN_DETAIL, 29, 550, 582, 34, t.small);
    label(hwnd, FILTERS, 27, 605, 580, 24, t.section);
    button(hwnd, SYS, 27, 631, 583, 34, t.font);
    label(hwnd, IGNORE_L, 27, 672, 583, 22, t.small);
    edit(hwnd, IGNORE, &list(&c.ignore), 36, 700, 567, 25, t.font);
    label(hwnd, ONLY_L, 27, 733, 583, 22, t.small);
    edit(hwnd, ONLY, &list(&c.only), 36, 761, 567, 25, t.font);
    button(hwnd, APPLY, 22, 808, 142, 40, t.font);
    button(hwnd, DEFAULTS, 172, 808, 142, 40, t.font);
    button(hwnd, HIDE, 322, 808, 142, 40, t.font);
    button(hwnd, EXIT, 472, 808, 144, 40, t.font);
    translate(hwnd, ui);
    ui.ready.set(true);
    refresh_validation(hwnd, ui, None);
    install_tooltips(hwnd, ui);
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
    smooth_pill(
        dc,
        layout_rect(23, 86, 31, 127),
        if ui.last_notice.get().is_some() {
            AMBER
        } else {
            GREEN
        },
        CARD,
    );
    round(dc, layout_rect(16, 144, 624, 257), CARD, BORDER, 12);
    round(dc, layout_rect(16, 267, 624, 347), CARD, BORDER, 12);
    round(dc, layout_rect(16, 358, 315, 508), CARD, BORDER, 12);
    round(dc, layout_rect(325, 358, 624, 508), CARD, BORDER, 12);
    let issue = ui
        .selected_issue
        .get()
        .map(|i| ui.issues.get()[i])
        .unwrap_or(Issue::Fine);
    let (fill, edge) = match issue {
        Issue::Fine => (CARD, BORDER),
        Issue::Caution => (AMBER_BG, AMBER),
        Issue::Invalid => (RED_BG, RED),
    };
    round(dc, layout_rect(16, 516, 624, 590), fill, edge, 12);
    round(dc, layout_rect(16, 598, 624, 798), CARD, BORDER, 12);
    for row in 0..3 {
        let y = 398 + row * 34;
        let issues = ui.issues.get();
        let color = |issue| match issue {
            Issue::Fine => BORDER,
            Issue::Caution => AMBER,
            Issue::Invalid => RED,
        };
        round(
            dc,
            layout_rect(215, y, 308, y + 31),
            FIELD,
            color(issues[row as usize]),
            7,
        );
        round(
            dc,
            layout_rect(524, y, 617, y + 31),
            FIELD,
            color(issues[row as usize + 3]),
            7,
        );
    }
    round(dc, layout_rect(27, 695, 611, 728), FIELD, BORDER, 7);
    round(dc, layout_rect(27, 756, 611, 789), FIELD, BORDER, 7);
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
        APPLY | ACCEPT_NOTICE => true,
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
        smooth_switch(dc, right - 43, cy - 11, on, focus);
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
        let bg = if id == APPLY || id == ACCEPT_NOTICE {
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
        let surrounding = if matches!(id, EN | RU | APPLY | DEFAULTS | HIDE | EXIT) {
            ui.theme.bg
        } else {
            ui.theme.card
        };
        FillRect(dc, &r, surrounding);
        round(dc, r, bg, line, 8);
        SetTextColor(
            dc,
            if id == APPLY || id == ACCEPT_NOTICE {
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
unsafe fn tray_menu(hwnd: HWND, ui: &Ui) {
    let lang = ui.lang.get();
    let pending = ui.state.lock().ok().and_then(|s| s.notice.clone());
    if let Ok(menu) = CreatePopupMenu() {
        let a = wide(lang.text("Open Hushify", "Открыть Hushify"));
        let b = wide(lang.text("Exit (restore audio)", "Выход (восстановить звук)"));
        let _ = AppendMenuW(menu, MF_STRING, OPEN as usize, PCWSTR(a.as_ptr()));
        if let Some(n) = pending {
            let yes = wide(&format!("{} {}", lang.text("Exclude", "Исключить"), n.app));
            let no = wide(lang.text("Not now", "Не сейчас"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                ACCEPT_NOTICE as usize,
                PCWSTR(yes.as_ptr()),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING,
                DISMISS_NOTICE as usize,
                PCWSTR(no.as_ptr()),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        }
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
unsafe fn reset_defaults(hwnd: HWND, ui: &Ui) {
    let c = Config::default();
    let values = [
        (c.threshold * 100.0).to_string(),
        c.attack_ms.to_string(),
        c.release_ms.to_string(),
        c.fade_out_ms.to_string(),
        c.fade_in_ms.to_string(),
        c.duck_percent.to_string(),
    ];
    ui.ready.set(false);
    for (id, value) in NUM_IDS.iter().zip(values) {
        put(hwnd, *id, &value);
    }
    ui.recommended_poll.set(true);
    ui.ready.set(true);
    refresh_validation(hwnd, ui, None);
    put(
        hwnd,
        WARN_TITLE,
        ui.lang.get().text(
            "Recommended values loaded",
            "Рекомендованные значения загружены",
        ),
    );
    put(hwnd,WARN_DETAIL,ui.lang.get().text("Click Apply to save the fast profile. Other choices are unchanged.","Нажмите «Применить», чтобы сохранить быстрый профиль. Остальные настройки не изменены."));
}
unsafe fn apply(hwnd: HWND, ui: &Ui) {
    refresh_validation(hwnd, ui, None);
    if let Some(i) = ui.issues.get().iter().position(|v| *v == Issue::Invalid) {
        if let Some(h) = item(hwnd, NUM_IDS[i]) {
            let _ = SetFocus(Some(h));
        }
        return;
    }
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
    put(hwnd, IGNORE, &list(&cfg.ignore));
    if ui.recommended_poll.get() {
        cfg.poll_ms = RECOMMENDED_POLL_MS;
    }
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
            if s.notice
                .as_ref()
                .is_some_and(|n| !cfg.enabled || !cfg.allows(&n.app))
            {
                s.notice = None;
            }
            s.config = cfg;
            s.revision = s.revision.wrapping_add(1);
        }
    }
    put(
        hwnd,
        STATUS,
        lang.text("Settings saved", "Настройки сохранены"),
    );
    ui.recommended_poll.set(false);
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
        refresh_validation(hwnd, ui, ui.selected_issue.get());
        install_tooltips(hwnd, ui);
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
            let root = matches!(id, HEADER | TAG);
            let banner = matches!(id, WARN_TITLE | WARN_DETAIL);
            let issue = ui
                .selected_issue
                .get()
                .map(|i| ui.issues.get()[i])
                .unwrap_or(Issue::Fine);
            let (bk, brush) = if field {
                (FIELD, ui.theme.field)
            } else if root {
                (BG, ui.theme.bg)
            } else if banner {
                match issue {
                    Issue::Fine => (CARD, ui.theme.card),
                    Issue::Caution => (AMBER_BG, ui.theme.amber),
                    Issue::Invalid => (RED_BG, ui.theme.red),
                }
            } else {
                (CARD, ui.theme.card)
            };
            let fg = if id == STATUS && ui.last_notice.get().is_some() {
                AMBER
            } else if id == WARN_TITLE {
                match issue {
                    Issue::Fine => GREEN,
                    Issue::Caution => AMBER,
                    Issue::Invalid => RED,
                }
            } else if matches!(id, TAG | STATUS_DETAIL | IGNORE_L | ONLY_L) {
                SUB
            } else {
                FG
            };
            SetTextColor(dc, fg);
            SetBkColor(dc, bk);
            if !field {
                SetBkMode(dc, TRANSPARENT);
            }
            LRESULT(brush.0 as isize)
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
            } else {
                update_status(hwnd, ui, false);
            }
            LRESULT(0)
        }
        SHOW => {
            show(hwnd);
            LRESULT(0)
        }
        TRAY => {
            let e = lp.0 as u32;
            if e == WM_LBUTTONUP || e == WM_LBUTTONDBLCLK || e == NIN_BALLOONUSERCLICK {
                show(hwnd);
            } else if e == WM_RBUTTONUP {
                tray_menu(hwnd, ui);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as i32;
            let notice = ((wp.0 >> 16) & 0xffff) as u32;
            if let Some(i) = NUM_IDS.iter().position(|v| *v == id) {
                if notice == EN_CHANGE || notice == EN_SETFOCUS {
                    refresh_validation(hwnd, ui, Some(i));
                }
                return LRESULT(0);
            }
            match id {
                APPLY => apply(hwnd, ui),
                DEFAULTS => reset_defaults(hwnd, ui),
                ACCEPT_NOTICE => handle_notice(hwnd, ui, true),
                DISMISS_NOTICE => handle_notice(hwnd, ui, false),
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
                    refresh_validation(hwnd, ui, None);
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
            ui.ready.set(false);
            ui.tooltip.borrow_mut().take();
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
            notice: None,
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
        let mut frame = rect(0, 0, 640, layout_y(860));
        let _ = AdjustWindowRectEx(&mut frame, style, false, WINDOW_EX_STYLE(0));
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            w!("Hushify 0.3.4"),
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
        let common = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_WIN95_CLASSES,
        };
        let _ = InitCommonControlsEx(&common);
        let mut ui = Box::new(Ui {
            state: state.clone(),
            dir: dir.clone(),
            stop: event,
            icon: logo,
            tray: Cell::new(false),
            taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
            last_status: RefCell::new(String::new()),
            last_notice: Cell::new(None),
            notified: Cell::new(None),
            lang: Cell::new(lang),
            enabled: Cell::new(config.enabled),
            autostart: Cell::new(startup_enabled()),
            autoplay: Cell::new(config.autoplay),
            system: Cell::new(config.ignore_system),
            mode: Cell::new(config.mode),
            theme: Theme::new(),
            recommended_poll: Cell::new(false),
            ready: Cell::new(false),
            issues: Cell::new([Issue::Fine; 6]),
            selected_issue: Cell::new(None),
            tooltip: RefCell::new(None),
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

// Native tooltip text is backed by stable heap storage for the lifetime of the tooltip.
struct Tooltip {
    hwnd: HWND,
    _text: Vec<Box<[u16]>>,
}
impl Drop for Tooltip {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
unsafe fn install_tooltips(hwnd: HWND, ui: &Ui) {
    ui.tooltip.borrow_mut().take();
    let Ok(tip) = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        TOOLTIPS_CLASSW,
        PCWSTR::null(),
        WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX),
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        Some(hwnd),
        None,
        None,
        None,
    ) else {
        return;
    };
    let _ = SetWindowTheme(tip, w!(""), w!(""));
    SendMessageW(tip, TTM_SETTIPBKCOLOR, Some(WPARAM(CARD.0 as usize)), None);
    SendMessageW(tip, TTM_SETTIPTEXTCOLOR, Some(WPARAM(FG.0 as usize)), None);
    SendMessageW(
        tip,
        WM_SETFONT,
        Some(WPARAM(ui.theme.font.0 as usize)),
        Some(LPARAM(1)),
    );
    SendMessageW(tip, TTM_SETMAXTIPWIDTH, None, Some(LPARAM(350)));
    SendMessageW(
        tip,
        TTM_SETDELAYTIME,
        Some(WPARAM(TTDT_INITIAL as usize)),
        Some(LPARAM(430)),
    );
    SendMessageW(
        tip,
        TTM_SETDELAYTIME,
        Some(WPARAM(TTDT_AUTOPOP as usize)),
        Some(LPARAM(15000)),
    );
    let l = ui.lang.get();
    let tips:&[(&[i32],&str,&str)]=&[
        (&[ENABLE],"Automatically gives other applications priority over Spotify. Turn off to stop monitoring and restore sound.","Автоматически отдаёт приоритет звуку других приложений. Выключение остановит мониторинг и восстановит звук."),
        (&[AUTOSTART],"Starts Hushify hidden in the tray when you sign in to Windows. Apply saves this choice.","Запускает Hushify в трее при входе в Windows. Нажмите «Применить», чтобы сохранить выбор."),
        (&[AUTOPLAY],"On the next launch, tries to open Spotify and play its last track. Waits for quiet if automatic priority is enabled. Does not choose a playlist.","При следующем запуске попробует открыть Spotify и продолжить последний трек. При включённом приоритете дождётся тишины. Не выбирает плейлист."),
        (&[FADE_PAUSE],"Fades Spotify down smoothly, then pauses it. After quiet, resumes only if Hushify paused it, and fades back in.","Плавно снижает громкость, затем ставит Spotify на паузу. После тишины возобновляет только свою паузу и плавно возвращает звук."),
        (&[FADE_ONLY],"Reduces Spotify to the remaining-volume percentage without pausing. 0% means fully silent.","Снижает громкость Spotify до указанного остатка без паузы. 0% означает полное приглушение."),
        (&[PAUSE_ONLY],"Pauses Spotify immediately once competing audio is detected. No volume fade.","Ставит Spotify на паузу сразу после обнаружения другого звука. Без плавного затухания."),
        (&[THRESHOLD,PEAK_L],"Minimum audio peak to count an app as audible. A smaller value detects quieter sounds; 0% detects any nonzero peak. Recommended: 0.5%.","Минимальный пик звука, при котором приложение считается слышимым. Меньший порог реагирует на более тихие звуки; 0% — любой ненулевой сигнал. Рекомендуется: 0,5%."),
        (&[ATTACK,ATTACK_L],"Competing audio must remain audible this long before Spotify is interrupted. 0 ms reacts immediately. Recommended: 75 ms.","Сколько времени другой звук должен быть слышен перед приглушением Spotify. 0 мс — мгновенная реакция. Рекомендуется: 75 мс."),
        (&[RELEASE,RELEASE_L],"Wait this long after other audio becomes quiet before restoring Spotify. 0 ms resumes at the first quiet sample. Recommended: 500 ms.","Время тишины перед восстановлением Spotify. 0 мс — возврат при первом тихом отсчёте. Рекомендуется: 500 мс."),
        (&[FADE_OUT,OUT_L],"Time to decrease Spotify volume before a pause or while ducking. 0 ms is abrupt. Recommended: 150 ms.","Время снижения громкости до паузы или при приглушении. 0 мс — резкое затухание. Рекомендуется: 150 мс."),
        (&[FADE_IN,IN_L],"Time to return Spotify to its original volume after the other app stops. 0 ms is immediate; recommended: 200 ms.","Время возврата Spotify к исходной громкости после тишины. 0 мс — мгновенно; рекомендуется: 200 мс."),
        (&[PERCENT,PCT_L],"Only for Fade only mode. Percentage of Spotify's original volume while other audio plays: 0% silent, 100% unchanged. Recommended: 0%.","Только режим «Только затухание». Процент от исходной громкости Spotify при другом звуке: 0% — тишина, 100% — без изменения. Рекомендуется: 0%."),
        (&[SYS],"Ignores Windows system-sound sessions such as system notifications. Some apps play notifications in their own sessions; add those apps to the ignore list if needed.","Игнорирует системные аудиосессии Windows. Некоторые приложения проигрывают уведомления сами — при необходимости добавьте их в исключения."),
        (&[IGNORE,IGNORE_L],"These apps never interrupt Spotify. Enter executable names from Last trigger, separated by commas, e.g. frame-rust.exe, discord.exe. Ignore takes precedence over Only these apps.","Эти приложения не прерывают Spotify. Введите имена EXE из последнего срабатывания через запятую, например frame-rust.exe, discord.exe. Исключения имеют приоритет."),
        (&[ONLY,ONLY_L],"If filled, only listed executable names may interrupt Spotify. Leave blank to allow all apps except the ignore list.","Если заполнено, Spotify прерывают только перечисленные EXE. Пустое поле разрешает все приложения, кроме исключений."),
        (&[ACCEPT_NOTICE],"Add the frequently interrupting application to your editable exclusion list. Saves only this change.","Добавить приложение с частыми прерываниями в редактируемый список исключений. Сохраняет только это изменение."),
        (&[DISMISS_NOTICE],"Leave the application allowed. Hushify will not ask again for this app for at least five minutes.","Оставить приложение разрешённым. Hushify не будет повторять вопрос об этом приложении как минимум пять минут."),
        (&[DEFAULTS],"Loads the recommended low-latency values, including the 75 ms sampling interval. Does not change the mode, exclusions, or startup switches. Click Apply to save.","Загружает рекомендованный быстрый профиль, включая интервал опроса 75 мс. Режим, фильтры и автозапуск не меняются. Нажмите «Применить» для сохранения."),
        (&[APPLY],"Saves your settings. Autoplay runs on the next launch, not when this button is clicked.","Сохраняет настройки. Автовоспроизведение сработает при следующем запуске, а не при нажатии этой кнопки."),
        (&[HIDE],"Hides this window; Hushify keeps monitoring in the tray.","Скрывает окно; Hushify продолжает работу в системном трее."),
        (&[EXIT],"Stops Hushify and restores its own changes to Spotify volume and playback.","Завершает Hushify и восстанавливает внесённые им изменения громкости и воспроизведения."),
    ];
    let mut storage = Vec::new();
    for (ids, en, ru) in tips {
        for &id in *ids {
            if let Some(h) = item(hwnd, id) {
                let mut text = wide(l.text(en, ru)).into_boxed_slice();
                let info = TTTOOLINFOW {
                    cbSize: std::mem::size_of::<TTTOOLINFOW>() as u32,
                    uFlags: TTF_IDISHWND | TTF_SUBCLASS,
                    hwnd,
                    uId: h.0 as usize,
                    lpszText: PWSTR(text.as_mut_ptr()),
                    ..Default::default()
                };
                if SendMessageW(
                    tip,
                    TTM_ADDTOOLW,
                    None,
                    Some(LPARAM(&info as *const _ as isize)),
                )
                .0 != 0
                {
                    storage.push(text);
                }
            }
        }
    }
    ui.tooltip.replace(Some(Tooltip {
        hwnd: tip,
        _text: storage,
    }));
}
unsafe fn refresh_validation(hwnd: HWND, ui: &Ui, preferred: Option<usize>) {
    if !ui.ready.get() {
        return;
    }
    let mut issues = [Issue::Fine; 6];
    for (i, id) in NUM_IDS.iter().enumerate() {
        issues[i] = FIELDS[i].check(&read(hwnd, *id));
    }
    if ui.mode.get() != Mode::FadeOnly && issues[5] == Issue::Caution {
        issues[5] = Issue::Fine;
    }
    let selected = choose(issues, preferred);
    ui.issues.set(issues);
    ui.selected_issue.set(selected);
    let lang = ui.lang.get();
    if let Some(i) = selected {
        let issue = issues[i];
        let heading = match issue {
            Issue::Invalid => lang.text("Invalid value", "Недопустимое значение"),
            Issue::Caution => lang.text("Not recommended", "Не рекомендуется"),
            Issue::Fine => "",
        };
        put(
            hwnd,
            WARN_TITLE,
            &format!("{heading}: {}", FIELDS[i].name(lang)),
        );
        put(hwnd, WARN_DETAIL, FIELDS[i].detail(issue, lang));
    } else {
        put(
            hwnd,
            WARN_TITLE,
            lang.text("Settings ready", "Настройки в норме"),
        );
        put(hwnd,WARN_DETAIL,lang.text("Hover over a setting for its explanation and recommended value. Defaults loads the quick profile.","Наведите на настройку, чтобы увидеть описание и рекомендацию. «По умолчанию» загрузит быстрый профиль."));
    }
    let area = layout_rect(16, 358, 624, 590);
    let _ = InvalidateRect(Some(hwnd), Some(&area), false);
    redraw(hwnd, WARN_TITLE);
    redraw(hwnd, WARN_DETAIL);
}

// 4x supersampling of the tiny switch only (under 4 KB of pixels).
// No graphics engine, GPU resources or new DLL; the background is painted opaque.
unsafe fn smooth_switch(dc: HDC, left: i32, top: i32, on: bool, focus: bool) {
    const W: usize = 43;
    const H: usize = 22;
    const N: usize = 4;
    let mut pixels = [0u32; W * H];
    let track = if on { GREEN } else { FIELD };
    let outline = if on || focus {
        GREEN
    } else {
        rgb(135, 143, 139)
    };
    let knob = if on { DEEP } else { SUB };
    let center = if on { 31.5 } else { 11.5 };
    for y in 0..H {
        for x in 0..W {
            let mut sum = [0u32; 3];
            for sy in 0..N {
                for sx in 0..N {
                    let px = x as f32 + (sx as f32 + 0.5) / N as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / N as f32;
                    let dx = px - px.clamp(11.0, 32.0);
                    let dy = py - 11.0;
                    let dist = dx * dx + dy * dy;
                    let kx = px - center;
                    let ky = dy;
                    let color = if kx * kx + ky * ky <= 7.1 * 7.1 {
                        knob
                    } else if dist <= 10.05 * 10.05 {
                        track
                    } else if dist <= 11.0 * 11.0 {
                        outline
                    } else {
                        CARD
                    };
                    let c = color.0;
                    sum[0] += c & 255;
                    sum[1] += (c >> 8) & 255;
                    sum[2] += (c >> 16) & 255;
                }
            }
            let samples = (N * N) as u32;
            let r = sum[0] / samples;
            let g = sum[1] / samples;
            let b = sum[2] / samples;
            pixels[y * W + x] = (r << 16) | (g << 8) | b;
        }
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: W as i32,
        biHeight: -(H as i32),
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let _ = StretchDIBits(
        dc,
        left,
        top,
        W as i32,
        H as i32,
        0,
        0,
        W as i32,
        H as i32,
        Some(pixels.as_ptr().cast()),
        &info,
        DIB_RGB_COLORS,
        SRCCOPY,
    );
}

unsafe fn smooth_pill(dc: HDC, r: RECT, fill: COLORREF, bg: COLORREF) {
    let w = (r.right - r.left).max(1) as usize;
    let h = (r.bottom - r.top).max(1) as usize;
    let radius = (w.min(h) as f32) * 0.5;
    let mut px = vec![0u32; w * h];
    for y in 0..h {
        for x in 0..w {
            let mut count = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let xx = x as f32 + (sx as f32 + 0.5) * 0.25;
                    let yy = y as f32 + (sy as f32 + 0.5) * 0.25;
                    let dx = xx - xx.clamp(radius, w as f32 - radius);
                    let dy = yy - yy.clamp(radius, h as f32 - radius);
                    if dx * dx + dy * dy <= radius * radius {
                        count += 1;
                    }
                }
            }
            let mix = |shift: u32| {
                (((fill.0 >> shift) & 255) * count + ((bg.0 >> shift) & 255) * (16 - count)) / 16
            };
            px[y * w + x] = (mix(0) << 16) | (mix(8) << 8) | mix(16);
        }
    }
    let mut info = BITMAPINFO::default();
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w as i32,
        biHeight: -(h as i32),
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let _ = StretchDIBits(
        dc,
        r.left,
        r.top,
        w as i32,
        h as i32,
        0,
        0,
        w as i32,
        h as i32,
        Some(px.as_ptr().cast()),
        &info,
        DIB_RGB_COLORS,
        SRCCOPY,
    );
}
unsafe fn balloon(hwnd: HWND, lang: Lang, n: &Notice) {
    let mut info = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_INFO,
        dwInfoFlags: NIIF_INFO,
        ..Default::default()
    };
    let title = lang.text("Repeated audio interruptions", "Частые прерывания музыки");
    let body = format!(
        "{}: {} {}. {}",
        n.app,
        n.cycles,
        lang.text("short cycles", "коротких циклов"),
        lang.text(
            "Click to decide whether to exclude this app.",
            "Нажмите, чтобы решить, исключать ли приложение."
        )
    );
    let t: Vec<u16> = title
        .encode_utf16()
        .take(info.szInfoTitle.len() - 1)
        .collect();
    let b: Vec<u16> = body.encode_utf16().take(info.szInfo.len() - 1).collect();
    info.szInfoTitle[..t.len()].copy_from_slice(&t);
    info.szInfo[..b.len()].copy_from_slice(&b);
    let _ = Shell_NotifyIconW(NIM_MODIFY, &info);
}

unsafe fn update_status(hwnd: HWND, ui: &Ui, force: bool) {
    let (status, pending) = {
        let Ok(s) = ui.state.lock() else { return };
        (s.status.clone(), s.notice.clone())
    };
    let id = pending.as_ref().map(|n| n.id);
    let visible = IsWindowVisible(hwnd).as_bool();
    if let Some(n) = &pending {
        if ui.notified.get() != id {
            ui.notified.set(id);
            if !visible && ui.tray.get() {
                balloon(hwnd, ui.lang.get(), n);
            }
        }
    }
    let changed = ui.last_notice.get() != id;
    if force || changed || (visible && status != *ui.last_status.borrow()) {
        ui.last_notice.set(id);
        let lang = ui.lang.get();
        if force || changed {
            for (id, y, h) in [(STATUS, 86, 24), (STATUS_DETAIL, 111, 19)] {
                if let Some(c) = item(hwnd, id) {
                    let _ = SetWindowPos(
                        c,
                        None,
                        38,
                        layout_y(y),
                        if pending.is_some() { 365 } else { 566 },
                        layout_y(h),
                        SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }
            for b in [ACCEPT_NOTICE, DISMISS_NOTICE] {
                if let Some(control) = item(hwnd, b) {
                    let _ = ShowWindow(control, if pending.is_some() { SW_SHOW } else { SW_HIDE });
                }
            }
            let area = layout_rect(16, 76, 624, 137);
            let _ = InvalidateRect(Some(hwnd), Some(&area), false);
        }
        if let Some(n) = pending {
            put(
                hwnd,
                STATUS,
                &format!(
                    "{}: {}",
                    lang.text("Frequent triggers", "Частые срабатывания"),
                    n.app
                ),
            );
            put(
                hwnd,
                STATUS_DETAIL,
                &format!(
                    "{} {}. {}",
                    n.cycles,
                    lang.text("short cycles", "коротких циклов"),
                    lang.text("Exclude this app?", "Добавить в исключения?")
                ),
            );
        } else {
            let (a, b) = local_status(lang, &status);
            put(hwnd, STATUS, &a);
            put(hwnd, STATUS_DETAIL, &b);
        }
        ui.last_status.replace(status);
    }
}

unsafe fn handle_notice(hwnd: HWND, ui: &Ui, accept: bool) {
    let pending = {
        let Ok(s) = ui.state.lock() else { return };
        s.notice.clone()
    };
    let Some(n) = pending else {
        return;
    };
    if accept {
        let mut cfg = ui.state.lock().unwrap().config.clone();
        cfg.ignore.insert(n.app.clone());
        if cfg.save(&ui.dir.join("settings.ini")).is_err() {
            message(
                hwnd,
                ui.lang.get().text(
                    "Could not save this exclusion. The application is still allowed.",
                    "Не удалось сохранить исключение. Приложение по-прежнему разрешено.",
                ),
                MB_OK | MB_ICONERROR,
            );
            return;
        }
        {
            let mut s = ui.state.lock().unwrap();
            if s.notice.as_ref().is_some_and(|v| v.id == n.id) {
                s.config = cfg;
                s.revision = s.revision.wrapping_add(1);
                s.notice = None;
            }
        }
        // Keep unsaved user text intact while reflecting only this explicitly accepted addition.
        let mut draft = names(&read(hwnd, IGNORE));
        draft.insert(n.app);
        put(hwnd, IGNORE, &list(&draft));
    } else if let Ok(mut s) = ui.state.lock() {
        if s.notice.as_ref().is_some_and(|v| v.id == n.id) {
            s.notice = None;
        }
    }
    update_status(hwnd, ui, true);
}
