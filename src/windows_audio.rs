use crate::config::{Config, POLL_MS};
use crate::policy::{should_pause, should_resume, spotify_identity, DetectionGate};
use crate::repeat_guard::{Notice, RepeatGuard};
use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::{Interface, Result, RuntimeType, PWSTR};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as MediaSession,
    GlobalSystemMediaTransportControlsSessionManager as MediaManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Playback,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation;
use windows::Win32::Media::Audio::{
    eRender, AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2,
    IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
use windows_future::{AsyncStatus, IAsyncOperation};

pub const NOTICE_READY: u32 = WM_APP + 12;
pub struct Shared {
    pub config: Config,
    pub revision: u64,
    pub status: String,
    pub notice: Option<Notice>,
}
pub type State = Arc<Mutex<Shared>>;
pub fn executable_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}
pub fn log(dir: &Path, message: &str, fresh: bool) {
    let path = dir.join("Hushify.log");
    let reset = fresh || fs::metadata(&path).is_ok_and(|m| m.len() > 256_000);
    if let Ok(mut f) = fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(reset)
        .append(!reset)
        .open(path)
    {
        let _ = writeln!(f, "{message}");
    }
}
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
            RoUninitialize();
        }
    }
}
unsafe fn process_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    let h = Handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?);
    let mut buffer = [0u16; 2048];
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
unsafe fn take_string(p: PWSTR) -> String {
    let s = p.to_string().unwrap_or_default();
    CoTaskMemFree(Some(p.0.cast()));
    s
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
struct Snapshot {
    spotify_count: usize,
    audible_spotify: bool,
    competitor: Option<(String, f32)>,
    mixed_sources: bool,
}
unsafe fn scan(
    managers: &[IAudioSessionManager2],
    cfg: &Config,
    pending_app: Option<&str>,
) -> Option<Snapshot> {
    let mut result = Snapshot {
        spotify_count: 0,
        audible_spotify: false,
        competitor: None,
        mixed_sources: false,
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
            let system = pid == 0 || info.IsSystemSoundsSession().0 == 0;
            let name = names
                .entry(pid)
                .or_insert_with(|| process_name(pid))
                .as_deref()
                .unwrap_or("");
            // Account for packaged Spotify and helper-hosted Spotify audio. Both IDs are opaque
            // and used only to recognize the Spotify executable or package, never display labels.
            let session_id = info
                .GetSessionIdentifier()
                .ok()
                .map(|p| take_string(p))
                .unwrap_or_default();
            let instance = info
                .GetSessionInstanceIdentifier()
                .ok()
                .map(|p| take_string(p))
                .unwrap_or_default();
            let is_spotify = !system
                && (spotify_identity(name, &session_id) || spotify_identity(name, &instance));
            let Ok(volume) = control.cast::<ISimpleAudioVolume>() else {
                continue;
            };
            let active = control
                .GetState()
                .is_ok_and(|v| v == AudioSessionStateActive);
            if is_spotify {
                if active
                    && volume.GetMute().is_ok_and(|m| !m.as_bool())
                    && volume.GetMasterVolume().is_ok_and(|v| v > 0.0)
                {
                    result.audible_spotify = true;
                }
                result.spotify_count += 1;
                continue;
            }
            // Never count system sound sessions, unknown processes or Hushify itself by accident.
            let label = if system { "system sounds" } else { name };
            // Avoid self-triggering on other Spotify helper sessions, without changing their volume.
            let spotify_related = name.starts_with("spotify")
                || session_id.to_ascii_lowercase().contains("spotify")
                || instance.to_ascii_lowercase().contains("spotify");
            if spotify_related
                || system
                || label.is_empty()
                || matches!(label, "hushify.exe" | "audiodg.exe")
                || pending_app == Some(label)
                || !cfg.allows(label)
                || !active
                || !volume.GetMute().is_ok_and(|v| !v.as_bool())
                || !volume.GetMasterVolume().is_ok_and(|v| v > 0.0)
            {
                continue;
            }
            if let Ok(peak) = control
                .cast::<IAudioMeterInformation>()
                .and_then(|v| v.GetPeakValue())
            {
                if peak > 0.0 && peak >= cfg.detection_peak() {
                    if result
                        .competitor
                        .as_ref()
                        .is_some_and(|(previous, _)| previous != label)
                    {
                        result.mixed_sources = true;
                    }
                    if result
                        .competitor
                        .as_ref()
                        .is_none_or(|(_, prev)| peak > *prev)
                    {
                        result.competitor = Some((label.to_string(), peak));
                    }
                }
            }
        }
    }
    (valid > 0).then_some(result)
}
fn wait_async<T: RuntimeType>(op: IAsyncOperation<T>) -> Option<T> {
    for _ in 0..80 {
        match op.Status().ok()? {
            AsyncStatus::Completed => return op.GetResults().ok(),
            AsyncStatus::Started => std::thread::sleep(Duration::from_millis(15)),
            _ => return None,
        }
    }
    let _ = op.Cancel();
    None
}
fn status(session: &MediaSession) -> Option<Playback> {
    session.GetPlaybackInfo().ok()?.PlaybackStatus().ok()
}
fn spotify_media(manager: &MediaManager) -> Option<MediaSession> {
    let sessions = manager.GetSessions().ok()?;
    for i in 0..sessions.Size().ok()? {
        let s = sessions.GetAt(i).ok()?;
        let source = s.SourceAppUserModelId().ok()?.to_string();
        if spotify_identity("", &source) || source.eq_ignore_ascii_case("Spotify") {
            return Some(s);
        }
    }
    None
}
struct PauseState {
    session: Option<MediaSession>,
    confirmed: bool,
    initiated: u64,
    tried: bool,
    user_override: bool,
}
impl PauseState {
    fn new() -> Self {
        Self {
            session: None,
            confirmed: false,
            initiated: 0,
            tried: false,
            user_override: false,
        }
    }
    fn update_manual(&mut self, now: u64) {
        if let Some(session) = &self.session {
            match status(session) {
                Some(s) if s == Playback::Paused => self.confirmed = true,
                Some(s)
                    if s == Playback::Playing
                        && self.confirmed
                        && now.saturating_sub(self.initiated) > 400 =>
                {
                    self.session = None;
                    self.user_override = true;
                }
                Some(s) if s == Playback::Stopped || s == Playback::Closed => {
                    self.session = None;
                    self.user_override = true;
                }
                _ => {}
            }
        }
    }
    fn pause(&mut self, manager: &mut Option<MediaManager>, now: u64) -> bool {
        if self.tried || self.user_override {
            return self.session.is_some();
        }
        self.tried = true;
        if manager.is_none() {
            *manager = MediaManager::RequestAsync().ok().and_then(wait_async);
        }
        let Some(s) = manager.as_ref().and_then(spotify_media) else {
            return false;
        };
        if status(&s) != Some(Playback::Playing) {
            return false;
        }
        if s.TryPauseAsync().ok().and_then(wait_async) == Some(true) {
            self.confirmed = status(&s) == Some(Playback::Paused);
            self.initiated = now;
            self.session = Some(s);
            true
        } else {
            false
        }
    }
    fn resume(&mut self) {
        if let Some(s) = self.session.take() {
            // The async command can be accepted before Spotify updates its reported state.
            // Give an unconfirmed owned pause a short grace period, never send a blind toggle.
            if !self.confirmed {
                for _ in 0..8 {
                    match status(&s) {
                        Some(v)
                            if v == Playback::Paused
                                || v == Playback::Stopped
                                || v == Playback::Closed =>
                        {
                            break
                        }
                        _ => std::thread::sleep(Duration::from_millis(15)),
                    }
                }
            }
            if should_resume(true, status(&s) == Some(Playback::Paused)) {
                let _ = s.TryPlayAsync().ok().and_then(wait_async);
            }
        }
        *self = Self::new();
    }
}
// Optional one-shot startup action: never repeatedly resumes a manual pause.
struct AutoPlay {
    pending: bool,
    next_attempt: u64,
}
impl AutoPlay {
    fn new(enabled: bool) -> Self {
        Self {
            pending: enabled,
            next_attempt: 500,
        }
    }
    fn step(
        &mut self,
        manager: &mut Option<MediaManager>,
        now: u64,
        quiet: bool,
        allowed: bool,
        dir: &Path,
    ) {
        if !allowed {
            self.pending = false;
            return;
        }
        if !self.pending {
            return;
        }
        if now >= 60000 {
            self.pending = false;
            log(
                dir,
                "Autoplay: timed out waiting for Spotify or quiet audio.",
                false,
            );
            return;
        }
        if !quiet || now < self.next_attempt {
            return;
        }
        self.next_attempt = now + 1200;
        if manager.is_none() {
            *manager = MediaManager::RequestAsync().ok().and_then(wait_async);
        }
        if let Some(session) = manager.as_ref().and_then(spotify_media) {
            match status(&session) {
                Some(s) if s == Playback::Playing => {
                    self.pending = false;
                    log(dir, "Autoplay: Spotify already playing.", false);
                }
                Some(s)
                    if s == Playback::Paused || s == Playback::Stopped || s == Playback::Opened =>
                {
                    self.pending = false;
                    if session.TryPlayAsync().ok().and_then(wait_async) == Some(true) {
                        log(dir, "Autoplay: resumed Spotify.", false);
                    } else {
                        log(
                            dir,
                            "Autoplay: Spotify did not accept the play request.",
                            false,
                        );
                    }
                }
                _ => {}
            }
        }
    }
}
fn set_status(state: &State, text: String) {
    if let Ok(mut s) = state.lock() {
        if s.status != text {
            s.status = text;
        }
    }
}
// Request the same two operating-system mechanisms used by Windows Efficiency Mode.
fn enable_efficiency(dir: &Path) {
    if std::env::args().any(|a| a == "--normal-priority") {
        log(
            dir,
            "Efficiency mode: bypassed via --normal-priority.",
            false,
        );
        return;
    }
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetPriorityClass, GetProcessInformation, ProcessPowerThrottling,
        SetPriorityClass, SetProcessInformation, IDLE_PRIORITY_CLASS,
        PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        PROCESS_POWER_THROTTLING_STATE,
    };
    unsafe {
        let process = GetCurrentProcess();
        let wanted = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
        };
        let size = std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32;
        let eco_result = SetProcessInformation(
            process,
            ProcessPowerThrottling,
            (&wanted as *const PROCESS_POWER_THROTTLING_STATE).cast(),
            size,
        );
        let priority_result = SetPriorityClass(process, IDLE_PRIORITY_CLASS);
        let mut actual = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ..Default::default()
        };
        let eco_read = GetProcessInformation(
            process,
            ProcessPowerThrottling,
            (&mut actual as *mut PROCESS_POWER_THROTTLING_STATE).cast(),
            size,
        );
        let eco_confirmed = eco_read.is_ok()
            && actual.ControlMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0
            && actual.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0;
        log(dir,&format!("Efficiency mode: EcoQoS request={}, verified={}, low priority request={}, verified={}.",eco_result.is_ok(),eco_confirmed,priority_result.is_ok(),GetPriorityClass(process)==IDLE_PRIORITY_CLASS.0),false);
    }
}
pub fn worker(state: State, stop: Arc<AtomicBool>, dir: PathBuf, notify_hwnd: usize) {
    log(
        &dir,
        "Hushify v1.0.0 starting. Local audio meters and targeted media controls only.",
        true,
    );
    enable_efficiency(&dir);
    if let Err(e) = unsafe { worker_inner(&state, &stop, &dir, notify_hwnd) } {
        log(&dir, &format!("Audio backend error: {e}"), false);
        set_status(&state, format!("Audio backend error: {e}"));
    }
}
unsafe fn worker_inner(
    state: &State,
    stop: &AtomicBool,
    dir: &Path,
    notify_hwnd: usize,
) -> Result<()> {
    RoInitialize(RO_INIT_MULTITHREADED)?;
    let _com = Com;
    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let mut sources = Vec::new();
    let (mut cfg, mut rev) = {
        let s = state.lock().unwrap();
        (s.config.clone(), s.revision)
    };
    let mut media = None;
    let mut pause = PauseState::new();
    let mut autoplay = AutoPlay::new(cfg.autoplay);
    let clock = Instant::now();
    let mut last_refresh = 0;
    let mut busy = false;
    let mut gate = DetectionGate::default();
    let mut audible: bool;
    let mut healthy: bool;
    let mut spotify_count = 0;
    let mut last_trigger = String::from("none");
    let mut last_logged = String::new();
    let mut repeat = RepeatGuard::default();
    let mut original_source: Option<String> = None;
    let mut mixed = false;
    let mut previous_pending: Option<String> = None;
    while !stop.load(Ordering::Acquire) {
        let now = clock.elapsed().as_millis() as u64;
        let changed = state
            .lock()
            .ok()
            .and_then(|s| (rev != s.revision).then(|| (s.config.clone(), s.revision)));
        if let Some((new_cfg, new_rev)) = changed {
            let priority_changed = cfg.ignore != new_cfg.ignore
                || cfg.only != new_cfg.only
                || cfg.sensitivity != new_cfg.sensitivity
                || cfg.min_sound_ms != new_cfg.min_sound_ms
                || cfg.quiet_ms != new_cfg.quiet_ms;
            if priority_changed {
                pause.resume();
                cfg = new_cfg;
                rev = new_rev;
                busy = false;
                gate = DetectionGate::default();
                original_source = None;
                mixed = false;
                repeat.reset();
                last_trigger = "none".into();
                last_logged.clear();
            } else {
                cfg = new_cfg;
                rev = new_rev;
            }
        }
        if last_refresh == 0 || now.saturating_sub(last_refresh) >= 3000 {
            sources = managers(&devices).unwrap_or_default();
            last_refresh = now.max(1);
        }
        let pending_app = state
            .lock()
            .ok()
            .and_then(|s| s.notice.as_ref().map(|n| n.app.clone()));
        let pending_started = pending_app.is_some() && pending_app != previous_pending;
        previous_pending = pending_app.clone();
        if let Some(snapshot) = scan(&sources, &cfg, pending_app.as_deref()) {
            healthy = true;
            // While the question is open, skip only the suspect app. If nothing else
            // is audible, release our pause immediately rather than chattering.
            if pending_started && snapshot.competitor.is_none() {
                gate = DetectionGate::default();
                busy = false;
                original_source = None;
                mixed = false;
                last_logged.clear();
                pause.resume();
            }
            spotify_count = snapshot.spotify_count;
            let before_busy = busy;
            audible = snapshot.competitor.is_some();
            busy = gate.update(now, audible, cfg.min_sound_ms, cfg.quiet_ms);
            if let Some((name, peak)) = &snapshot.competitor {
                last_trigger = format!("{name} ({:.2}%)", peak * 100.0);
                if busy && !before_busy {
                    original_source = Some(name.clone());
                    mixed = snapshot.mixed_sources;
                } else if busy
                    && (snapshot.mixed_sources
                        || original_source.as_ref().is_some_and(|s| s != name))
                {
                    mixed = true;
                    repeat.reset();
                }
                if busy && (!before_busy || last_logged != *name) {
                    log(
                        dir,
                        &format!("Trigger: {last_trigger}; Spotify sessions: {spotify_count}"),
                        false,
                    );
                    last_logged = name.clone();
                }
            }
            pause.update_manual(now);
            if pause.user_override {
                repeat.reset();
            }
            if before_busy && !busy {
                original_source = None;
                mixed = false;
                last_logged.clear();
                pause.resume();
                log(dir, "Quiet; resumed only owned Spotify pause.", false);
            }
            if should_pause(
                busy && audible,
                snapshot.audible_spotify,
                pause.tried,
                pause.user_override,
            ) {
                if pause.pause(&mut media, now) {
                    if !mixed {
                        if let Some(app) = original_source.as_deref() {
                            let now = clock.elapsed().as_millis() as u64;
                            let can_offer = state.lock().is_ok_and(|s| s.notice.is_none());
                            if let Some(n) = repeat.record_pause(
                                app,
                                now,
                                cfg.min_sound_ms,
                                cfg.quiet_ms,
                                can_offer,
                            ) {
                                if let Ok(mut s) = state.lock() {
                                    if s.notice.is_none() {
                                        log(dir,&format!("{} quick pauses in {} ms attributed to {}; asking about exclusion.",n.cycles,n.elapsed_ms,n.app),false);
                                        s.notice = Some(n);
                                        // Wake the UI immediately; the backup timer remains for state updates.
                                        let _ = PostMessageW(
                                            Some(HWND(notify_hwnd as *mut _)),
                                            NOTICE_READY,
                                            WPARAM(0),
                                            LPARAM(0),
                                        );
                                    }
                                }
                            }
                        }
                    } else {
                        repeat.reset();
                    }
                    log(dir, "Paused Spotify through Windows media controls.", false);
                } else {
                    repeat.reset();
                    log(
                        dir,
                        "Spotify media control unavailable or not playing; no pause sent.",
                        false,
                    );
                }
            }
        } else {
            healthy = false;
            audible = false;
            busy = false;
            gate = DetectionGate::default();
            original_source = None;
            mixed = false;
            repeat.reset();
            pause.resume();
        }
        autoplay.step(
            &mut media,
            now,
            healthy && !busy && !audible,
            cfg.autoplay,
            dir,
        );
        let label = if !healthy {
            "Waiting for audio device"
        } else if spotify_count == 0 && !busy {
            "Waiting for Spotify"
        } else if pause.session.is_some() {
            "Spotify paused"
        } else if busy && pause.user_override {
            "Manual override"
        } else if busy && pause.tried {
            "Pause unavailable"
        } else if busy || audible {
            "Other audio detected"
        } else {
            "Listening"
        };
        set_status(state, format!("{label} | Last: {last_trigger}"));
        std::thread::sleep(Duration::from_millis(POLL_MS as u64));
    }
    pause.resume();
    log(dir, "Stopped; owned Spotify pause released.", false);
    Ok(())
}
