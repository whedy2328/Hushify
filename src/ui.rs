use crate::config::{
    list, merge_apps, names, parse_delay, parse_sensitivity, search_apps, sensitivity_text, Config,
};
use crate::diagnostics::LOG_NAME;
use crate::i18n::{local_status, Lang, LANGS};
use crate::repeat_guard::Notice;
use crate::update::{self, Check, Release};
use crate::windows_audio::{self, executable_dir, Shared, State};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, COLORREF, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS,
    HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{
    CreateEventW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetFocus, IsWindowEnabled, SetFocus, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME,
    VK_RETURN, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD,
    NIM_DELETE, NIM_MODIFY, NIN_BALLOONUSERCLICK, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::*;
const CLASS: PCWSTR = w!("HushifySettingsWindow");
const EVENT: PCWSTR = w!("Local\\Hushify.Stop.v1");
const TRAY: u32 = WM_APP + 10;
const SHOW: u32 = WM_APP + 11;
const CLOSE_TO_TRAY: i32 = 100;
const AUTOSTART: i32 = 101;
const IGNORE: i32 = 109;
const ONLY: i32 = 110;
const ADVANCED: i32 = 111;
const STATUS: i32 = 112;
const APPLY: i32 = 113;
const ACCEPT_NOTICE: i32 = 149;
const DISMISS_NOTICE: i32 = 150;
const EXIT: i32 = 114;
const OPEN: i32 = 115;
const HIDE: i32 = 116;
const LANG_PICK: i32 = 117;
const LANG_AUTO: usize = 3000;
const LANG_BASE: usize = 3001;
const LANGUAGE_POPUP_CLASS: PCWSTR = w!("HushifyLanguagePopup");
const PROMPT_CLASS: PCWSTR = w!("HushifyPromptWindow");
const MESSAGE_CLASS: PCWSTR = w!("HushifyMessageWindow");
const MESSAGE_BODY: i32 = 310;
const APP_PICKER_CLASS: PCWSTR = w!("HushifyAppPicker");
const APP_SEARCH: i32 = 311;
const APP_LIST: i32 = 312;
const APP_HINT: i32 = 313;
const APP_EMPTY: i32 = 314;
const PICK_IGNORE: i32 = 154;
const PICK_ONLY: i32 = 155;
const RESET: i32 = 156;
const PROMPT_TITLE: i32 = 301;
const PROMPT_APP: i32 = 302;
const PROMPT_COUNT: i32 = 303;
const PROMPT_QUESTION: i32 = 304;
const AUTOPLAY: i32 = 121;
const AUTOPLAY_HINT: i32 = 123;
const STATUS_DETAIL: i32 = 122;
const HEADER: i32 = 130;
const TAG: i32 = 131;
const VERSION: i32 = 152;
const UPDATES: i32 = 153;
const UPDATE_CHECK: usize = 4000;
const UPDATE_AUTO: usize = 4001;
const GENERAL: i32 = 132;
const FILTERS: i32 = 136;
const DETECTION: i32 = 137;
const SENSITIVITY_L: i32 = 138;
const MIN_SOUND_L: i32 = 139;
const QUIET_L: i32 = 140;
const SENSITIVITY: i32 = 145;
const MIN_SOUND: i32 = 146;
const QUIET: i32 = 147;
const DIAGNOSTICS: i32 = 148;
const OPEN_LOG: i32 = 151;
const ADVANCED_IDS: [i32; 16] = [
    DETECTION,
    SENSITIVITY_L,
    MIN_SOUND_L,
    QUIET_L,
    SENSITIVITY,
    MIN_SOUND,
    QUIET,
    FILTERS,
    IGNORE_L,
    IGNORE,
    ONLY_L,
    DIAGNOSTICS,
    OPEN_LOG,
    PICK_IGNORE,
    PICK_ONLY,
    RESET,
];
const COMPACT_HEIGHT: i32 = 417;
const EXPANDED_HEIGHT: i32 = 801;
const IGNORE_L: i32 = 143;
const ONLY_L: i32 = 144;
const TIMER: usize = 1;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}
thread_local! { static LIGHT: Cell<bool> = const { Cell::new(false) }; }
fn light() -> bool {
    LIGHT.get()
}
fn palette(dark: COLORREF, day: COLORREF) -> COLORREF {
    if light() {
        day
    } else {
        dark
    }
}
fn bg() -> COLORREF {
    palette(rgb(30, 30, 30), rgb(243, 245, 244))
}
fn card() -> COLORREF {
    palette(rgb(42, 42, 42), rgb(255, 255, 255))
}
fn border() -> COLORREF {
    palette(rgb(61, 61, 61), rgb(209, 216, 212))
}
fn field() -> COLORREF {
    palette(rgb(35, 35, 35), rgb(247, 249, 248))
}
fn fg() -> COLORREF {
    palette(rgb(245, 245, 245), rgb(25, 34, 29))
}
fn sub() -> COLORREF {
    palette(rgb(175, 181, 178), rgb(83, 96, 88))
}
fn green() -> COLORREF {
    palette(rgb(111, 227, 169), rgb(24, 128, 79))
}
fn deep() -> COLORREF {
    palette(rgb(16, 45, 33), rgb(255, 255, 255))
}
fn amber() -> COLORREF {
    palette(rgb(255, 201, 109), rgb(153, 89, 10))
}
fn hover() -> COLORREF {
    palette(rgb(37, 66, 50), rgb(225, 242, 232))
}
unsafe fn system_light() -> bool {
    let mut value = 0u32;
    let mut bytes = 4u32;
    RegGetValueW(
        HKEY_CURRENT_USER,
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("AppsUseLightTheme"),
        RRF_RT_REG_DWORD,
        None,
        Some((&mut value as *mut u32).cast()),
        Some(&mut bytes),
    ) == ERROR_SUCCESS
        && value != 0
}
unsafe fn update_window_theme(hwnd: HWND) {
    LIGHT.set(system_light());
    let dark = i32::from(!light());
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        (&dark as *const i32).cast(),
        std::mem::size_of_val(&dark) as u32,
    );
    let _ = RedrawWindow(
        Some(hwnd),
        None,
        None,
        RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN,
    );
}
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
    bg: [HBRUSH; 2],
    card: [HBRUSH; 2],
    field: [HBRUSH; 2],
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
    fn bg(&self) -> HBRUSH {
        self.bg[usize::from(light())]
    }
    fn card(&self) -> HBRUSH {
        self.card[usize::from(light())]
    }
    fn field(&self) -> HBRUSH {
        self.field[usize::from(light())]
    }
    unsafe fn new() -> Self {
        Self {
            bg: [
                CreateSolidBrush(rgb(30, 30, 30)),
                CreateSolidBrush(rgb(243, 245, 244)),
            ],
            card: [
                CreateSolidBrush(rgb(42, 42, 42)),
                CreateSolidBrush(rgb(255, 255, 255)),
            ],
            field: [
                CreateSolidBrush(rgb(35, 35, 35)),
                CreateSolidBrush(rgb(247, 249, 248)),
            ],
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
                self.bg[0].0,
                self.bg[1].0,
                self.card[0].0,
                self.card[1].0,
                self.field[0].0,
                self.field[1].0,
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
    question_open: Cell<bool>,
    lang: Cell<Lang>,
    automatic_lang: Cell<bool>,
    close_to_tray: Cell<bool>,
    advanced: Cell<bool>,
    autostart: Cell<bool>,
    autoplay: Cell<bool>,
    diagnostics: Cell<bool>,
    auto_update: Cell<bool>,
    updates: RefCell<UpdateState>,
    theme: Theme,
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
        (TAG, "Automatic Spotify pause", "Автопауза Spotify"),
        (GENERAL, "General", "Основное"),
        (
            CLOSE_TO_TRAY,
            "Close to tray",
            "Сворачивать в трей при закрытии",
        ),
        (AUTOSTART, "Start with Windows", "Запуск вместе с Windows"),
        (
            AUTOPLAY,
            "Play Spotify on next launch",
            "Запуск музыки при старте",
        ),
        (
            AUTOPLAY_HINT,
            "Optional: enable auto-start in Spotify’s own settings.",
            "При желании включите автозапуск в настройках Spotify.",
        ),
        (FILTERS, "App filters", "Фильтры приложений"),
        (DETECTION, "Detection", "Обнаружение"),
        (SENSITIVITY_L, "Sensitivity (%)", "Чувствительность (%)"),
        (MIN_SOUND_L, "Minimum sound (ms)", "Мин. звук (мс)"),
        (QUIET_L, "Resume after quiet (ms)", "Ожидание (мс)"),
        (DIAGNOSTICS, "Diagnostic log", "Журнал диагностики"),
        (OPEN_LOG, "Open log", "Открыть журнал"),
        (RESET, "Reset settings", "Сбросить настройки"),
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
        (ACCEPT_NOTICE, "Exclude", "Исключить"),
        (DISMISS_NOTICE, "Not now", "Не сейчас"),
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
    put(
        hwnd,
        LANG_PICK,
        &format!("{} ▾", l.code().to_ascii_uppercase()),
    );
    update_button(hwnd, ui);
    translate_advanced(hwnd, ui);
    update_status(hwnd, ui, true);
    let _ = InvalidateRect(Some(hwnd), None, true);
}
unsafe fn build(hwnd: HWND, ui: &Ui, c: &Config) {
    let t = &ui.theme;
    label(hwnd, HEADER, 22, 10, 112, 38, t.title);
    label(hwnd, VERSION, 137, 27, 85, 22, t.small);
    put(hwnd, VERSION, env!("CARGO_PKG_VERSION"));
    label(hwnd, TAG, 24, 46, 305, 19, t.small);
    button(hwnd, UPDATES, 226, 24, 116, 30, t.font);
    button(hwnd, LANG_PICK, 348, 24, 104, 30, t.font);
    label(hwnd, STATUS, 38, 77, 414, 24, t.section);
    label(hwnd, STATUS_DETAIL, 38, 102, 414, 19, t.small);
    button(hwnd, ACCEPT_NOTICE, 271, 79, 86, 36, t.font);
    button(hwnd, DISMISS_NOTICE, 363, 79, 90, 36, t.font);
    label(hwnd, GENERAL, 27, 141, 416, 22, t.section);
    button(hwnd, AUTOSTART, 27, 166, 416, 34, t.font);
    button(hwnd, AUTOPLAY, 27, 200, 416, 34, t.font);
    label(hwnd, AUTOPLAY_HINT, 35, 235, 404, 37, t.small);
    button(hwnd, CLOSE_TO_TRAY, 27, 272, 416, 32, t.font);
    button(hwnd, ADVANCED, 20, 318, 430, 38, t.font);
    label(hwnd, DETECTION, 27, 372, 416, 24, t.section);
    label(hwnd, SENSITIVITY_L, 27, 402, 280, 25, t.font);
    edit(
        hwnd,
        SENSITIVITY,
        &sensitivity_text(c.sensitivity),
        327,
        402,
        104,
        24,
        t.font,
    );
    label(hwnd, MIN_SOUND_L, 27, 434, 280, 25, t.font);
    edit(
        hwnd,
        MIN_SOUND,
        &c.min_sound_ms.to_string(),
        327,
        434,
        104,
        24,
        t.font,
    );
    label(hwnd, QUIET_L, 27, 466, 280, 25, t.font);
    edit(
        hwnd,
        QUIET,
        &c.quiet_ms.to_string(),
        327,
        466,
        104,
        24,
        t.font,
    );
    label(hwnd, FILTERS, 27, 523, 416, 24, t.section);
    label(hwnd, IGNORE_L, 27, 549, 416, 22, t.small);
    edit(hwnd, IGNORE, &list(&c.ignore), 36, 574, 345, 24, t.font);
    button(hwnd, PICK_IGNORE, 396, 569, 47, 33, t.font);
    put(hwnd, PICK_IGNORE, "+");
    label(hwnd, ONLY_L, 27, 605, 416, 22, t.small);
    edit(hwnd, ONLY, &list(&c.only), 36, 630, 345, 24, t.font);
    button(hwnd, PICK_ONLY, 396, 625, 47, 33, t.font);
    put(hwnd, PICK_ONLY, "+");
    button(hwnd, DIAGNOSTICS, 27, 668, 274, 32, t.font);
    button(hwnd, OPEN_LOG, 312, 668, 130, 32, t.font);
    button(hwnd, RESET, 20, 708, 430, 35, t.font);
    button(hwnd, APPLY, 20, 366, 138, 39, t.font);
    button(hwnd, HIDE, 166, 366, 138, 39, t.font);
    button(hwnd, EXIT, 312, 366, 138, 39, t.font);
    layout_advanced(hwnd, ui, false);
    translate(hwnd, ui);
    install_tooltips(hwnd, ui);
}
unsafe fn translate_advanced(hwnd: HWND, ui: &Ui) {
    let l = ui.lang.get();
    let name = l.text("Advanced settings", "Продвинутые параметры");
    put(
        hwnd,
        ADVANCED,
        &format!("{}  {}", name, if ui.advanced.get() { "▴" } else { "▾" }),
    );
}
unsafe fn layout_advanced(hwnd: HWND, ui: &Ui, resize: bool) {
    let expanded = ui.advanced.get();
    for id in ADVANCED_IDS.into_iter().chain([ONLY]) {
        if let Some(h) = item(hwnd, id) {
            let _ = ShowWindow(h, if expanded { SW_SHOW } else { SW_HIDE });
        }
    }
    let y = if expanded { 752 } else { 366 };
    for (id, x) in [(APPLY, 20), (HIDE, 166), (EXIT, 312)] {
        if let Some(h) = item(hwnd, id) {
            let _ = SetWindowPos(
                h,
                None,
                x,
                layout_y(y),
                138,
                layout_y(39),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }
    if resize {
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let mut frame = rect(
            0,
            0,
            470,
            layout_y(if expanded {
                EXPANDED_HEIGHT
            } else {
                COMPACT_HEIGHT
            }),
        );
        let _ = AdjustWindowRectEx(&mut frame, style, false, WINDOW_EX_STYLE(0));
        let height = frame.bottom - frame.top;
        let mut pos = RECT::default();
        let _ = GetWindowRect(hwnd, &mut pos);
        let mut monitor = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let mut top = pos.top;
        if GetMonitorInfoW(
            MonitorFromRect(&pos, MONITOR_DEFAULTTONEAREST),
            &mut monitor,
        )
        .as_bool()
        {
            top = top.clamp(
                monitor.rcWork.top,
                (monitor.rcWork.bottom - height).max(monitor.rcWork.top),
            );
        }
        let _ = SetWindowPos(
            hwnd,
            None,
            pos.left,
            top,
            frame.right - frame.left,
            height,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    translate_advanced(hwnd, ui);
    let _ = InvalidateRect(Some(hwnd), None, true);
}
unsafe fn valid_number(hwnd: HWND, id: i32) -> bool {
    if id == SENSITIVITY {
        parse_sensitivity(&read(hwnd, id)).is_some()
    } else {
        parse_delay(&read(hwnd, id)).is_some()
    }
}
fn invalid_border() -> COLORREF {
    palette(rgb(244, 103, 103), rgb(184, 40, 52))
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
    FillRect(dc, &client, ui.theme.bg());
    round(dc, layout_rect(16, 66, 454, 127), card(), border(), 12);
    smooth_pill(
        dc,
        layout_rect(23, 76, 31, 117),
        if ui.last_notice.get().is_some() {
            amber()
        } else {
            green()
        },
        card(),
    );
    round(dc, layout_rect(16, 134, 454, 310), card(), border(), 12);
    if ui.advanced.get() {
        round(dc, layout_rect(16, 364, 454, 509), card(), border(), 12);
        for (id, y) in [(SENSITIVITY, 397), (MIN_SOUND, 429), (QUIET, 461)] {
            round(
                dc,
                layout_rect(319, y, 439, y + 33),
                field(),
                if valid_number(hwnd, id) {
                    border()
                } else {
                    invalid_border()
                },
                7,
            );
        }
        round(dc, layout_rect(16, 515, 454, 660), card(), border(), 12);
        round(dc, layout_rect(27, 569, 389, 602), field(), border(), 7);
        round(dc, layout_rect(27, 625, 389, 658), field(), border(), 7);
        round(dc, layout_rect(16, 665, 454, 703), card(), border(), 12);
    }
    let _ = EndPaint(hwnd, &ps);
}
unsafe fn draw_button(ui: &Ui, d: &DRAWITEMSTRUCT) {
    let id = d.CtlID as i32;
    let dc = d.hDC;
    let r = d.rcItem;
    let toggled = match id {
        CLOSE_TO_TRAY => Some(ui.close_to_tray.get()),
        AUTOSTART => Some(ui.autostart.get()),
        AUTOPLAY => Some(ui.autoplay.get()),
        DIAGNOSTICS => Some(ui.diagnostics.get()),
        _ => None,
    };
    let selected = match id {
        UPDATES => ui.updates.borrow().available.is_some() || ui.updates.borrow().staged.is_some(),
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
        FillRect(dc, &r, ui.theme.card());
        let right = r.right - 9;
        let cy = (r.top + r.bottom) / 2;
        smooth_switch(dc, right - 43, cy - 11, on, focus);
        if focus {
            round(
                dc,
                rect(r.left + 1, r.top + 2, r.right - 53, r.bottom - 2),
                card(),
                green(),
                7,
            );
        }
        SetTextColor(dc, fg());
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
                palette(rgb(87, 190, 143), rgb(15, 100, 61))
            } else {
                green()
            }
        } else if selected {
            hover()
        } else if pushed {
            field()
        } else {
            card()
        };
        let line = if selected || focus { green() } else { border() };
        let surrounding = if matches!(
            id,
            LANG_PICK | UPDATES | ADVANCED | APPLY | HIDE | EXIT | RESET
        ) {
            ui.theme.bg()
        } else {
            ui.theme.card()
        };
        FillRect(dc, &r, surrounding);
        round(dc, r, bg, line, 8);
        SetTextColor(
            dc,
            if id == APPLY || id == ACCEPT_NOTICE {
                deep()
            } else if selected {
                green()
            } else {
                fg()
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
    let tip = wide(&format!(
        "Hushify - {}",
        ui.lang
            .get()
            .text("Automatic Spotify pause", "Автопауза Spotify")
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
#[derive(Clone, Copy)]
enum DialogTone {
    Info,
    Warning,
    Error,
}
impl DialogTone {
    fn color(self) -> COLORREF {
        match self {
            Self::Info => green(),
            Self::Warning => amber(),
            Self::Error => invalid_border(),
        }
    }
    fn from_style(style: MESSAGEBOX_STYLE) -> Self {
        match style.0 & 0xf0 {
            0x10 => Self::Error,
            0x30 => Self::Warning,
            _ => Self::Info,
        }
    }
}
struct MessageDialog<'a> {
    ui: &'a Ui,
    tone: DialogTone,
    height: i32,
    result: Cell<Option<bool>>,
}
unsafe extern "system" fn message_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const MessageDialog<'_>;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let p = &*ptr;
    let ui = p.ui;
    match msg {
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            update_window_theme(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            FillRect(dc, &client, ui.theme.bg());
            round(
                dc,
                layout_rect(16, 57, 404, p.height - 12),
                card(),
                border(),
                12,
            );
            smooth_pill(dc, layout_rect(24, 70, 31, 99), p.tone.color(), card());
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => {
            let dc = HDC(wp.0 as *mut _);
            let id = GetDlgCtrlID(HWND(lp.0 as *mut _));
            let root = id == HEADER;
            SetTextColor(dc, fg());
            SetBkColor(dc, if root { bg() } else { card() });
            SetBkMode(dc, TRANSPARENT);
            LRESULT(if root {
                ui.theme.bg().0
            } else {
                ui.theme.card().0
            } as isize)
        }
        WM_DRAWITEM => {
            if lp.0 != 0 {
                draw_button(ui, &*(lp.0 as *const DRAWITEMSTRUCT));
            }
            LRESULT(1)
        }
        WM_COMMAND => {
            match (wp.0 & 0xffff) as i32 {
                ACCEPT_NOTICE => {
                    p.result.set(Some(true));
                    let _ = DestroyWindow(hwnd);
                }
                DISMISS_NOTICE | 2 => {
                    p.result.set(Some(false));
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            p.result.set(Some(false));
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
unsafe fn custom_message(
    owner: HWND,
    ui: &Ui,
    title: &str,
    txt: &str,
    tone: DialogTone,
    accept: &str,
    cancel: Option<&str>,
) -> Option<bool> {
    let module = GetModuleHandleW(PCWSTR::null()).ok()?;
    let instance = HINSTANCE(module.0);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(message_proc),
        hInstance: instance,
        lpszClassName: MESSAGE_CLASS,
        hIcon: ui.icon,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    };
    let _ = RegisterClassW(&wc);
    // Measure wrapped message text so every translation fits without clipping.
    let mut body: Vec<u16> = txt.encode_utf16().collect();
    let dc = GetDC(Some(owner));
    let mut measured = rect(0, 0, 350, 0);
    if !dc.0.is_null() {
        let old_font = SelectObject(dc, HGDIOBJ(ui.theme.font.0));
        DrawTextW(
            dc,
            &mut body,
            &mut measured,
            DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
        );
        SelectObject(dc, old_font);
        let _ = ReleaseDC(Some(owner), dc);
    }
    let body_height = (((measured.bottom - measured.top).max(0) * 100 + 93) / 94 + 14).max(47);
    let height = 70 + body_height + 61;
    let style = WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let ex = WS_EX_DLGMODALFRAME;
    let mut frame = rect(0, 0, 420, layout_y(height));
    let _ = AdjustWindowRectEx(&mut frame, style, false, ex);
    let width = frame.right - frame.left;
    let full_height = frame.bottom - frame.top;
    let mut r = RECT::default();
    let _ = GetWindowRect(owner, &mut r);
    let mut monitor = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let work = if GetMonitorInfoW(
        MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST),
        &mut monitor,
    )
    .as_bool()
    {
        monitor.rcWork
    } else {
        r
    };
    if !IsWindowVisible(owner).as_bool() || IsIconic(owner).as_bool() {
        r = work;
    }
    let x = ((r.left + r.right - width) / 2).clamp(work.left, (work.right - width).max(work.left));
    let y = ((r.top + r.bottom - full_height) / 2)
        .clamp(work.top, (work.bottom - full_height).max(work.top));
    let hwnd = CreateWindowExW(
        ex,
        MESSAGE_CLASS,
        w!("Hushify"),
        style,
        x,
        y,
        width,
        full_height,
        Some(owner),
        None,
        Some(instance),
        None,
    )
    .ok()?;
    update_window_theme(hwnd);
    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const std::ffi::c_void,
        std::mem::size_of_val(&corner) as u32,
    );
    let dialog = Box::new(MessageDialog {
        ui,
        tone,
        height,
        result: Cell::new(None),
    });
    SetWindowLongPtrW(
        hwnd,
        GWLP_USERDATA,
        (&*dialog as *const MessageDialog<'_>) as isize,
    );
    let t = &ui.theme;
    label(hwnd, HEADER, 22, 10, 377, 38, t.title);
    put(hwnd, HEADER, title);
    label(hwnd, MESSAGE_BODY, 39, 70, 350, body_height, t.font);
    put(hwnd, MESSAGE_BODY, txt);
    let by = 70 + body_height + 7;
    if let Some(cancel) = cancel {
        button(hwnd, ACCEPT_NOTICE, 27, by, 178, 34, t.font);
        button(hwnd, DISMISS_NOTICE, 213, by, 178, 34, t.font);
        put(hwnd, DISMISS_NOTICE, cancel);
    } else {
        button(hwnd, ACCEPT_NOTICE, 251, by, 140, 34, t.font);
    }
    put(hwnd, ACCEPT_NOTICE, accept);
    let previous = ui.question_open.replace(true);
    let was_enabled = IsWindowEnabled(owner).as_bool();
    if was_enabled {
        let _ = EnableWindow(owner, false);
    }
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    if let Some(h) = item(
        hwnd,
        if cancel.is_some() {
            DISMISS_NOTICE
        } else {
            ACCEPT_NOTICE
        },
    ) {
        let _ = SetFocus(Some(h));
    }
    let mut msg = MSG::default();
    while IsWindow(Some(hwnd)).as_bool() {
        let status = GetMessageW(&mut msg, None, 0, 0).0;
        if status <= 0 {
            if status == 0 {
                PostQuitMessage(msg.wParam.0 as i32);
            }
            break;
        }
        if msg.message == WM_KEYDOWN && (msg.hwnd == hwnd || IsChild(hwnd, msg.hwnd).as_bool()) {
            match msg.wParam.0 as u16 {
                key if key == VK_ESCAPE.0 => {
                    dialog.result.set(Some(false));
                    let _ = DestroyWindow(hwnd);
                    continue;
                }
                key if key == VK_RETURN.0 => {
                    let accept = cancel.is_none() || GetDlgCtrlID(GetFocus()) == ACCEPT_NOTICE;
                    dialog.result.set(Some(accept));
                    let _ = DestroyWindow(hwnd);
                    continue;
                }
                _ => {}
            }
        }
        if !IsDialogMessageW(hwnd, &msg).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if IsWindow(Some(hwnd)).as_bool() {
        let _ = DestroyWindow(hwnd);
    }
    if was_enabled && IsWindow(Some(owner)).as_bool() {
        let _ = EnableWindow(owner, true);
        let _ = SetForegroundWindow(owner);
    }
    ui.question_open.set(previous);
    Some(dialog.result.get().unwrap_or(false))
}
unsafe fn message(hwnd: HWND, txt: &str, style: MESSAGEBOX_STYLE) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Ui;
    if let Some(ui) = ptr.as_ref() {
        let lang = ui.lang.get();
        let tone = DialogTone::from_style(style);
        let title = match tone {
            DialogTone::Info => lang.text("Information", "Информация"),
            DialogTone::Warning => lang.text("Warning", "Предупреждение"),
            DialogTone::Error => lang.text("Error", "Ошибка"),
        };
        if custom_message(hwnd, ui, title, txt, tone, "OK", None).is_some() {
            return;
        }
    }
    // Only fallback when native window creation fails.
    let b = wide(txt);
    let _ = MessageBoxW(Some(hwnd), PCWSTR(b.as_ptr()), w!("Hushify"), style);
}
unsafe fn update_message(hwnd: HWND, ui: &Ui, txt: &str, style: MESSAGEBOX_STYLE) {
    let title = ui.lang.get().text("Updates", "Обновления");
    if custom_message(
        hwnd,
        ui,
        title,
        txt,
        DialogTone::from_style(style),
        "OK",
        None,
    )
    .is_none()
    {
        message(hwnd, txt, style);
    }
}
#[derive(Default)]
struct UpdateState {
    job: Option<Receiver<UpdateResult>>,
    manual: bool,
    available: Option<Release>,
    staged: Option<PathBuf>,
    notified: Option<String>,
    downloading: bool,
}
enum UpdateResult {
    Checked(Result<Check, String>),
    Downloaded(Result<PathBuf, String>),
}
unsafe fn update_button(hwnd: HWND, ui: &Ui) {
    let lang = ui.lang.get();
    let u = ui.updates.borrow();
    let label = if u.downloading {
        lang.text("Updating…", "Загрузка…")
    } else if u.job.is_some() {
        lang.text("Checking…", "Проверка…")
    } else if u.available.is_some() || u.staged.is_some() {
        lang.text("Update ready", "Новая версия")
    } else {
        lang.text("Updates", "Обновления")
    };
    drop(u);
    put(hwnd, UPDATES, label);
    redraw(hwnd, UPDATES);
}
unsafe fn update_notice(hwnd: HWND, ui: &Ui, version: &str) {
    let l = ui.lang.get();
    let body = wide(&format!(
        "{} {}",
        l.text(
            "New Hushify version available:",
            "Доступна новая версия Hushify:"
        ),
        version
    ));
    let title = wide("Hushify");
    let mut n = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_INFO,
        dwInfoFlags: NIIF_INFO,
        ..Default::default()
    };
    let count = body.len().min(n.szInfo.len() - 1);
    n.szInfo[..count].copy_from_slice(&body[..count]);
    n.szInfoTitle[..title.len()].copy_from_slice(&title);
    let _ = Shell_NotifyIconW(NIM_MODIFY, &n);
}
unsafe fn begin_check(hwnd: HWND, ui: &Ui, manual: bool) {
    let mut u = ui.updates.borrow_mut();
    if u.job.is_some() {
        u.manual |= manual;
        return;
    }
    let (tx, rx) = mpsc::channel();
    u.job = Some(rx);
    u.manual = manual;
    u.downloading = false;
    drop(u);
    std::thread::spawn(move || {
        let _ = tx.send(UpdateResult::Checked(update::check()));
    });
    update_button(hwnd, ui);
}
unsafe fn begin_download(hwnd: HWND, ui: &Ui, r: Release, manual: bool) {
    let mut u = ui.updates.borrow_mut();
    if u.job.is_some() || u.staged.is_some() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let dir = ui.dir.clone();
    u.job = Some(rx);
    u.manual = manual;
    u.downloading = true;
    drop(u);
    std::thread::spawn(move || {
        let _ = tx.send(UpdateResult::Downloaded(update::stage(&r, &dir)));
    });
    update_button(hwnd, ui);
}
unsafe fn ask_update(hwnd: HWND, ui: &Ui, release: &Release) -> bool {
    let l = ui.lang.get();
    let text = format!(
        "{} {}\n\n{}",
        l.text(
            "New Hushify version available:",
            "Доступна новая версия Hushify:"
        ),
        release.version,
        l.text(
            "Install and restart Hushify?",
            "Установить и перезапустить Hushify?"
        )
    );
    custom_message(
        hwnd,
        ui,
        l.text("Updates", "Обновления"),
        &text,
        DialogTone::Info,
        l.text("Install", "Установить"),
        Some(l.text("Cancel", "Отмена")),
    )
    .unwrap_or(false)
}
unsafe fn manual_update(hwnd: HWND, ui: &Ui) {
    let (release, staged, checking) = {
        let u = ui.updates.borrow();
        (u.available.clone(), u.staged.is_some(), u.job.is_some())
    };
    if checking {
        let mut u = ui.updates.borrow_mut();
        if !u.downloading {
            u.manual = true;
        }
        return;
    }
    if let Some(r) = release {
        if ask_update(hwnd, ui, &r) {
            if staged {
                ui.updates.borrow_mut().manual = true;
                poll_update(hwnd, ui);
            } else {
                begin_download(hwnd, ui, r, true);
            }
        }
    } else {
        begin_check(hwnd, ui, true);
    }
}
unsafe fn update_menu(hwnd: HWND, ui: &Ui) {
    let l = ui.lang.get();
    let rows = vec![
        (
            UPDATE_CHECK,
            l.text("Check / install update", "Проверить / установить")
                .to_string(),
            false,
        ),
        (
            UPDATE_AUTO,
            l.text("Automatic updates", "Автообновление").to_string(),
            ui.auto_update.get(),
        ),
    ];
    match choose_popup(hwnd, ui, UPDATES, rows, 280) {
        Some(UPDATE_CHECK) => manual_update(hwnd, ui),
        Some(UPDATE_AUTO) => {
            let enabled = !ui.auto_update.get();
            let mut cfg = ui.state.lock().unwrap().config.clone();
            cfg.auto_update = enabled;
            if cfg.save(&ui.dir.join("settings.ini")).is_ok() {
                ui.auto_update.set(enabled);
                if let Ok(mut s) = ui.state.lock() {
                    s.config = cfg;
                    s.revision = s.revision.wrapping_add(1);
                }
                if enabled {
                    let available = ui.updates.borrow().available.clone();
                    if let Some(r) = available {
                        begin_download(hwnd, ui, r, false);
                    }
                }
            } else {
                message(hwnd, l.text("Could not save settings.ini. Move Hushify to a writable folder.", "Не удалось сохранить settings.ini. Переместите Hushify в папку с разрешением на запись."), MB_OK|MB_ICONERROR);
            }
        }
        _ => {}
    }
}
unsafe fn poll_update(hwnd: HWND, ui: &Ui) {
    if ui.question_open.get() {
        return;
    }
    let result = {
        let mut u = ui.updates.borrow_mut();
        let r = u.job.as_ref().map(|rx| rx.try_recv());
        match r {
            Some(Ok(v)) => {
                u.job = None;
                u.downloading = false;
                Some((v, u.manual))
            }
            Some(Err(TryRecvError::Disconnected)) => {
                u.job = None;
                u.downloading = false;
                None
            }
            _ => None,
        }
    };
    let l = ui.lang.get();
    if let Some((result, manual)) = result {
        match result {
            UpdateResult::Checked(Ok(Check::Available(r))) => {
                let notify = {
                    let mut u = ui.updates.borrow_mut();
                    u.available = Some(r.clone());
                    let notify = u.notified.as_deref() != Some(&r.version);
                    u.notified = Some(r.version.clone());
                    notify
                };
                if notify {
                    update_notice(hwnd, ui, &r.version);
                }
                if manual {
                    if ask_update(hwnd, ui, &r) {
                        begin_download(hwnd, ui, r, true);
                    }
                } else if ui.auto_update.get() {
                    begin_download(hwnd, ui, r, false);
                }
            }
            UpdateResult::Checked(Ok(Check::Current)) => {
                ui.updates.borrow_mut().available = None;
                if manual {
                    update_message(
                        hwnd,
                        ui,
                        l.text(
                            "Hushify is up to date.",
                            "Установлена последняя версия Hushify.",
                        ),
                        MB_OK | MB_ICONINFORMATION,
                    );
                }
            }
            UpdateResult::Checked(Ok(Check::NoRelease)) => {
                if manual {
                    update_message(
                        hwnd,
                        ui,
                        l.text(
                            "No public release available.",
                            "Публичных релизов пока нет.",
                        ),
                        MB_OK | MB_ICONINFORMATION,
                    );
                }
            }
            UpdateResult::Downloaded(Ok(path)) => {
                ui.updates.borrow_mut().staged = Some(path);
            }
            UpdateResult::Checked(Err(_)) | UpdateResult::Downloaded(Err(_)) => {
                if manual {
                    update_message(
                        hwnd,
                        ui,
                        l.text(
                            "Update failed. Try again later.",
                            "Не удалось обновить. Повторите попытку позже.",
                        ),
                        MB_OK | MB_ICONWARNING,
                    );
                }
            }
        }
        update_button(hwnd, ui);
    }
    let (path, manual) = {
        let u = ui.updates.borrow();
        (u.staged.clone(), u.manual)
    };
    // Automatic installation waits until the window is hidden/minimized, so it
    // cannot interrupt someone editing settings. Explicit manual install can restart immediately.
    let background = !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool();
    if let Some(path) = path {
        if manual || (ui.auto_update.get() && background) {
            match update::launch(&path, background) {
                Ok(()) => {
                    ui.updates.borrow_mut().staged = None; // helper now owns the file
                    let _ = SetEvent(ui.stop);
                    let _ = DestroyWindow(hwnd);
                }
                Err(_) => {
                    let _ = std::fs::remove_file(&path);
                    ui.updates.borrow_mut().staged = None;
                    if manual {
                        update_message(
                            hwnd,
                            ui,
                            l.text(
                                "Update failed. Try again later.",
                                "Не удалось обновить. Повторите попытку позже.",
                            ),
                            MB_OK | MB_ICONWARNING,
                        );
                    }
                    update_button(hwnd, ui);
                }
            }
        }
    }
}
/// Snapshot running executable basenames only when the picker is opened.
fn running_apps() -> windows::core::Result<Vec<String>> {
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut apps = BTreeSet::new();
        let own = std::env::current_exe().ok().and_then(|p| {
            p.file_name()
                .map(|s| s.to_string_lossy().to_ascii_lowercase())
        });
        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let end = entry
                    .szExeFile
                    .iter()
                    .position(|&n| n == 0)
                    .unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]).to_ascii_lowercase();
                if name.ends_with(".exe")
                    && !matches!(name.as_str(), "spotify.exe" | "hushify.exe" | "audiodg.exe")
                    && own.as_deref() != Some(&name)
                {
                    apps.insert(name);
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snapshot);
        Ok(apps.into_iter().collect())
    }
}
struct AppPicker<'a> {
    ui: &'a Ui,
    all: Vec<String>,
    visible: RefCell<Vec<String>>,
    selected: RefCell<HashSet<String>>,
    accepted: Cell<bool>,
}
unsafe fn save_picker_selection(hwnd: HWND, p: &AppPicker<'_>) {
    if let Some(listbox) = item(hwnd, APP_LIST) {
        let mut selected = p.selected.borrow_mut();
        for (index, app) in p.visible.borrow().iter().enumerate() {
            if SendMessageW(listbox, LB_GETSEL, Some(WPARAM(index)), None).0 > 0 {
                selected.insert(app.clone());
            } else {
                selected.remove(app);
            }
        }
    }
}
unsafe fn fill_picker(hwnd: HWND, p: &AppPicker<'_>) {
    let Some(listbox) = item(hwnd, APP_LIST) else {
        return;
    };
    let visible = search_apps(&p.all, &read(hwnd, APP_SEARCH));
    SendMessageW(listbox, WM_SETREDRAW, Some(WPARAM(0)), None);
    SendMessageW(listbox, LB_RESETCONTENT, None, None);
    let mut added = Vec::new();
    for app in visible {
        let name = wide(&app);
        let index = SendMessageW(
            listbox,
            LB_ADDSTRING,
            None,
            Some(LPARAM(name.as_ptr() as isize)),
        )
        .0;
        if index >= 0 {
            if p.selected.borrow().contains(&app) {
                SendMessageW(listbox, LB_SETSEL, Some(WPARAM(1)), Some(LPARAM(index)));
            }
            added.push(app);
        }
    }
    let empty = added.is_empty();
    p.visible.replace(added);
    SendMessageW(listbox, WM_SETREDRAW, Some(WPARAM(1)), None);
    let _ = InvalidateRect(Some(listbox), None, true);
    if let Some(h) = item(hwnd, APP_EMPTY) {
        let _ = ShowWindow(h, if empty { SW_SHOW } else { SW_HIDE });
    }
}
unsafe extern "system" fn app_picker_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const AppPicker<'_>;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let p = &*ptr;
    let ui = p.ui;
    match msg {
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            update_window_theme(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut r = RECT::default();
            let _ = GetClientRect(hwnd, &mut r);
            FillRect(dc, &r, ui.theme.bg());
            round(dc, layout_rect(16, 57, 404, 381), card(), border(), 12);
            round(dc, layout_rect(27, 67, 393, 100), field(), border(), 7);
            round(dc, layout_rect(27, 108, 393, 315), field(), border(), 7);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            let dc = HDC(wp.0 as *mut _);
            let id = GetDlgCtrlID(HWND(lp.0 as *mut _));
            let (bk, brush) = if id == HEADER {
                (bg(), ui.theme.bg())
            } else if matches!(id, APP_SEARCH | APP_LIST | APP_EMPTY) {
                (field(), ui.theme.field())
            } else {
                (card(), ui.theme.card())
            };
            SetTextColor(
                dc,
                if matches!(id, APP_HINT | APP_EMPTY) {
                    sub()
                } else {
                    fg()
                },
            );
            SetBkColor(dc, bk);
            if msg == WM_CTLCOLORSTATIC {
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
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as i32;
            let notification = ((wp.0 >> 16) & 0xffff) as u32;
            match id {
                APP_SEARCH if notification == EN_CHANGE as u32 => {
                    save_picker_selection(hwnd, p);
                    fill_picker(hwnd, p);
                }
                APP_LIST if notification == LBN_SELCHANGE as u32 => {
                    save_picker_selection(hwnd, p);
                }
                ACCEPT_NOTICE => {
                    save_picker_selection(hwnd, p);
                    p.accepted.set(true);
                    let _ = DestroyWindow(hwnd);
                }
                DISMISS_NOTICE | 2 => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
unsafe fn choose_apps(owner: HWND, ui: &Ui, all: Vec<String>) -> Option<HashSet<String>> {
    let module = GetModuleHandleW(PCWSTR::null()).ok()?;
    let instance = HINSTANCE(module.0);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(app_picker_proc),
        hInstance: instance,
        lpszClassName: APP_PICKER_CLASS,
        hIcon: ui.icon,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    };
    let _ = RegisterClassW(&wc);
    let style = WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let ex = WS_EX_DLGMODALFRAME;
    let mut frame = rect(0, 0, 420, layout_y(394));
    let _ = AdjustWindowRectEx(&mut frame, style, false, ex);
    let width = frame.right - frame.left;
    let height = frame.bottom - frame.top;
    let mut r = RECT::default();
    let _ = GetWindowRect(owner, &mut r);
    let mut monitor = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let work = if GetMonitorInfoW(
        MonitorFromWindow(owner, MONITOR_DEFAULTTONEAREST),
        &mut monitor,
    )
    .as_bool()
    {
        monitor.rcWork
    } else {
        r
    };
    let x = ((r.left + r.right - width) / 2).clamp(work.left, (work.right - width).max(work.left));
    let y = ((r.top + r.bottom - height) / 2).clamp(work.top, (work.bottom - height).max(work.top));
    let hwnd = CreateWindowExW(
        ex,
        APP_PICKER_CLASS,
        w!("Hushify"),
        style,
        x,
        y,
        width,
        height,
        Some(owner),
        None,
        Some(instance),
        None,
    )
    .ok()?;
    update_window_theme(hwnd);
    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const std::ffi::c_void,
        std::mem::size_of_val(&corner) as u32,
    );
    let p = Box::new(AppPicker {
        ui,
        all,
        visible: RefCell::new(Vec::new()),
        selected: RefCell::new(HashSet::new()),
        accepted: Cell::new(false),
    });
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&*p as *const AppPicker<'_>) as isize);
    let l = ui.lang.get();
    let t = &ui.theme;
    label(hwnd, HEADER, 22, 10, 377, 38, t.title);
    put(hwnd, HEADER, l.text("Choose apps", "Выбор приложений"));
    edit(hwnd, APP_SEARCH, "", 36, 72, 349, 24, t.font);
    if let Some(h) = item(hwnd, APP_SEARCH) {
        let hint = wide(l.text("Search .exe", "Поиск .exe"));
        SendMessageW(
            h,
            EM_SETCUEBANNER,
            Some(WPARAM(1)),
            Some(LPARAM(hint.as_ptr() as isize)),
        );
    }
    child(
        hwnd,
        w!("LISTBOX"),
        "",
        WS_TABSTOP
            | WS_VSCROLL
            | WINDOW_STYLE((LBS_NOTIFY | LBS_MULTIPLESEL | LBS_NOINTEGRALHEIGHT) as u32),
        APP_LIST,
        36,
        113,
        349,
        197,
        t.font,
    );
    label(hwnd, APP_EMPTY, 44, 124, 310, 25, t.small);
    put(
        hwnd,
        APP_EMPTY,
        l.text("No matching apps", "Нет подходящих приложений"),
    );
    label(hwnd, APP_HINT, 35, 319, 350, 19, t.small);
    put(
        hwnd,
        APP_HINT,
        l.text(
            "Click to select multiple apps.",
            "Нажмите, чтобы выбрать несколько приложений.",
        ),
    );
    button(hwnd, ACCEPT_NOTICE, 27, 343, 178, 32, t.font);
    button(hwnd, DISMISS_NOTICE, 213, 343, 178, 32, t.font);
    put(
        hwnd,
        ACCEPT_NOTICE,
        l.text("Add selected", "Добавить выбранные"),
    );
    put(hwnd, DISMISS_NOTICE, l.text("Cancel", "Отмена"));
    fill_picker(hwnd, &p);
    let previous = ui.question_open.replace(true);
    let _ = EnableWindow(owner, false);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetForegroundWindow(hwnd);
    if let Some(h) = item(hwnd, APP_SEARCH) {
        let _ = SetFocus(Some(h));
    }
    let mut msg = MSG::default();
    while IsWindow(Some(hwnd)).as_bool() {
        let value = GetMessageW(&mut msg, None, 0, 0).0;
        if value <= 0 {
            if value == 0 {
                PostQuitMessage(msg.wParam.0 as i32);
            }
            break;
        }
        if msg.message == WM_KEYDOWN && (msg.hwnd == hwnd || IsChild(hwnd, msg.hwnd).as_bool()) {
            if msg.wParam.0 as u16 == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
                continue;
            }
            if msg.wParam.0 as u16 == VK_RETURN.0 {
                if GetDlgCtrlID(GetFocus()) != DISMISS_NOTICE {
                    save_picker_selection(hwnd, &p);
                    p.accepted.set(true);
                }
                let _ = DestroyWindow(hwnd);
                continue;
            }
        }
        if !IsDialogMessageW(hwnd, &msg).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if IsWindow(Some(hwnd)).as_bool() {
        let _ = DestroyWindow(hwnd);
    }
    if IsWindow(Some(owner)).as_bool() {
        let _ = EnableWindow(owner, true);
        let _ = SetForegroundWindow(owner);
    }
    ui.question_open.set(previous);
    if p.accepted.get() {
        Some(p.selected.borrow().clone())
    } else {
        None
    }
}
unsafe fn pick_filter(hwnd: HWND, ui: &Ui, filter: i32) {
    match running_apps() {
        Ok(apps) => {
            if let Some(chosen) = choose_apps(hwnd, ui, apps) {
                put(hwnd, filter, &merge_apps(&read(hwnd, filter), chosen));
            }
        }
        Err(_) => {
            let l = ui.lang.get();
            message(
                hwnd,
                l.text(
                    "Could not list running apps.",
                    "Не удалось получить список запущенных приложений.",
                ),
                MB_OK | MB_ICONWARNING,
            );
        }
    }
}
unsafe fn reset_settings(hwnd: HWND, ui: &Ui) {
    let l = ui.lang.get();
    if custom_message(hwnd,ui,l.text("Reset settings","Сброс настроек"),
        l.text("Restore default settings? Filters, startup and diagnostics will be reset. Your language and existing log files will be kept.",
            "Восстановить настройки по умолчанию? Фильтры, автозапуск и диагностика будут сброшены. Язык и существующие журналы сохранятся."),
        DialogTone::Warning,l.text("Reset","Сбросить"),Some(l.text("Cancel","Отмена"))) != Some(true) { return; }
    let cfg = Config::default();
    if cfg.save(&ui.dir.join("settings.ini")).is_err() {
        message(hwnd,l.text("Could not save settings.ini. Move Hushify to a writable folder.","Не удалось сохранить settings.ini. Переместите Hushify в папку с разрешением на запись."),MB_OK|MB_ICONERROR);
        return;
    }
    let startup_ok = set_startup(false);
    ui.autostart.set(startup_enabled());
    ui.autoplay.set(cfg.autoplay);
    ui.auto_update.set(cfg.auto_update);
    ui.diagnostics.set(cfg.diagnostics);
    ui.close_to_tray.set(cfg.close_to_tray);
    put(hwnd, SENSITIVITY, &sensitivity_text(cfg.sensitivity));
    put(hwnd, MIN_SOUND, &cfg.min_sound_ms.to_string());
    put(hwnd, QUIET, &cfg.quiet_ms.to_string());
    put(hwnd, IGNORE, "");
    put(hwnd, ONLY, "");
    {
        let mut s = ui.state.lock().unwrap();
        s.config = cfg;
        s.notice = None;
        s.revision = s.revision.wrapping_add(1);
    }
    ui.last_status.replace(String::new());
    let _ = InvalidateRect(Some(hwnd), None, true);
    if !startup_ok {
        message(
            hwnd,
            l.text(
                "Settings saved, but Windows startup could not be changed.",
                "Настройки сохранены, но изменить автозапуск Windows не удалось.",
            ),
            MB_OK | MB_ICONWARNING,
        );
    } else {
        message(
            hwnd,
            l.text(
                "Default settings restored.",
                "Настройки по умолчанию восстановлены.",
            ),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
unsafe fn invalid_input(hwnd: HWND, ui: &Ui, id: i32) {
    if !ui.advanced.replace(true) {
        layout_advanced(hwnd, ui, true);
    }
    if let Some(h) = item(hwnd, id) {
        let _ = SetFocus(Some(h));
    }
    let l = ui.lang.get();
    message(
        hwnd,
        l.text(
            "Enter a sensitivity from 0 to 100% and delays from 0 to 600000 ms.",
            "Укажите чувствительность от 0 до 100% и задержки от 0 до 600000 мс.",
        ),
        MB_OK | MB_ICONWARNING,
    );
}
unsafe fn toggle_close_to_tray(hwnd: HWND, ui: &Ui) {
    let next = !ui.close_to_tray.get();
    let mut cfg = ui.state.lock().unwrap().config.clone();
    cfg.close_to_tray = next;
    if cfg.save(&ui.dir.join("settings.ini")).is_ok() {
        ui.close_to_tray.set(next);
        if let Ok(mut s) = ui.state.lock() {
            s.config = cfg;
            s.revision = s.revision.wrapping_add(1);
        }
        redraw(hwnd, CLOSE_TO_TRAY);
    } else {
        let lang = ui.lang.get();
        message(hwnd,lang.text("Could not save settings.ini. Move Hushify to a writable folder.","Не удалось сохранить settings.ini. Переместите Hushify в папку с разрешением на запись."),MB_OK|MB_ICONERROR);
    }
}
unsafe fn toggle_diagnostics(hwnd: HWND, ui: &Ui) {
    // Opt in/out immediately; other unsaved settings remain untouched.
    let next = !ui.diagnostics.get();
    let mut cfg = ui.state.lock().unwrap().config.clone();
    cfg.diagnostics = next;
    if cfg.save(&ui.dir.join("settings.ini")).is_ok() {
        ui.diagnostics.set(next);
        if let Ok(mut s) = ui.state.lock() {
            s.config = cfg;
            s.revision = s.revision.wrapping_add(1);
        }
        redraw(hwnd, DIAGNOSTICS);
    } else {
        let lang = ui.lang.get();
        message(hwnd,lang.text("Could not save settings.ini. Move Hushify to a writable folder.","Не удалось сохранить settings.ini. Переместите Hushify в папку с разрешением на запись."),MB_OK|MB_ICONERROR);
    }
}
unsafe fn open_log(hwnd: HWND, ui: &Ui) {
    let path = ui.dir.join(LOG_NAME);
    let lang = ui.lang.get();
    if !path.is_file() {
        message(
            hwnd,
            lang.text(
                "Enable diagnostic logging, reproduce the issue, then open the log.",
                "Включите журнал диагностики, воспроизведите проблему, затем откройте журнал.",
            ),
            MB_OK | MB_ICONINFORMATION,
        );
        return;
    }
    let file = wide(&path.to_string_lossy());
    let result = ShellExecuteW(
        Some(hwnd),
        w!("open"),
        PCWSTR(file.as_ptr()),
        PCWSTR::null(),
        PCWSTR::null(),
        SW_SHOWNORMAL,
    );
    if result.0 as isize <= 32 {
        message(
            hwnd,
            lang.text(
                "Could not open Hushify.log. The file is next to hushify.exe.",
                "Не удалось открыть Hushify.log. Файл находится рядом с hushify.exe.",
            ),
            MB_OK | MB_ICONWARNING,
        );
    }
}
unsafe fn apply(hwnd: HWND, ui: &Ui) {
    let lang = ui.lang.get();
    let mut cfg = ui.state.lock().unwrap().config.clone();
    cfg.autoplay = ui.autoplay.get();
    cfg.diagnostics = ui.diagnostics.get();
    cfg.close_to_tray = ui.close_to_tray.get();
    let Some(sensitivity) = parse_sensitivity(&read(hwnd, SENSITIVITY)) else {
        invalid_input(hwnd, ui, SENSITIVITY);
        return;
    };
    let Some(min_sound_ms) = parse_delay(&read(hwnd, MIN_SOUND)) else {
        invalid_input(hwnd, ui, MIN_SOUND);
        return;
    };
    let Some(quiet_ms) = parse_delay(&read(hwnd, QUIET)) else {
        invalid_input(hwnd, ui, QUIET);
        return;
    };
    cfg.sensitivity = sensitivity;
    cfg.min_sound_ms = min_sound_ms;
    cfg.quiet_ms = quiet_ms;
    cfg.ignore = names(&read(hwnd, IGNORE));
    cfg.only = names(&read(hwnd, ONLY));
    if cfg.save(&ui.dir.join("settings.ini")).is_err() {
        message(hwnd,lang.text("Could not save settings.ini. Move Hushify to a writable folder.","Не удалось сохранить settings.ini. Переместите Hushify в папку с разрешением на запись."),MB_OK|MB_ICONERROR);
        return;
    }
    put(hwnd, SENSITIVITY, &sensitivity_text(cfg.sensitivity));
    put(hwnd, MIN_SOUND, &cfg.min_sound_ms.to_string());
    put(hwnd, QUIET, &cfg.quiet_ms.to_string());
    put(hwnd, IGNORE, &list(&cfg.ignore));
    put(hwnd, ONLY, &list(&cfg.only));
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
            if s.notice.as_ref().is_some_and(|n| !cfg.allows(&n.app)) {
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
    ui.last_status.replace(String::new());
}
fn system_lang() -> Lang {
    unsafe { Lang::from_windows(GetUserDefaultUILanguage()) }
}
fn language_name(ui: &Ui, id: usize) -> Option<&'static str> {
    if id == LANG_AUTO {
        Some(ui.lang.get().text("System language", "Язык системы"))
    } else {
        LANGS
            .get(id.checked_sub(LANG_BASE)?)
            .map(|l| l.native_name())
    }
}
const LANG_ROW_COUNT: usize = LANGS.len() + 1;
const LANG_WIDTH: i32 = 224;
const LANG_MARGIN: i32 = 6;
const LANG_DIVIDER: i32 = 8;
struct LanguagePopup<'a> {
    ui: &'a Ui,
    result: Cell<Option<usize>>,
    hover_id: Cell<Option<usize>>,
    row_height: i32,
    rows: Vec<(usize, String, bool)>,
}
fn menu_id_selected(ui: &Ui) -> usize {
    if ui.automatic_lang.get() {
        LANG_AUTO
    } else {
        LANG_BASE + LANGS.iter().position(|l| *l == ui.lang.get()).unwrap_or(0)
    }
}
fn lang_row_y(index: usize, h: i32) -> i32 {
    LANG_MARGIN + index as i32 * h + if index > 0 { LANG_DIVIDER } else { 0 }
}
unsafe fn draw_language_row(p: &LanguagePopup<'_>, d: &DRAWITEMSTRUCT) {
    let ui = p.ui;
    let id = d.CtlID as usize;
    let Some((_, name, selected)) = p.rows.iter().find(|row| row.0 == id) else {
        return;
    };
    let selected = *selected;
    let dc = d.hDC;
    let r = d.rcItem;
    let hot = p.hover_id.get() == Some(id) || (d.itemState.0 & (ODS_SELECTED.0 | ODS_FOCUS.0)) != 0;
    FillRect(dc, &r, ui.theme.card());
    if hot || selected {
        round(
            dc,
            rect(r.left, r.top + 1, r.right, r.bottom - 1),
            hover(),
            if selected { green() } else { hover() },
            9,
        );
    }
    let old = SelectObject(dc, HGDIOBJ(ui.theme.font.0));
    SetBkMode(dc, TRANSPARENT);
    SetTextColor(dc, if selected { green() } else { fg() });
    if selected {
        let mut check = wide("✓");
        let mut tx = rect(r.left + 6, r.top, r.left + 29, r.bottom);
        DrawTextW(
            dc,
            &mut check,
            &mut tx,
            DT_SINGLELINE | DT_VCENTER | DT_CENTER | DT_NOPREFIX,
        );
    }
    let mut name = wide(name);
    let mut tx = rect(r.left + 32, r.top, r.right - 8, r.bottom);
    DrawTextW(
        dc,
        &mut name,
        &mut tx,
        DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
    SelectObject(dc, old);
}
unsafe extern "system" fn language_popup_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const LanguagePopup<'_>;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let p = &*ptr;
    let ui = p.ui;
    match msg {
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            FillRect(dc, &client, ui.theme.card());
            round(dc, client, card(), border(), 14);
            let y = LANG_MARGIN + p.row_height + LANG_DIVIDER / 2;
            let separator = CreateSolidBrush(border());
            FillRect(dc, &rect(12, y, client.right - 12, y + 1), separator);
            let _ = DeleteObject(HGDIOBJ(separator.0));
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_DRAWITEM => {
            if lp.0 != 0 {
                draw_language_row(p, &*(lp.0 as *const DRAWITEMSTRUCT));
            }
            LRESULT(1)
        }
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as usize;
            if p.rows.iter().any(|row| row.0 == id) {
                p.result.set(Some(id));
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            // Poll only while the menu is open; avoids stale hover when the pointer leaves a row.
            let mut point = POINT::default();
            let hovered = if GetCursorPos(&mut point).is_ok() {
                let child = WindowFromPoint(point);
                let id = GetDlgCtrlID(child) as usize;
                if IsChild(hwnd, child).as_bool() && p.rows.iter().any(|row| row.0 == id) {
                    Some(id)
                } else {
                    None
                }
            } else {
                None
            };
            let before = p.hover_id.replace(hovered);
            if before != hovered {
                if let Some(id) = before {
                    redraw(hwnd, id as i32);
                }
                if let Some(id) = hovered {
                    redraw(hwnd, id as i32);
                }
            }
            LRESULT(0)
        }
        WM_ACTIVATE if (wp.0 & 0xffff) == 0 => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_CLOSE | WM_CANCELMODE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(Some(hwnd), 1);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
unsafe fn choose_popup(
    owner: HWND,
    ui: &Ui,
    anchor_id: i32,
    rows: Vec<(usize, String, bool)>,
    preferred_width: i32,
) -> Option<usize> {
    let first_id = rows.first()?.0;
    let last_id = rows.last()?.0;
    let focus = rows.iter().find(|r| r.2).map(|r| r.0).unwrap_or(first_id);
    let count = rows.len();
    let module = GetModuleHandleW(PCWSTR::null()).ok()?;
    let instance = HINSTANCE(module.0);
    let cls = WNDCLASSW {
        style: CS_DROPSHADOW,
        lpfnWndProc: Some(language_popup_proc),
        hInstance: instance,
        lpszClassName: LANGUAGE_POPUP_CLASS,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    };
    let _ = RegisterClassW(&cls);
    let mut anchor = RECT::default();
    let control = item(owner, anchor_id)?;
    let _ = GetWindowRect(control, &mut anchor);
    let mut monitor = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let work = if GetMonitorInfoW(
        MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST),
        &mut monitor,
    )
    .as_bool()
    {
        monitor.rcWork
    } else {
        rect(
            anchor.right - 400,
            anchor.top - 500,
            anchor.right + 400,
            anchor.bottom + 500,
        )
    };
    let width = preferred_width.min((work.right - work.left).max(1));
    let row_height =
        ((work.bottom - work.top - 2 * LANG_MARGIN - LANG_DIVIDER) / count as i32).clamp(16, 26);
    let height = LANG_MARGIN * 2 + count as i32 * row_height + LANG_DIVIDER;
    let x = (anchor.right - width).clamp(work.left, (work.right - width).max(work.left));
    let below = anchor.bottom + 3;
    let above = anchor.top - height - 3;
    let y = if below + height <= work.bottom {
        below
    } else if above >= work.top {
        above
    } else {
        below.clamp(work.top, (work.bottom - height).max(work.top))
    };
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        LANGUAGE_POPUP_CLASS,
        PCWSTR::null(),
        WS_POPUP | WS_CLIPCHILDREN,
        x,
        y,
        width,
        height,
        Some(owner),
        None,
        Some(instance),
        None,
    )
    .ok()?;
    let popup = Box::new(LanguagePopup {
        ui,
        result: Cell::new(None),
        hover_id: Cell::new(None),
        row_height,
        rows,
    });
    SetWindowLongPtrW(
        hwnd,
        GWLP_USERDATA,
        (&*popup as *const LanguagePopup<'_>) as isize,
    );
    // The popup is a real borderless window with a rounded region, not a system menu.
    let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, 14, 14);
    if !region.0.is_null() && SetWindowRgn(hwnd, Some(region), true) == 0 {
        let _ = DeleteObject(HGDIOBJ(region.0));
    }
    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const std::ffi::c_void,
        std::mem::size_of_val(&corner) as u32,
    );
    // Real native button controls expose names and focus to accessibility tools.
    for (index, (id, name, _)) in popup.rows.iter().enumerate() {
        let id = *id;
        let name = wide(name);
        if let Ok(row) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("BUTTON"),
            PCWSTR(name.as_ptr()),
            WS_VISIBLE | WS_CHILD | WS_TABSTOP | WINDOW_STYLE(BS_OWNERDRAW as u32),
            LANG_MARGIN,
            lang_row_y(index, row_height),
            width - 2 * LANG_MARGIN,
            row_height,
            Some(hwnd),
            Some(HMENU(id as *mut _)),
            Some(instance),
            None,
        ) {
            SendMessageW(
                row,
                WM_SETFONT,
                Some(WPARAM(ui.theme.font.0 as usize)),
                Some(LPARAM(1)),
            );
        } else {
            let _ = DestroyWindow(hwnd);
            return None;
        }
    }
    let _ = ShowWindow(hwnd, SW_SHOW);
    if !IsWindow(Some(hwnd)).as_bool() {
        return None;
    }
    let _ = SetForegroundWindow(hwnd);
    if let Some(row) = item(hwnd, focus as i32) {
        let _ = SetFocus(Some(row));
    }
    SetTimer(Some(hwnd), 1, 60, None);
    let mut msg = MSG::default();
    let mut focus_id = focus;
    while IsWindow(Some(hwnd)).as_bool() {
        let status = GetMessageW(&mut msg, None, 0, 0).0;
        if status <= 0 {
            if status == 0 {
                PostQuitMessage(msg.wParam.0 as i32);
            }
            break;
        }
        if msg.message == WM_KEYDOWN && (msg.hwnd == hwnd || IsChild(hwnd, msg.hwnd).as_bool()) {
            let key = msg.wParam.0 as u16;
            let current = GetDlgCtrlID(GetFocus()) as usize;
            if (first_id..=last_id).contains(&current) {
                focus_id = current;
            }
            if key == VK_ESCAPE.0 {
                let _ = DestroyWindow(hwnd);
                continue;
            }
            if key == VK_RETURN.0 || key == VK_SPACE.0 {
                popup.result.set(Some(focus_id));
                let _ = DestroyWindow(hwnd);
                continue;
            }
            if key == VK_DOWN.0
                || key == VK_TAB.0
                || key == VK_UP.0
                || key == VK_HOME.0
                || key == VK_END.0
            {
                focus_id = if key == VK_HOME.0 {
                    first_id
                } else if key == VK_END.0 {
                    last_id
                } else if key == VK_UP.0 {
                    if focus_id == first_id {
                        last_id
                    } else {
                        focus_id - 1
                    }
                } else {
                    if focus_id == last_id {
                        first_id
                    } else {
                        focus_id + 1
                    }
                };
                if let Some(row) = item(hwnd, focus_id as i32) {
                    let _ = SetFocus(Some(row));
                }
                continue;
            }
        }
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    if IsWindow(Some(hwnd)).as_bool() {
        let _ = DestroyWindow(hwnd);
    }
    // Do not steal focus back if the user clicked another application.
    if popup.result.get().is_some() && IsWindow(Some(owner)).as_bool() {
        let _ = SetForegroundWindow(owner);
        let _ = SetFocus(Some(control));
    }
    popup.result.get()
}
unsafe fn choose_language(owner: HWND, ui: &Ui) -> Option<(Lang, bool)> {
    let rows = (0..LANG_ROW_COUNT)
        .map(|i| {
            let id = LANG_AUTO + i;
            (
                id,
                language_name(ui, id).unwrap_or("").to_string(),
                id == menu_id_selected(ui),
            )
        })
        .collect();
    match choose_popup(owner, ui, LANG_PICK, rows, LANG_WIDTH)? {
        LANG_AUTO => Some((system_lang(), true)),
        id => LANGS
            .get(id.checked_sub(LANG_BASE)?)
            .copied()
            .map(|l| (l, false)),
    }
}
unsafe fn change_lang(hwnd: HWND, ui: &Ui, lang: Lang, automatic: bool) {
    if ui.lang.get() != lang || ui.automatic_lang.get() != automatic {
        ui.lang.set(lang);
        ui.automatic_lang.set(automatic);
        if std::fs::write(
            ui.dir.join("ui-language.txt"),
            if automatic { "system" } else { lang.code() },
        )
        .is_err()
        {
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
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            update_window_theme(hwnd);
            install_tooltips(hwnd, ui);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint(hwnd, ui);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT => {
            let dc = HDC(wp.0 as *mut _);
            let h = HWND(lp.0 as *mut _);
            let id = GetDlgCtrlID(h);
            let is_field = msg == WM_CTLCOLOREDIT;
            let root = matches!(id, HEADER | TAG | VERSION);
            let (bk, brush) = if is_field {
                (field(), ui.theme.field())
            } else if root {
                (bg(), ui.theme.bg())
            } else {
                (card(), ui.theme.card())
            };
            let fg = if id == STATUS && ui.last_notice.get().is_some() {
                amber()
            } else if matches!(
                id,
                TAG | VERSION | STATUS_DETAIL | IGNORE_L | ONLY_L | AUTOPLAY_HINT
            ) {
                sub()
            } else {
                fg()
            };
            SetTextColor(dc, fg);
            SetBkColor(dc, bk);
            if !is_field {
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
        windows_audio::NOTICE_READY => {
            update_status(hwnd, ui, true);
            LRESULT(0)
        }
        WM_TIMER => {
            if WaitForSingleObject(ui.stop, 0) == WAIT_OBJECT_0 {
                let _ = DestroyWindow(hwnd);
            } else {
                update_status(hwnd, ui, false);
                poll_update(hwnd, ui);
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
            } else if e == NIN_BALLOONUSERCLICK {
                show(hwnd);
                manual_update(hwnd, ui);
            } else if e == WM_RBUTTONUP {
                tray_menu(hwnd, ui);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as i32;
            match id {
                APPLY => apply(hwnd, ui),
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
                UPDATES => update_menu(hwnd, ui),
                LANG_PICK => {
                    if let Some((l, auto)) = choose_language(hwnd, ui) {
                        change_lang(hwnd, ui, l, auto);
                    }
                }
                CLOSE_TO_TRAY => toggle_close_to_tray(hwnd, ui),
                DIAGNOSTICS => toggle_diagnostics(hwnd, ui),
                OPEN_LOG => open_log(hwnd, ui),
                PICK_IGNORE => pick_filter(hwnd, ui, IGNORE),
                PICK_ONLY => pick_filter(hwnd, ui, ONLY),
                RESET => reset_settings(hwnd, ui),
                ADVANCED => {
                    ui.advanced.set(!ui.advanced.get());
                    layout_advanced(hwnd, ui, true);
                }
                SENSITIVITY | MIN_SOUND | QUIET => {
                    if ((wp.0 >> 16) & 0xffff) as u32 == EN_CHANGE as u32 {
                        let _ = InvalidateRect(Some(hwnd), None, false);
                    }
                }
                AUTOSTART => {
                    ui.autostart.set(!ui.autostart.get());
                    redraw(hwnd, id);
                }
                AUTOPLAY => {
                    ui.autoplay.set(!ui.autoplay.get());
                    redraw(hwnd, id);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if ui.close_to_tray.get() {
                let _ = ShowWindow(hwnd, if ui.tray.get() { SW_HIDE } else { SW_MINIMIZE });
            } else {
                let _ = SetEvent(ui.stop);
                let _ = DestroyWindow(hwnd);
            }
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
            if let Some(path) = ui.updates.borrow_mut().staged.take() {
                let _ = std::fs::remove_file(path);
            }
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
        let saved = std::fs::read_to_string(dir.join("ui-language.txt")).ok();
        let automatic_lang = saved
            .as_ref()
            .is_none_or(|s| s.trim().eq_ignore_ascii_case("system"));
        let lang = if automatic_lang {
            system_lang()
        } else {
            Lang::from_code(saved.as_deref().unwrap_or("en"))
        };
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
        let mut frame = rect(0, 0, 470, layout_y(COMPACT_HEIGHT));
        let _ = AdjustWindowRectEx(&mut frame, style, false, WINDOW_EX_STYLE(0));
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            w!("Hushify"),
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
        LIGHT.set(system_light());
        let dark = i32::from(!light());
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
            question_open: Cell::new(false),
            lang: Cell::new(lang),
            automatic_lang: Cell::new(automatic_lang),
            close_to_tray: Cell::new(config.close_to_tray),
            advanced: Cell::new(false),
            autostart: Cell::new(startup_enabled()),
            autoplay: Cell::new(config.autoplay),
            diagnostics: Cell::new(config.diagnostics),
            auto_update: Cell::new(config.auto_update),
            updates: RefCell::new(UpdateState::default()),
            theme: Theme::new(),
            tooltip: RefCell::new(None),
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *ui as *mut Ui) as isize);
        build(hwnd, &ui, &config);
        add_tray(hwnd, &ui);
        SetTimer(Some(hwnd), TIMER, 250, None);
        update::cleanup(&std::env::args_os().collect::<Vec<_>>());
        begin_check(hwnd, &ui, false);
        if !args.iter().any(|a| a == "--background") || !ui.tray.get() {
            show(hwnd);
        }
        let worker = std::thread::spawn({
            let stopped = stopped.clone();
            let notify_hwnd = hwnd.0 as usize;
            move || windows_audio::worker(state, stopped, dir, notify_hwnd)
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
    SendMessageW(
        tip,
        TTM_SETTIPBKCOLOR,
        Some(WPARAM(card().0 as usize)),
        None,
    );
    SendMessageW(
        tip,
        TTM_SETTIPTEXTCOLOR,
        Some(WPARAM(fg().0 as usize)),
        None,
    );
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
        (&[CLOSE_TO_TRAY],"When enabled, X hides the window but keeps Hushify running. When disabled, X exits.","Если включено, крестик скрывает окно, но Hushify продолжает работать. Если выключено, крестик завершает программу."),
        (&[ADVANCED],"Show or hide detection timing and application filters.","Показать или скрыть параметры обнаружения и фильтры приложений."),
        (&[PICK_IGNORE,PICK_ONLY],"Choose from running apps.","Выбрать из запущенных приложений."),
        (&[SENSITIVITY,SENSITIVITY_L],"Minimum audio peak in percent. Smaller values detect quieter sound. Default: 0%.","Минимальный пик звука в процентах. Чем меньше, тем тише звук, на который реагирует программа. По умолчанию: 0%."),
        (&[MIN_SOUND,MIN_SOUND_L],"How long competing audio must be present before pausing Spotify. Default: 0 ms.","Сколько времени должен звучать другой источник перед паузой Spotify. По умолчанию: 0 мс."),
        (&[QUIET,QUIET_L],"How long it must be quiet before resuming the owned Spotify pause. Default: 0 ms.","Сколько должна длиться тишина перед возобновлением Spotify. По умолчанию: 0 мс."),
        (&[DIAGNOSTICS],"Enable detailed local diagnostics with a 20 ms target polling interval. Review the log before sharing it.","Включает локальную подробную диагностику с целевым опросом 20 мс. Проверьте журнал перед отправкой."),
        (&[OPEN_LOG],"Open Hushify.log to review it or attach it to a GitHub issue.","Открывает Hushify.log для просмотра или прикрепления к Issue на GitHub."),
        (&[AUTOSTART],"Starts Hushify hidden when Windows starts.","Запускает Hushify в трее при входе в Windows."),
        (&[AUTOPLAY,AUTOPLAY_HINT],"Waits for Spotify to start, even later, and plays music once it is ready.","Дожидается запуска Spotify, даже позднего, и включает музыку, когда плеер готов."),
        (&[IGNORE,IGNORE_L],"These apps never interrupt Spotify. Separate executable names with commas.","Эти приложения не прерывают Spotify. Разделяйте имена EXE запятыми."),
        (&[ONLY,ONLY_L],"Only listed executables can interrupt Spotify. Empty allows all except exclusions.","Spotify прерывают только перечисленные EXE. Пустое поле разрешает все приложения, кроме исключений."),
        (&[ACCEPT_NOTICE],"Add this app to your editable exclusion list.","Добавить приложение в редактируемый список исключений."),
        (&[DISMISS_NOTICE],"Leave the app allowed; no repeat question for five minutes.","Оставить приложение разрешённым; не повторять вопрос пять минут."),
        (&[APPLY],"Saves settings. Autoplay runs on next launch.","Сохраняет настройки. Автовоспроизведение при следующем запуске."),
        (&[HIDE],"Hides the window; monitoring continues.","Скрывает окно; мониторинг продолжается."),
        (&[EXIT],"Stops Hushify and releases its own Spotify pause.","Завершает Hushify и снимает только собственную паузу Spotify."),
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
// 4x supersampling of the tiny switch only (under 4 KB of pixels).
// No graphics engine, GPU resources or new DLL; the background is painted opaque.
unsafe fn smooth_switch(dc: HDC, left: i32, top: i32, on: bool, focus: bool) {
    const W: usize = 43;
    const H: usize = 22;
    const N: usize = 4;
    let mut pixels = [0u32; W * H];
    let track = if on { green() } else { field() };
    let outline = if on || focus {
        green()
    } else {
        rgb(135, 143, 139)
    };
    let knob = if on { deep() } else { sub() };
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
                        card()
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
// A single foreground modal question per suggested app. Do not select Yes by default.
fn notice_summary(lang: Lang, n: &Notice) -> String {
    lang.text("{count} pauses in {time} s.", "{count} паузы за {time} с.")
        .replace("{count}", &n.cycles.to_string())
        .replace("{time}", &format!("{:.1}", n.elapsed_ms as f64 / 1000.0))
}
unsafe fn present_question(hwnd: HWND, ui: &Ui, n: &Notice) {
    if ui.question_open.replace(true) {
        return;
    }
    let lang = ui.lang.get();
    let _ = ShowWindow(hwnd, SW_RESTORE);
    let flash = FLASHWINFO {
        cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
        hwnd,
        dwFlags: FLASHW_ALL,
        uCount: 8,
        dwTimeout: 0,
    };
    let _ = FlashWindowEx(&flash);
    let _ = SetWindowPos(
        hwnd,
        Some(HWND_TOPMOST),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
    );
    let _ = SetForegroundWindow(hwnd);
    let answer = custom_prompt(hwnd, ui, n).unwrap_or_else(|| {
        let title = wide(lang.text("Frequent pauses", "Частые паузы"));
        let body = wide(&format!(
            "{}\n\n{}\n{}\n\n{}",
            n.app,
            notice_summary(lang, n),
            lang.text(
                "Temporarily ignored until you decide.",
                "Временно игнорируется до вашего ответа."
            ),
            lang.text(
                "Add this application to the exclusion list?",
                "Добавить приложение в исключения?"
            )
        ));
        let result = MessageBoxW(
            Some(hwnd),
            PCWSTR(body.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | MB_TOPMOST | MB_SETFOREGROUND,
        );
        result == IDYES
    });
    ui.question_open.set(false);
    if !IsWindow(Some(hwnd)).as_bool() || WaitForSingleObject(ui.stop, 0) == WAIT_OBJECT_0 {
        return;
    }
    let _ = FlashWindowEx(&FLASHWINFO {
        cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
        hwnd,
        dwFlags: FLASHW_STOP,
        uCount: 0,
        dwTimeout: 0,
    });
    let _ = SetWindowPos(
        hwnd,
        Some(HWND_NOTOPMOST),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
    );
    handle_notice(hwnd, ui, answer);
}

unsafe fn update_status(hwnd: HWND, ui: &Ui, force: bool) {
    let (status, pending) = {
        let Ok(s) = ui.state.lock() else { return };
        (s.status.clone(), s.notice.clone())
    };
    let id = pending.as_ref().map(|n| n.id);
    let visible = IsWindowVisible(hwnd).as_bool();
    let new_question = if id.is_some() && ui.notified.get() != id && !ui.question_open.get() {
        ui.notified.set(id);
        pending.clone()
    } else {
        None
    };
    let changed = ui.last_notice.get() != id;
    if force || changed || (visible && status != *ui.last_status.borrow()) {
        ui.last_notice.set(id);
        let lang = ui.lang.get();
        if force || changed {
            for (id, y, h) in [(STATUS, 77, 24), (STATUS_DETAIL, 102, 19)] {
                if let Some(c) = item(hwnd, id) {
                    let _ = SetWindowPos(
                        c,
                        None,
                        38,
                        layout_y(y),
                        if pending.is_some() { 228 } else { 414 },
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
            let area = layout_rect(16, 66, 454, 127);
            let _ = InvalidateRect(Some(hwnd), Some(&area), false);
        }
        if let Some(n) = &pending {
            put(
                hwnd,
                STATUS,
                &format!(
                    "{}: {}",
                    lang.text("Frequent pauses", "Частые паузы"),
                    n.app
                ),
            );
            put(
                hwnd,
                STATUS_DETAIL,
                &format!(
                    "{} {}",
                    notice_summary(lang, n),
                    lang.text("Exclude?", "Исключить?")
                ),
            );
        } else {
            let (a, b) = local_status(lang, &status);
            put(hwnd, STATUS, &a);
            put(hwnd, STATUS_DETAIL, &b);
        }
        ui.last_status.replace(status);
    }
    if let Some(n) = new_question {
        present_question(hwnd, ui, &n);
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

struct Prompt {
    owner: HWND,
    ui: *const Ui,
    notice: Notice,
    answer: Cell<Option<bool>>,
    alive: Cell<bool>,
}
unsafe fn translate_prompt(hwnd: HWND, p: &Prompt) {
    let ui = &*p.ui;
    let l = ui.lang.get();
    put(hwnd, HEADER, "Hushify");
    put(
        hwnd,
        LANG_PICK,
        &format!("{} ▾", l.code().to_ascii_uppercase()),
    );
    put(
        hwnd,
        PROMPT_TITLE,
        l.text("Frequent pauses", "Частые прерывания"),
    );
    put(hwnd, PROMPT_APP, &p.notice.app);
    put(hwnd, PROMPT_COUNT, &notice_summary(l, &p.notice));
    put(
        hwnd,
        PROMPT_QUESTION,
        &format!(
            "{}\n{}\n{}",
            l.text(
                "Temporarily ignored until you decide.",
                "Временно игнорируется до вашего ответа."
            ),
            l.text(
                "Add this application to the exclusion list?",
                "Добавить приложение в исключения?"
            ),
            l.text(
                "You can remove it later in settings.",
                "Позже его можно удалить в настройках."
            )
        ),
    );
    put(hwnd, ACCEPT_NOTICE, l.text("Exclude", "Исключить"));
    put(hwnd, DISMISS_NOTICE, l.text("Not now", "Не сейчас"));
    let _ = InvalidateRect(Some(hwnd), None, true);
}
unsafe extern "system" fn prompt_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Prompt;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    let p = &*ptr;
    let ui = &*p.ui;
    match msg {
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            update_window_theme(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            FillRect(dc, &client, ui.theme.bg());
            round(dc, layout_rect(16, 60, 414, 301), card(), border(), 12);
            smooth_pill(dc, layout_rect(23, 72, 30, 96), amber(), card());
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => {
            let dc = HDC(wp.0 as *mut _);
            let h = HWND(lp.0 as *mut _);
            let id = GetDlgCtrlID(h);
            let root = id == HEADER;
            SetTextColor(
                dc,
                if id == PROMPT_TITLE {
                    amber()
                } else if id == PROMPT_COUNT {
                    sub()
                } else {
                    fg()
                },
            );
            SetBkColor(dc, if root { bg() } else { card() });
            SetBkMode(dc, TRANSPARENT);
            LRESULT(if root {
                ui.theme.bg().0
            } else {
                ui.theme.card().0
            } as isize)
        }
        WM_DRAWITEM => {
            if lp.0 != 0 {
                draw_button(ui, &*(lp.0 as *const DRAWITEMSTRUCT));
            }
            LRESULT(1)
        }
        WM_COMMAND => {
            match (wp.0 & 0xffff) as i32 {
                LANG_PICK => {
                    if let Some((l, auto)) = choose_language(hwnd, ui) {
                        change_lang(p.owner, ui, l, auto);
                        translate_prompt(hwnd, p);
                    }
                }
                ACCEPT_NOTICE => {
                    p.answer.set(Some(true));
                    let _ = DestroyWindow(hwnd);
                }
                DISMISS_NOTICE | 2 => {
                    p.answer.set(Some(false));
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            p.answer.set(Some(false));
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            p.alive.set(false);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
unsafe fn custom_prompt(owner: HWND, ui: &Ui, notice: &Notice) -> Option<bool> {
    let module = GetModuleHandleW(PCWSTR::null()).ok()?;
    let hinst = HINSTANCE(module.0);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(prompt_proc),
        hInstance: hinst,
        lpszClassName: PROMPT_CLASS,
        hIcon: ui.icon,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    };
    let _ = RegisterClassW(&wc);
    let style = WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
    let ex = WS_EX_TOPMOST | WS_EX_DLGMODALFRAME;
    let mut frame = rect(0, 0, 430, layout_y(310));
    let _ = AdjustWindowRectEx(&mut frame, style, false, ex);
    let width = frame.right - frame.left;
    let height = frame.bottom - frame.top;
    let mut r = RECT::default();
    let _ = GetWindowRect(owner, &mut r);
    let x = (r.left + r.right - width) / 2;
    let y = (r.top + r.bottom - height) / 2;
    let hwnd = CreateWindowExW(
        ex,
        PROMPT_CLASS,
        w!("Hushify"),
        style,
        x,
        y,
        width,
        height,
        Some(owner),
        None,
        Some(hinst),
        None,
    )
    .ok()?;
    LIGHT.set(system_light());
    let dark = i32::from(!light());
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
    let mut prompt = Box::new(Prompt {
        owner,
        ui: ui as *const Ui,
        notice: notice.clone(),
        answer: Cell::new(None),
        alive: Cell::new(true),
    });
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *prompt as *mut Prompt) as isize);
    let t = &ui.theme;
    label(hwnd, HEADER, 22, 10, 270, 38, t.title);
    button(hwnd, LANG_PICK, 312, 17, 94, 30, t.font);
    label(hwnd, PROMPT_TITLE, 38, 70, 363, 24, t.section);
    label(hwnd, PROMPT_APP, 27, 100, 375, 23, t.section);
    label(hwnd, PROMPT_COUNT, 27, 126, 375, 21, t.small);
    label(hwnd, PROMPT_QUESTION, 27, 151, 375, 96, t.font);
    button(hwnd, ACCEPT_NOTICE, 27, 259, 182, 34, t.font);
    button(hwnd, DISMISS_NOTICE, 220, 259, 182, 34, t.font);
    translate_prompt(hwnd, &prompt);
    let _ = EnableWindow(owner, false);
    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = SetWindowPos(
        hwnd,
        Some(HWND_TOPMOST),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
    );
    let _ = SetForegroundWindow(hwnd);
    if let Some(h) = item(hwnd, DISMISS_NOTICE) {
        let _ = SetFocus(Some(h));
    }
    let mut msg = MSG::default();
    while prompt.alive.get() && IsWindow(Some(hwnd)).as_bool() {
        let result = GetMessageW(&mut msg, None, 0, 0).0;
        if result <= 0 {
            if result == 0 {
                PostQuitMessage(msg.wParam.0 as i32);
            }
            break;
        }
        if !IsDialogMessageW(hwnd, &msg).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if IsWindow(Some(hwnd)).as_bool() {
        let _ = DestroyWindow(hwnd);
    }
    if IsWindow(Some(owner)).as_bool() {
        let _ = EnableWindow(owner, true);
    }
    Some(prompt.answer.get().unwrap_or(false))
}
