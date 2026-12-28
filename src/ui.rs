use crate::config::{list, names, Config, Mode};
use crate::windows_audio::{self, executable_dir, Shared, State};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, HANDLE,
    HINSTANCE, HWND, LPARAM, LRESULT, POINT, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Gdi::{GetStockObject, COLOR_BTNFACE, DEFAULT_GUI_FONT, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{
    CreateEventW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
};
use windows::Win32::UI::Controls::{BST_CHECKED, BST_UNCHECKED};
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
const MODE: i32 = 102;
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
const TASKBAR_TIMER: usize = 1;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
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

struct Ui {
    state: State,
    dir: PathBuf,
    stop: HANDLE,
    icon: HICON,
    tray: Cell<bool>,
    taskbar: u32,
    last_status: RefCell<String>,
}
unsafe fn control(
    hwnd: HWND,
    class: PCWSTR,
    text: &str,
    style: WINDOW_STYLE,
    id: i32,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) -> HWND {
    let txt = wide(text);
    let res = CreateWindowExW(
        WINDOW_EX_STYLE(0),
        class,
        PCWSTR(txt.as_ptr()),
        WS_CHILD | WS_VISIBLE | style,
        x,
        y,
        width,
        height,
        Some(hwnd),
        Some(HMENU(id as usize as *mut _)),
        None,
        None,
    );
    if let Ok(h) = res {
        let font = GetStockObject(DEFAULT_GUI_FONT);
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
unsafe fn label(hwnd: HWND, text: &str, x: i32, y: i32, width: i32) {
    control(
        hwnd,
        w!("STATIC"),
        text,
        WINDOW_STYLE(0),
        0,
        x,
        y,
        width,
        21,
    );
}
unsafe fn edit(hwnd: HWND, id: i32, value: &str, x: i32, y: i32, width: i32) {
    control(
        hwnd,
        w!("EDIT"),
        value,
        WS_TABSTOP | WS_BORDER | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        id,
        x,
        y,
        width,
        24,
    );
}
unsafe fn check(hwnd: HWND, id: i32, text: &str, on: bool, x: i32, y: i32, width: i32) {
    let h = control(
        hwnd,
        w!("BUTTON"),
        text,
        WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        id,
        x,
        y,
        width,
        25,
    );
    SendMessageW(
        h,
        BM_SETCHECK,
        Some(WPARAM(if on {
            BST_CHECKED.0 as usize
        } else {
            BST_UNCHECKED.0 as usize
        })),
        None,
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
unsafe fn checked(hwnd: HWND, id: i32) -> bool {
    item(hwnd, id)
        .is_some_and(|h| SendMessageW(h, BM_GETCHECK, None, None).0 == BST_CHECKED.0 as isize)
}
unsafe fn put_text(hwnd: HWND, id: i32, text: &str) {
    if let Some(h) = item(hwnd, id) {
        let b = wide(text);
        let _ = SetWindowTextW(h, PCWSTR(b.as_ptr()));
    }
}
unsafe fn build(hwnd: HWND, c: &Config) {
    label(hwnd, "HUSHIFY  /  audio priority for Spotify", 20, 14, 470);
    check(
        hwnd,
        ENABLE,
        "Enable automatic audio priority",
        c.enabled,
        20,
        45,
        300,
    );
    check(
        hwnd,
        AUTOSTART,
        "Start with Windows (in tray)",
        startup_enabled(),
        20,
        77,
        320,
    );
    label(hwnd, "Action", 20, 114, 200);
    let combo = control(
        hwnd,
        w!("COMBOBOX"),
        "",
        WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
        MODE,
        213,
        110,
        282,
        150,
    );
    for text in [
        "Fade out, then pause",
        "Fade only (duck / mute)",
        "Pause immediately",
    ] {
        let b = wide(text);
        SendMessageW(combo, CB_ADDSTRING, None, Some(LPARAM(b.as_ptr() as isize)));
    }
    let mode = match c.mode {
        Mode::FadePause => 0,
        Mode::FadeOnly => 1,
        Mode::PauseOnly => 2,
    };
    SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(mode)), None);
    for (i, (id, name, value)) in [
        (
            THRESHOLD,
            "Sensitivity: minimum peak (%)",
            (c.threshold * 100.0).to_string(),
        ),
        (
            ATTACK,
            "Minimum competing sound (ms)",
            c.attack_ms.to_string(),
        ),
        (RELEASE, "Resume after quiet (ms)", c.release_ms.to_string()),
        (
            FADE_OUT,
            "Fade-out duration (ms)",
            c.fade_out_ms.to_string(),
        ),
        (FADE_IN, "Fade-in duration (ms)", c.fade_in_ms.to_string()),
        (
            PERCENT,
            "Fade-only remaining volume (%)",
            c.duck_percent.to_string(),
        ),
    ]
    .iter()
    .enumerate()
    {
        let y = 154 + i as i32 * 30;
        label(hwnd, name, 20, y + 3, 315);
        edit(hwnd, *id, value, 343, y, 152);
    }
    check(
        hwnd,
        SYS,
        "Ignore Windows system sounds",
        c.ignore_system,
        20,
        338,
        320,
    );
    label(
        hwnd,
        "Ignore apps (comma-separated .exe names):",
        20,
        372,
        475,
    );
    edit(hwnd, IGNORE, &list(&c.ignore), 20, 394, 475);
    label(
        hwnd,
        "Only these apps (empty = all allowed apps):",
        20,
        428,
        475,
    );
    edit(hwnd, ONLY, &list(&c.only), 20, 450, 475);
    control(
        hwnd,
        w!("STATIC"),
        "Starting audio monitor...",
        WINDOW_STYLE(0),
        STATUS,
        20,
        488,
        475,
        42,
    );
    control(
        hwnd,
        w!("BUTTON"),
        "Apply",
        WS_TABSTOP | WINDOW_STYLE(BS_DEFPUSHBUTTON as u32),
        APPLY,
        20,
        540,
        125,
        34,
    );
    control(
        hwnd,
        w!("BUTTON"),
        "Hide to tray",
        WS_TABSTOP,
        HIDE,
        190,
        540,
        138,
        34,
    );
    control(
        hwnd,
        w!("BUTTON"),
        "Exit Hushify",
        WS_TABSTOP,
        EXIT,
        357,
        540,
        138,
        34,
    );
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
    let t = wide("Hushify - Spotify audio priority");
    n.szTip[..t.len()].copy_from_slice(&t);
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
unsafe fn tray_menu(hwnd: HWND) {
    if let Ok(menu) = CreatePopupMenu() {
        let _ = AppendMenuW(menu, MF_STRING, OPEN as usize, w!("Open Hushify"));
        let _ = AppendMenuW(menu, MF_STRING, EXIT as usize, w!("Exit (restore audio)"));
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(menu, TPM_RIGHTBUTTON, p.x, p.y, None, hwnd, None);
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
    }
}
unsafe fn apply(hwnd: HWND, ui: &Ui) {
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
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.1 && *v <= 100.0),
        int(&read(hwnd, ATTACK), 0, 10000),
        int(&read(hwnd, RELEASE), 100, 60000),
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
        let _=MessageBoxW(Some(hwnd),w!("Enter valid values: peak 0.1-100%, attack/fades 0-10000 ms, quiet 100-60000 ms, remaining volume 0-100%."),w!("Hushify"),MB_OK|MB_ICONWARNING);
        return;
    };
    cfg.enabled = checked(hwnd, ENABLE);
    cfg.threshold = threshold / 100.0;
    cfg.attack_ms = attack;
    cfg.release_ms = release;
    cfg.fade_out_ms = fade_out;
    cfg.fade_in_ms = fade_in;
    cfg.duck_percent = percent as u32;
    cfg.ignore_system = checked(hwnd, SYS);
    cfg.ignore = names(&read(hwnd, IGNORE));
    cfg.only = names(&read(hwnd, ONLY));
    let m = item(hwnd, MODE)
        .map(|h| SendMessageW(h, CB_GETCURSEL, None, None).0)
        .unwrap_or(0);
    cfg.mode = match m {
        1 => Mode::FadeOnly,
        2 => Mode::PauseOnly,
        _ => Mode::FadePause,
    };
    if cfg.save(&ui.dir.join("settings.ini")).is_err() {
        let _ = MessageBoxW(
            Some(hwnd),
            w!("Could not save settings.ini. Move Hushify to a writable folder."),
            w!("Hushify"),
            MB_OK | MB_ICONERROR,
        );
        return;
    }
    if !set_startup(checked(hwnd, AUTOSTART)) {
        let _ = MessageBoxW(
            Some(hwnd),
            w!("Settings saved, but Windows startup could not be changed."),
            w!("Hushify"),
            MB_OK | MB_ICONWARNING,
        );
    }
    {
        let mut s = ui.state.lock().unwrap();
        s.config = cfg;
        s.revision = s.revision.wrapping_add(1);
    }
    put_text(hwnd, STATUS, "Settings saved.");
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
                    put_text(hwnd, STATUS, &status);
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
            let event = lp.0 as u32;
            if event == WM_LBUTTONUP || event == WM_LBUTTONDBLCLK {
                show(hwnd);
            } else if event == WM_RBUTTONUP {
                tray_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            match (wp.0 & 0xffff) as i32 {
                APPLY => apply(hwnd, ui),
                EXIT => {
                    let _ = SetEvent(ui.stop);
                    let _ = DestroyWindow(hwnd);
                }
                OPEN => show(hwnd),
                HIDE => {
                    if ui.tray.get() {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    } else {
                        let _ = ShowWindow(hwnd, SW_MINIMIZE);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if ui.tray.get() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            } else {
                let _ = ShowWindow(hwnd, SW_MINIMIZE);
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
            let _ = SetEvent(ui.stop);
            remove_tray(hwnd);
            let _ = KillTimer(Some(hwnd), TASKBAR_TIMER);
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
        let Ok(stop_event) = CreateEventW(None, true, false, EVENT) else {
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
            let _ = CloseHandle(stop_event);
            return;
        }
        let dir = executable_dir();
        let config = Config::read(&dir.join("settings.ini"));
        let state = Arc::new(Mutex::new(Shared {
            config: config.clone(),
            revision: 0,
            status: "Starting audio monitor...".into(),
        }));
        let stopped = Arc::new(AtomicBool::new(false));
        let hinst = match GetModuleHandleW(PCWSTR::null()) {
            Ok(h) => HINSTANCE(h.0),
            Err(_) => {
                let _ = CloseHandle(stop_event);
                return;
            }
        };
        let logo = icon(&dir, hinst);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst,
            lpszClassName: CLASS,
            hIcon: logo,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as isize as *mut _),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            let _ = CloseHandle(stop_event);
            return;
        }
        let hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE(0),
            CLASS,
            w!("Hushify 0.2.0"),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            537,
            634,
            None,
            None,
            Some(hinst),
            None,
        ) {
            Ok(h) => h,
            Err(_) => {
                let _ = CloseHandle(stop_event);
                return;
            }
        };
        let mut ui = Box::new(Ui {
            state: state.clone(),
            dir: dir.clone(),
            stop: stop_event,
            icon: logo,
            tray: Cell::new(false),
            taskbar: RegisterWindowMessageW(w!("TaskbarCreated")),
            last_status: RefCell::new(String::new()),
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *ui as *mut Ui) as isize);
        build(hwnd, &config);
        add_tray(hwnd, &ui);
        SetTimer(Some(hwnd), TASKBAR_TIMER, 250, None);
        if !args.iter().any(|a| a == "--background") || !ui.tray.get() {
            show(hwnd);
        }
        let worker = std::thread::spawn({
            let stopped = stopped.clone();
            move || windows_audio::worker(state, stopped, dir)
        });
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            // Native dialog-style tab navigation for the settings controls.
            if !IsDialogMessageW(hwnd, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        stopped.store(true, Ordering::Release);
        let _ = worker.join();
        let _ = CloseHandle(stop_event);
    }
}
