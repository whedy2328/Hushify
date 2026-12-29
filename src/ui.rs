use crate::config::{list, names, Config};
use crate::i18n::{local_status, Lang, LANGS};
use crate::repeat_guard::Notice;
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
use windows::Win32::Globalization::GetUserDefaultUILanguage;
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
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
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
const IGNORE: i32 = 109;
const ONLY: i32 = 110;
const SYS: i32 = 111;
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
const PROMPT_CLASS: PCWSTR = w!("HushifyPromptWindow");
const PROMPT_TITLE: i32 = 301;
const PROMPT_APP: i32 = 302;
const PROMPT_COUNT: i32 = 303;
const PROMPT_QUESTION: i32 = 304;
const AUTOPLAY: i32 = 121;
const STATUS_DETAIL: i32 = 122;
const HEADER: i32 = 130;
const TAG: i32 = 131;
const GENERAL: i32 = 132;
const FILTERS: i32 = 136;
const IGNORE_L: i32 = 143;
const ONLY_L: i32 = 144;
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
    last_notice: Cell<Option<u64>>,
    notified: Cell<Option<u64>>,
    question_open: Cell<bool>,
    lang: Cell<Lang>,
    automatic_lang: Cell<bool>,
    enabled: Cell<bool>,
    autostart: Cell<bool>,
    autoplay: Cell<bool>,
    system: Cell<bool>,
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
        (ENABLE, "Automatic pause", "Автоматическая пауза"),
        (AUTOSTART, "Start with Windows", "Запуск вместе с Windows"),
        (
            AUTOPLAY,
            "Play Spotify on next launch",
            "Запуск музыки при старте",
        ),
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
    update_status(hwnd, ui, true);
    let _ = InvalidateRect(Some(hwnd), None, true);
}
unsafe fn build(hwnd: HWND, ui: &Ui, c: &Config) {
    let t = &ui.theme;
    label(hwnd, HEADER, 22, 10, 290, 38, t.title);
    label(hwnd, TAG, 24, 46, 305, 19, t.small);
    button(hwnd, LANG_PICK, 348, 24, 104, 30, t.font);
    label(hwnd, STATUS, 38, 77, 414, 24, t.section);
    label(hwnd, STATUS_DETAIL, 38, 102, 414, 19, t.small);
    button(hwnd, ACCEPT_NOTICE, 271, 79, 86, 36, t.font);
    button(hwnd, DISMISS_NOTICE, 363, 79, 90, 36, t.font);
    label(hwnd, GENERAL, 27, 141, 416, 22, t.section);
    button(hwnd, ENABLE, 27, 166, 416, 34, t.font);
    button(hwnd, AUTOSTART, 27, 200, 416, 34, t.font);
    button(hwnd, AUTOPLAY, 27, 234, 416, 34, t.font);
    label(hwnd, FILTERS, 27, 286, 416, 24, t.section);
    button(hwnd, SYS, 27, 312, 416, 33, t.font);
    label(hwnd, IGNORE_L, 27, 350, 416, 22, t.small);
    edit(hwnd, IGNORE, &list(&c.ignore), 36, 375, 400, 24, t.font);
    label(hwnd, ONLY_L, 27, 406, 416, 22, t.small);
    edit(hwnd, ONLY, &list(&c.only), 36, 431, 400, 24, t.font);
    button(hwnd, APPLY, 20, 474, 138, 39, t.font);
    button(hwnd, HIDE, 166, 474, 138, 39, t.font);
    button(hwnd, EXIT, 312, 474, 138, 39, t.font);
    translate(hwnd, ui);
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
    round(dc, layout_rect(16, 66, 454, 127), CARD, BORDER, 12);
    smooth_pill(
        dc,
        layout_rect(23, 76, 31, 117),
        if ui.last_notice.get().is_some() {
            AMBER
        } else {
            GREEN
        },
        CARD,
    );
    round(dc, layout_rect(16, 134, 454, 276), CARD, BORDER, 12);
    round(dc, layout_rect(16, 280, 454, 462), CARD, BORDER, 12);
    round(dc, layout_rect(27, 370, 443, 403), FIELD, BORDER, 7);
    round(dc, layout_rect(27, 426, 443, 459), FIELD, BORDER, 7);
    let _ = EndPaint(hwnd, &ps);
}
unsafe fn draw_button(ui: &Ui, d: &DRAWITEMSTRUCT) {
    let id = d.CtlID as i32;
    let dc = d.hDC;
    let r = d.rcItem;
    let toggled = match id {
        ENABLE => Some(ui.enabled.get()),
        AUTOSTART => Some(ui.autostart.get()),
        AUTOPLAY => Some(ui.autoplay.get()),
        SYS => Some(ui.system.get()),
        _ => None,
    };
    let selected = match id {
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
        let surrounding = if matches!(id, LANG_PICK | APPLY | HIDE | EXIT) {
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
unsafe fn message(hwnd: HWND, txt: &str, style: MESSAGEBOX_STYLE) {
    let b = wide(txt);
    let _ = MessageBoxW(Some(hwnd), PCWSTR(b.as_ptr()), w!("Hushify"), style);
}
unsafe fn apply(hwnd: HWND, ui: &Ui) {
    let lang = ui.lang.get();
    let mut cfg = ui.state.lock().unwrap().config.clone();
    cfg.enabled = ui.enabled.get();
    cfg.autoplay = ui.autoplay.get();
    cfg.ignore_system = ui.system.get();
    cfg.ignore = names(&read(hwnd, IGNORE));
    cfg.only = names(&read(hwnd, ONLY));
    if cfg.save(&ui.dir.join("settings.ini")).is_err() {
        message(hwnd,lang.text("Could not save settings.ini. Move Hushify to a writable folder.","Не удалось сохранить settings.ini. Переместите Hushify в папку с разрешением на запись."),MB_OK|MB_ICONERROR);
        return;
    }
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
    ui.last_status.replace(String::new());
}
fn system_lang() -> Lang {
    unsafe { Lang::from_windows(GetUserDefaultUILanguage()) }
}
unsafe fn choose_language(hwnd: HWND, ui: &Ui) -> Option<(Lang, bool)> {
    let menu = CreatePopupMenu().ok()?;
    let auto = wide(ui.lang.get().text("System language", "Язык системы"));
    let _ = AppendMenuW(
        menu,
        if ui.automatic_lang.get() {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        },
        LANG_AUTO,
        PCWSTR(auto.as_ptr()),
    );
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    for (i, l) in LANGS.iter().enumerate() {
        let name = wide(l.native_name());
        let flags = if !ui.automatic_lang.get() && ui.lang.get() == *l {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let _ = AppendMenuW(menu, flags, LANG_BASE + i, PCWSTR(name.as_ptr()));
    }
    let mut r = RECT::default();
    if let Some(h) = item(hwnd, LANG_PICK) {
        let _ = GetWindowRect(h, &mut r);
    }
    let _ = SetForegroundWindow(hwnd);
    let id = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        r.left,
        r.bottom,
        None,
        hwnd,
        None,
    )
    .0 as usize;
    let _ = DestroyMenu(menu);
    if id == LANG_AUTO {
        Some((system_lang(), true))
    } else if id >= LANG_BASE && id < LANG_BASE + LANGS.len() {
        Some((LANGS[id - LANG_BASE], false))
    } else {
        None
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
            let (bk, brush) = if field {
                (FIELD, ui.theme.field)
            } else if root {
                (BG, ui.theme.bg)
            } else {
                (CARD, ui.theme.card)
            };
            let fg = if id == STATUS && ui.last_notice.get().is_some() {
                AMBER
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
            if e == WM_LBUTTONUP || e == WM_LBUTTONDBLCLK {
                show(hwnd);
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
                LANG_PICK => {
                    if let Some((l, auto)) = choose_language(hwnd, ui) {
                        change_lang(hwnd, ui, l, auto);
                    }
                }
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
        let mut frame = rect(0, 0, 470, layout_y(524));
        let _ = AdjustWindowRectEx(&mut frame, style, false, WINDOW_EX_STYLE(0));
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            w!("Hushify 1.0.0"),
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
            question_open: Cell::new(false),
            lang: Cell::new(lang),
            automatic_lang: Cell::new(automatic_lang),
            enabled: Cell::new(config.enabled),
            autostart: Cell::new(startup_enabled()),
            autoplay: Cell::new(config.autoplay),
            system: Cell::new(config.ignore_system),
            theme: Theme::new(),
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
        (&[ENABLE],"Pauses Spotify while another allowed app plays audio; resumes only its own pause.","Ставит Spotify на паузу при звуке другого разрешённого приложения и продолжает только собственную паузу."),
        (&[AUTOSTART],"Starts Hushify hidden when Windows starts.","Запускает Hushify в трее при входе в Windows."),
        (&[AUTOPLAY],"Waits for the already running Spotify app and resumes its playback on Hushify launch.","При запуске Hushify дожидается уже запущенного Spotify и продолжает воспроизведение."),
        (&[SYS],"Ignores Windows system-sound sessions.","Игнорирует системные аудиосессии Windows."),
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
// A single foreground modal question per suggested app. Do not select Yes by default.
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
            "{}\n\n{}\n\n{}",
            n.app,
            lang.text(
                "Three pauses within one second.",
                "Три паузы за одну секунду."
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
                    "{} {}. {}",
                    n.cycles,
                    lang.text("pauses in 1 s", "паузы за 1 с"),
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
    put(
        hwnd,
        PROMPT_COUNT,
        l.text(
            "Three pauses within one second.",
            "Три паузы за одну секунду.",
        ),
    );
    put(
        hwnd,
        PROMPT_QUESTION,
        &format!(
            "{}\n{}",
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
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut client = RECT::default();
            let _ = GetClientRect(hwnd, &mut client);
            FillRect(dc, &client, ui.theme.bg);
            round(dc, layout_rect(16, 60, 414, 264), CARD, BORDER, 12);
            smooth_pill(dc, layout_rect(23, 72, 30, 96), AMBER, CARD);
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
                    AMBER
                } else if id == PROMPT_COUNT {
                    SUB
                } else {
                    FG
                },
            );
            SetBkColor(dc, if root { BG } else { CARD });
            SetBkMode(dc, TRANSPARENT);
            LRESULT(if root { ui.theme.bg.0 } else { ui.theme.card.0 } as isize)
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
    let mut frame = rect(0, 0, 430, layout_y(273));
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
    label(hwnd, PROMPT_QUESTION, 27, 151, 375, 60, t.font);
    button(hwnd, ACCEPT_NOTICE, 27, 222, 182, 34, t.font);
    button(hwnd, DISMISS_NOTICE, 220, 222, 182, 34, t.font);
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
