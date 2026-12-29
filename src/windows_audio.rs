use crate::config::{Config, Mode};
use crate::policy::{ramp, spotify_identity, volume_matches, Gate};
use crate::repeat_guard::{Notice, RepeatGuard};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::ptr::null;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::core::{Interface, Result, RuntimeType, PWSTR};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as MediaSession,
    GlobalSystemMediaTransportControlsSessionManager as MediaManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Playback,
};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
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
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_future::{AsyncStatus, IAsyncOperation};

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
    spotify: HashMap<String, ISimpleAudioVolume>,
    audible_spotify: bool,
    competitor: Option<(String, f32)>,
}
unsafe fn scan(managers: &[IAudioSessionManager2], cfg: &Config) -> Option<Snapshot> {
    let mut result = Snapshot {
        spotify: HashMap::new(),
        audible_spotify: false,
        competitor: None,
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
                if !instance.is_empty() {
                    result.spotify.insert(instance, volume);
                }
                continue;
            }
            // Never count system sound sessions, unknown processes or Hushify itself by accident.
            let label = if system { "system sounds" } else { name };
            // Avoid self-triggering on other Spotify helper sessions, without changing their volume.
            let spotify_related = name.starts_with("spotify")
                || session_id.to_ascii_lowercase().contains("spotify")
                || instance.to_ascii_lowercase().contains("spotify");
            if spotify_related
                || (system && cfg.ignore_system)
                || label.is_empty()
                || matches!(label, "hushify.exe" | "audiodg.exe")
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
                if peak > 0.0
                    && peak >= cfg.threshold
                    && result
                        .competitor
                        .as_ref()
                        .is_none_or(|(_, prev)| peak > *prev)
                {
                    result.competitor = Some((label.to_string(), peak));
                }
            }
        }
    }
    (valid > 0).then_some(result)
}
struct VolumeOwner {
    volume: ISimpleAudioVolume,
    baseline: Option<f32>,
    expected: Option<f32>,
    override_user: bool,
}
impl VolumeOwner {
    fn new(volume: ISimpleAudioVolume) -> Self {
        Self {
            volume,
            baseline: None,
            expected: None,
            override_user: false,
        }
    }
    unsafe fn step(&mut self, gain: f32, episode: bool) {
        let Ok(actual) = self.volume.GetMasterVolume() else {
            return;
        };
        let Ok(muted) = self.volume.GetMute() else {
            return;
        };
        if let Some(expected) = self.expected {
            if !volume_matches(actual, expected) || muted.as_bool() {
                self.baseline = None;
                self.expected = None;
                self.override_user = true;
            }
        }
        if !episode && gain >= 0.999 {
            self.restore();
            self.override_user = false;
            return;
        }
        if muted.as_bool() || self.override_user {
            return;
        }
        if gain < 0.999 {
            if self.baseline.is_none() {
                self.baseline = Some(actual);
            }
            let target = self.baseline.unwrap_or(actual) * gain;
            if (actual - target).abs() >= 0.001
                && self.volume.SetMasterVolume(target, null()).is_ok()
            {
                self.expected = Some(target);
            }
        } else if self.baseline.is_some() {
            self.restore();
        }
    }
    unsafe fn restore(&mut self) {
        if let (Some(baseline), Some(expected)) = (self.baseline, self.expected) {
            if self
                .volume
                .GetMasterVolume()
                .is_ok_and(|v| volume_matches(v, expected))
            {
                let _ = self.volume.SetMasterVolume(baseline, null());
            }
        }
        self.baseline = None;
        self.expected = None;
    }
}
impl Drop for VolumeOwner {
    fn drop(&mut self) {
        unsafe {
            self.restore();
        }
    }
}
struct Volumes(HashMap<String, VolumeOwner>);
impl Volumes {
    fn reconcile(&mut self, found: HashMap<String, ISimpleAudioVolume>, episode: bool) {
        let present: HashSet<_> = found.keys().cloned().collect();
        // Keep the COM handles of sessions we lowered across a Spotify pause.
        self.0
            .retain(|id, v| present.contains(id) || (episode && v.baseline.is_some()));
        for (id, volume) in found {
            self.0
                .entry(id)
                .and_modify(|v| v.volume = volume.clone())
                .or_insert_with(|| VolumeOwner::new(volume));
        }
    }
    unsafe fn step(&mut self, gain: f32, episode: bool) {
        for v in self.0.values_mut() {
            v.step(gain, episode);
        }
    }
    unsafe fn restore(&mut self) {
        for v in self.0.values_mut() {
            v.restore();
            v.override_user = false;
        }
    }
    fn manual_override(&self) -> bool {
        self.0.values().any(|v| v.override_user)
    }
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
            // Explicit play only when our own pause is still in effect.
            if status(&s) == Some(Playback::Paused) {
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
    launched: bool,
}
impl AutoPlay {
    fn new(enabled: bool) -> Self {
        Self {
            pending: enabled,
            next_attempt: 500,
            launched: false,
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
        } else if !self.launched && now >= 2000 {
            self.launched = true;
            let native = std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .map(|p| p.join("Spotify").join("Spotify.exe"));
            let launched = native
                .filter(|p| p.is_file())
                .is_some_and(|p| std::process::Command::new(p).spawn().is_ok());
            if !launched {
                unsafe {
                    let _ = ShellExecuteW(
                        None,
                        w!("open"),
                        w!("spotify:"),
                        w!(""),
                        w!(""),
                        SW_SHOWNORMAL,
                    );
                }
            }
            log(
                dir,
                "Autoplay: requested Spotify launch; waiting for media session.",
                false,
            );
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
pub fn worker(state: State, stop: Arc<AtomicBool>, dir: PathBuf) {
    log(
        &dir,
        "Hushify v0.3.5 starting. Local audio meters only.",
        true,
    );
    enable_efficiency(&dir);
    if let Err(e) = unsafe { worker_inner(&state, &stop, &dir) } {
        log(&dir, &format!("Audio backend error: {e}"), false);
        set_status(&state, format!("Audio backend error: {e}"));
    }
}
unsafe fn worker_inner(state: &State, stop: &AtomicBool, dir: &Path) -> Result<()> {
    RoInitialize(RO_INIT_MULTITHREADED)?;
    let _com = Com;
    let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let mut sources = Vec::new();
    let (mut cfg, mut rev) = {
        let s = state.lock().unwrap();
        (s.config.clone(), s.revision)
    };
    let mut gate = Gate::new(cfg.attack_ms, cfg.release_ms);
    let mut volumes = Volumes(HashMap::new());
    let mut media = None;
    let mut pause = PauseState::new();
    let mut autoplay = AutoPlay::new(cfg.autoplay);
    let mut competing_now = false;
    let clock = Instant::now();
    let mut last_refresh = 0;
    let mut next_scan = 0;
    let mut last_tick = 0;
    let mut gain = 1.0;
    let mut busy = false;
    let mut last_trigger = String::from("none");
    let mut spotify_count = 0;
    let mut was_audible = false;
    let mut healthy = false;
    let mut logged_active = false;
    let mut last_logged = String::new();
    let mut repeat = RepeatGuard::default();
    let mut episode: Option<(String, u64)> = None;
    while !stop.load(Ordering::Acquire) {
        let now = clock.elapsed().as_millis() as u64;
        let delta = now.saturating_sub(last_tick).min(1000);
        last_tick = now;
        let changed = state
            .lock()
            .ok()
            .and_then(|s| (rev != s.revision).then(|| (s.config.clone(), s.revision)));
        if let Some((new_cfg, new_rev)) = changed {
            pause.resume();
            volumes.restore();
            gain = 1.0;
            busy = false;
            cfg = new_cfg;
            rev = new_rev;
            gate = Gate::new(cfg.attack_ms, cfg.release_ms);
            next_scan = 0;
            last_trigger = "none".into();
            repeat.reset();
            episode = None;
        }
        if cfg.enabled && (last_refresh == 0 || now.saturating_sub(last_refresh) >= 3000) {
            sources = managers(&devices).unwrap_or_default();
            last_refresh = now.max(1);
        }
        if cfg.enabled && now >= next_scan {
            next_scan = now + u64::from(cfg.poll_ms);
            if let Some(snapshot) = scan(&sources, &cfg) {
                healthy = true;
                spotify_count = snapshot.spotify.len();
                let before_busy = busy;
                competing_now = snapshot.competitor.is_some();
                busy = gate.update(now, competing_now);
                if !before_busy && busy {
                    was_audible = snapshot.audible_spotify;
                    episode = if snapshot.audible_spotify || gain < 0.999 {
                        snapshot
                            .competitor
                            .as_ref()
                            .map(|(name, _)| (name.clone(), now))
                    } else {
                        None
                    };
                    if episode.is_none() {
                        repeat.reset();
                    }
                }
                if busy
                    && episode.as_ref().is_some_and(|(app, _)| {
                        snapshot
                            .competitor
                            .as_ref()
                            .is_some_and(|(name, _)| name != app)
                    })
                {
                    // A mixed episode is not reliable evidence against one app.
                    episode = None;
                    repeat.reset();
                }
                was_audible |= busy && snapshot.audible_spotify;
                if let Some((name, peak)) = &snapshot.competitor {
                    last_trigger = format!("{name} ({:.1}%)", peak * 100.0);
                    if busy && (!logged_active || last_logged != *name) {
                        log(
                            dir,
                            &format!("Trigger: {last_trigger}; Spotify sessions: {spotify_count}"),
                            false,
                        );
                        last_logged = name.clone();
                        logged_active = true;
                    }
                }
                if before_busy && !busy {
                    if let Some((app, start)) = episode.take() {
                        let can_offer = state.lock().is_ok_and(|s| s.notice.is_none());
                        if let Some(notice) = repeat.complete(&app, start, now, can_offer) {
                            if let Ok(mut s) = state.lock() {
                                if s.notice.is_none() {
                                    log(dir,&format!("Repeated short interruptions by {}; asking user about an exclusion.",notice.app),false);
                                    s.notice = Some(notice);
                                }
                            }
                        }
                    }
                    log(dir, "Quiet; restoring Spotify.", false);
                    logged_active = false;
                    was_audible = false;
                    pause.resume();
                }
                volumes.reconcile(snapshot.spotify, busy || gain < 0.999);
                pause.update_manual(now);
            } else {
                healthy = false;
                episode = None;
                repeat.reset();
                competing_now = false;
                busy = false;
                gate.reset();
                pause.resume();
                volumes.restore();
                gain = 1.0;
                was_audible = false;
            }
        }
        if !cfg.enabled {
            episode = None;
            repeat.reset();
            if busy || gain < 0.999 || pause.session.is_some() {
                pause.resume();
                volumes.restore();
            }
            busy = false;
            gain = 1.0;
            gate.reset();
            was_audible = false;
        }
        autoplay.step(
            &mut media,
            now,
            !cfg.enabled || (healthy && !busy && !competing_now),
            cfg.autoplay,
            dir,
        );
        let override_user = pause.user_override || volumes.manual_override();
        let goal = if busy && !override_user {
            match cfg.mode {
                Mode::FadePause => 0.0,
                Mode::FadeOnly => cfg.duck_percent as f32 / 100.0,
                Mode::PauseOnly => 1.0,
            }
        } else {
            1.0
        };
        gain = ramp(
            gain,
            goal,
            delta,
            if goal < gain {
                cfg.fade_out_ms
            } else {
                cfg.fade_in_ms
            },
        );
        volumes.step(gain, busy);
        if busy
            && !override_user
            && was_audible
            && (cfg.mode == Mode::PauseOnly || (cfg.mode == Mode::FadePause && gain <= 0.001))
        {
            if !pause.tried {
                if pause.pause(&mut media, now) {
                    log(dir, "Paused Spotify through Windows media controls.", false);
                } else {
                    log(
                        dir,
                        "Spotify media control unavailable or not playing; no pause sent.",
                        false,
                    );
                }
            }
        }
        if !busy && gain >= 0.999 {
            volumes.restore();
        }
        let label = if !cfg.enabled {
            "Disabled"
        } else if !healthy {
            "Waiting for audio device"
        } else if spotify_count == 0 && !busy {
            "Waiting for Spotify"
        } else if pause.session.is_some() {
            "Spotify paused"
        } else if override_user && busy {
            "Manual override"
        } else if busy && pause.tried && cfg.mode == Mode::FadePause {
            "Faded (pause unavailable)"
        } else if busy && pause.tried && cfg.mode == Mode::PauseOnly {
            "Pause unavailable"
        } else if busy {
            "Other audio detected"
        } else if gain < 0.999 {
            "Restoring volume"
        } else {
            "Listening"
        };
        set_status(state, format!("{label} | Last: {last_trigger}"));
        let fading = (gain - goal).abs() > 0.001;
        let delay = if fading {
            25
        } else if !cfg.enabled {
            250
        } else {
            cfg.poll_ms.min(100)
        };
        std::thread::sleep(Duration::from_millis(delay as u64));
    }
    pause.resume();
    volumes.restore();
    log(dir, "Stopped; owned volume restored.", false);
    Ok(())
}
