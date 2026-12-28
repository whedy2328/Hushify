use crate::policy::{decide, Action, Gate, Ownership};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::time::Instant;
use windows::core::{w, Interface, Result, PWSTR};
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    eRender, AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED,
};
use windows::Win32::System::Threading::{
    CreateEventW, OpenEventW, OpenProcess, QueryFullProcessImageNameW, SetEvent,
    WaitForSingleObject, EVENT_MODIFY_STATE, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
struct Com;
impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

struct Config {
    threshold: f32,
    poll_ms: u32,
    attack_ms: u64,
    release_ms: u64,
    ignore: HashSet<String>,
}

impl Config {
    fn read(path: &Path) -> Self {
        let mut c = Self {
            threshold: 0.008,
            poll_ms: 150,
            attack_ms: 150,
            release_ms: 2000,
            ignore: HashSet::new(),
        };
        if let Ok(s) = fs::read_to_string(path) {
            for line in s.lines() {
                let Some((key, value)) = line.split('#').next().unwrap_or("").split_once('=')
                else {
                    continue;
                };
                let value = value.trim();
                match key.trim() {
                    "threshold" => {
                        if let Ok(v) = value.parse::<f32>() {
                            if v.is_finite() {
                                c.threshold = v.clamp(0.001, 1.0);
                            }
                        }
                    }
                    "poll_ms" => {
                        if let Ok(v) = value.parse::<u32>() {
                            c.poll_ms = v.clamp(75, 1000);
                        }
                    }
                    "attack_ms" => {
                        if let Ok(v) = value.parse::<u64>() {
                            c.attack_ms = v.min(3000);
                        }
                    }
                    "release_ms" => {
                        if let Ok(v) = value.parse::<u64>() {
                            c.release_ms = v.clamp(250, 60000);
                        }
                    }
                    "ignore" => c.ignore.extend(
                        value
                            .split(',')
                            .map(|s| s.trim().to_ascii_lowercase())
                            .filter(|s| !s.is_empty()),
                    ),
                    _ => {}
                }
            }
        }
        c
    }
}

fn executable_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn log(dir: &Path, message: &str, fresh: bool) {
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(!fresh)
        .truncate(fresh)
        .open(dir.join("Hushify.log"))
    {
        let _ = writeln!(f, "{message}");
    }
}

unsafe fn process_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    } // Windows system sounds
    let h = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
    let mut buffer = [0u16; 1024];
    let mut len = buffer.len() as u32;
    QueryFullProcessImageNameW(
        h.0,
        PROCESS_NAME_WIN32,
        PWSTR(buffer.as_mut_ptr()),
        &mut len,
    )
    .ok()?;
    let path = String::from_utf16_lossy(&buffer[..len as usize]);
    Some(path.rsplit('\\').next()?.to_ascii_lowercase())
}

unsafe fn string_and_free(p: PWSTR) -> Option<String> {
    let value = p.to_string().ok();
    CoTaskMemFree(Some(p.0.cast()));
    value
}

struct Snapshot {
    spotify: HashMap<String, ISimpleAudioVolume>,
    competing_audio: bool,
}

unsafe fn managers(devices: &IMMDeviceEnumerator) -> Result<Vec<IAudioSessionManager2>> {
    let endpoints = devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
    let mut result = Vec::new();
    for index in 0..endpoints.GetCount()? {
        if let Ok(device) = endpoints.Item(index) {
            if let Ok(manager) = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) {
                result.push(manager);
            }
        }
    }
    Ok(result)
}

unsafe fn scan(managers: &[IAudioSessionManager2], cfg: &Config) -> Option<Snapshot> {
    let mut result = Snapshot {
        spotify: HashMap::new(),
        competing_audio: false,
    };
    let mut names = HashMap::<u32, Option<String>>::new();
    let mut valid = 0;
    for manager in managers {
        let Ok(sessions) = manager.GetSessionEnumerator() else {
            continue;
        };
        let Ok(count) = sessions.GetCount() else {
            continue;
        };
        valid += 1;
        for i in 0..count {
            let Ok(control) = sessions.GetSession(i) else {
                continue;
            };
            let Ok(info) = control.cast::<IAudioSessionControl2>() else {
                continue;
            };
            let Ok(pid) = info.GetProcessId() else {
                continue;
            };
            let Some(name) = names
                .entry(pid)
                .or_insert_with(|| process_name(pid))
                .as_deref()
            else {
                continue;
            };
            let Ok(volume) = control.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            if name == "spotify.exe" {
                if let Ok(id) = info.GetSessionInstanceIdentifier() {
                    if let Some(id) = string_and_free(id) {
                        result.spotify.insert(id, volume);
                    }
                }
            } else if !result.competing_audio
                && !cfg.ignore.contains(name)
                && control
                    .GetState()
                    .is_ok_and(|state| state == AudioSessionStateActive)
                && volume.GetMute().is_ok_and(|v| !v.as_bool())
                && volume.GetMasterVolume().is_ok_and(|v| v > 0.0)
            {
                if let Ok(meter) = control.cast::<IAudioMeterInformation>() {
                    if meter.GetPeakValue().is_ok_and(|v| v >= cfg.threshold) {
                        result.competing_audio = true;
                    }
                }
            }
        }
    }
    (valid > 0).then_some(result)
}

struct Session {
    volume: ISimpleAudioVolume,
    state: Ownership,
}

impl Session {
    unsafe fn step(&mut self, busy: bool) {
        let Ok(muted) = self.volume.GetMute() else {
            return;
        };
        match decide(busy, self.state, muted.as_bool()) {
            Action::None(next) => self.state = next,
            Action::Mute => {
                if self.volume.SetMute(true, null()).is_ok() {
                    self.state = Ownership::Owned;
                }
            }
            Action::Restore => {
                if self.volume.SetMute(false, null()).is_ok() {
                    self.state = Ownership::Free;
                }
            }
        }
    }
}

struct Controller(HashMap<String, Session>);
impl Controller {
    unsafe fn update(&mut self, snapshot: Snapshot, busy: bool) {
        let current = &snapshot.spotify;
        self.0.retain(|id, previous| {
            if current.contains_key(id) {
                return true;
            }
            previous.step(false); // best effort if a device/session disappears
            false
        });
        for (id, volume) in snapshot.spotify {
            let entry = self.0.entry(id).or_insert_with(|| Session {
                volume: volume.clone(),
                state: Ownership::Free,
            });
            entry.volume = volume;
            entry.step(busy);
        }
    }
    unsafe fn restore(&mut self) {
        for s in self.0.values_mut() {
            s.step(false);
        }
    }
}
impl Drop for Controller {
    fn drop(&mut self) {
        unsafe {
            self.restore();
        }
    }
}

fn run_loop(stop: &Handle, cfg: &Config, dir: &Path) -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let _com = Com;
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let mut sources = Vec::new();
        let mut last_refresh = 0;
        let clock = Instant::now();
        let mut gate = Gate::new(cfg.attack_ms, cfg.release_ms);
        let mut controller = Controller(HashMap::new());
        let mut first = true;
        log(
            dir,
            "Monitoring local Windows playback. Run stop.cmd to exit.",
            false,
        );
        loop {
            let now = clock.elapsed().as_millis() as u64;
            if first || now.saturating_sub(last_refresh) >= 3000 {
                first = false;
                last_refresh = now;
                sources = managers(&devices).unwrap_or_default();
            }
            if let Some(snapshot) = scan(&sources, cfg) {
                let busy = gate.update(now, snapshot.competing_audio);
                controller.update(snapshot, busy);
            } else {
                gate.reset();
                controller.restore();
            }
            match WaitForSingleObject(stop.0, cfg.poll_ms) {
                WAIT_OBJECT_0 => break,
                WAIT_TIMEOUT => {}
                _ => break,
            }
        }
        controller.restore();
    }
    Ok(())
}

pub fn run() {
    let dir = executable_dir();
    let event = w!("Local\\Hushify.Stop.v1");
    unsafe {
        if std::env::args().any(|arg| arg == "--stop") {
            if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, event) {
                let h = Handle(h);
                let _ = SetEvent(h.0);
            }
            return;
        }
        let h = match CreateEventW(None, true, false, event) {
            Ok(h) => Handle(h),
            Err(e) => {
                log(&dir, &format!("Could not start: {e}"), true);
                return;
            }
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
        log(&dir, "Hushify v0.1.0", true);
        let cfg = Config::read(&dir.join("settings.ini"));
        match run_loop(&h, &cfg, &dir) {
            Ok(()) => log(&dir, "Stopped; restored owned mutes.", false),
            Err(e) => log(&dir, &format!("Audio error: {e}"), false),
        }
    }
}
