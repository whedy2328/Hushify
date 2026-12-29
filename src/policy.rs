pub fn spotify_identity(name: &str, session: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let session = session.to_ascii_lowercase();
    name == "spotify.exe"
        || name == "spotify"
        || session.contains("spotifyab.spotifymusic")
        || session.contains("\\spotify.exe")
        || session.starts_with("spotify.exe")
        || session.starts_with("spotifyab.")
        || session.starts_with("spotify:")
}
pub fn should_pause(
    busy: bool,
    local_playback: bool,
    attempted: bool,
    manual_override: bool,
) -> bool {
    busy && local_playback && !attempted && !manual_override
}
pub fn should_resume(owned: bool, paused: bool) -> bool {
    owned && paused
}
#[derive(Default, Debug)]
pub struct DetectionGate {
    busy: bool,
    audible_since: Option<u64>,
    quiet_since: Option<u64>,
}
impl DetectionGate {
    pub fn update(&mut self, now: u64, audible: bool, min_ms: u32, quiet_ms: u32) -> bool {
        if audible {
            self.quiet_since = None;
            let since = *self.audible_since.get_or_insert(now);
            if now.saturating_sub(since) >= min_ms as u64 {
                self.busy = true;
            }
        } else {
            self.audible_since = None;
            if self.busy {
                let since = *self.quiet_since.get_or_insert(now);
                if now.saturating_sub(since) >= quiet_ms as u64 {
                    self.busy = false;
                    self.quiet_since = None;
                }
            }
        }
        self.busy
    }
}
/// One startup play request, but waiting for Spotify has no deadline.
pub struct StartupAutoplay {
    pending: bool,
    next_attempt: u64,
}
impl StartupAutoplay {
    pub fn new(enabled: bool) -> Self {
        Self {
            pending: enabled,
            next_attempt: 500,
        }
    }
    pub fn poll(&mut self, now: u64, enabled: bool) -> bool {
        if !enabled {
            self.pending = false;
        }
        if !self.pending || now < self.next_attempt {
            return false;
        }
        self.next_attempt = now.saturating_add(1200);
        true
    }
    pub fn finish(&mut self) {
        self.pending = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_waits_even_hours_for_spotify_and_retries_not_ready() {
        let mut a = StartupAutoplay::new(true);
        assert!(!a.poll(0, true));
        assert!(a.poll(500, true));
        assert!(!a.poll(1000, true));
        assert!(a.poll(600_000, true));
        assert!(a.poll(3_600_000, true));
        a.finish();
        assert!(!a.poll(3_601_200, true));
    }
    #[test]
    fn startup_disabled_or_consumed_never_restarts_music() {
        let mut a = StartupAutoplay::new(false);
        assert!(!a.poll(500, true));
        let mut b = StartupAutoplay::new(true);
        assert!(!b.poll(500, false));
        assert!(!b.poll(60_000, true));
    }
    #[test]
    fn activation_and_quiet_intervals_are_independent() {
        let mut d = DetectionGate::default();
        assert!(!d.update(0, true, 120, 100));
        assert!(!d.update(119, true, 120, 100));
        assert!(d.update(120, true, 120, 100));
        assert!(d.update(150, false, 120, 100));
        assert!(d.update(249, false, 120, 100));
        assert!(!d.update(250, false, 120, 100));
    }
    #[test]
    fn zero_intervals_and_short_interruptions() {
        let mut d = DetectionGate::default();
        assert!(!d.update(0, true, 50, 100));
        assert!(!d.update(20, false, 50, 100));
        assert!(!d.update(30, true, 50, 100));
        assert!(d.update(80, true, 50, 100));
        assert!(d.update(90, false, 50, 100));
        assert!(d.update(100, true, 50, 100));
        assert!(d.update(200, false, 50, 100));
        assert!(!d.update(300, false, 50, 100));
        assert!(d.update(310, true, 0, 0));
        assert!(!d.update(311, false, 0, 0));
    }
    #[test]
    fn spotify_identity_handles_store_and_native_client() {
        assert!(spotify_identity("SPOTIFY.EXE", ""));
        assert!(spotify_identity(
            "backgroundtaskhost.exe",
            "SpotifyAB.SpotifyMusic_abc!Spotify"
        ));
        assert!(spotify_identity(
            "unknown.exe",
            r"C:\\Users\\Test\\Spotify\\Spotify.exe%session"
        ));
        assert!(!spotify_identity("chrome.exe", "chrome"));
    }
    #[test]
    fn only_pause_when_other_audio_and_local_spotify_is_active() {
        assert!(should_pause(true, true, false, false));
        assert!(!should_pause(false, true, false, false));
        assert!(!should_pause(true, false, false, false));
        assert!(!should_pause(true, true, true, false));
        assert!(!should_pause(true, true, false, true));
    }
    #[test]
    fn resume_requires_ownership_and_paused_state() {
        assert!(should_resume(true, true));
        assert!(!should_resume(false, true));
        assert!(!should_resume(true, false));
    }
}
