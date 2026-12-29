#[derive(Debug)]
pub struct Gate {
    active: bool,
    first_loud_ms: Option<u64>,
    last_loud_ms: u64,
    attack_ms: u64,
    release_ms: u64,
}

impl Gate {
    pub fn new(attack_ms: u64, release_ms: u64) -> Self {
        Self {
            active: false,
            first_loud_ms: None,
            last_loud_ms: 0,
            attack_ms,
            release_ms,
        }
    }

    pub fn update(&mut self, now: u64, loud: bool) -> bool {
        if loud {
            let since = *self.first_loud_ms.get_or_insert(now);
            self.last_loud_ms = now;
            if now.saturating_sub(since) >= self.attack_ms {
                self.active = true;
            }
        } else {
            self.first_loud_ms = None;
            if now.saturating_sub(self.last_loud_ms) >= self.release_ms {
                self.active = false;
            }
        }
        self.active
    }

    pub fn reset(&mut self) {
        self.active = false;
        self.first_loud_ms = None;
    }
}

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

pub fn ramp(current: f32, goal: f32, elapsed_ms: u64, duration_ms: u64) -> f32 {
    if duration_ms == 0 {
        return goal;
    }
    let step = (elapsed_ms as f32 / duration_ms as f32).min(1.0);
    if current < goal {
        (current + step).min(goal)
    } else {
        (current - step).max(goal)
    }
}
pub fn volume_matches(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() <= 0.012
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_blips_are_ignored_and_release_has_grace() {
        let mut g = Gate::new(150, 2000);
        assert!(!g.update(0, true));
        assert!(!g.update(100, false));
        assert!(!g.update(150, true));
        assert!(g.update(300, true));
        assert!(g.update(500, false));
        assert!(g.update(2299, false));
        assert!(!g.update(2300, false));
    }
    #[test]
    fn zero_delay_releases_on_first_quiet_sample() {
        let mut g = Gate::new(0, 0);
        assert!(g.update(0, true));
        assert!(!g.update(1, false));
    }
    #[test]
    fn continued_audio_extends_release() {
        let mut g = Gate::new(0, 1000);
        assert!(g.update(100, true));
        assert!(g.update(800, false));
        assert!(g.update(900, true));
        assert!(g.update(1899, false));
        assert!(!g.update(1900, false));
        assert!(g.update(2000, true));
        g.reset();
        assert!(!g.update(2100, false));
    }
    #[test]
    fn spotify_detection() {
        assert!(spotify_identity("SPOTIFY.EXE", ""));
        assert!(spotify_identity(
            "backgroundtaskhost.exe",
            "SpotifyAB.SpotifyMusic_abc!Spotify"
        ));
        assert!(spotify_identity(
            "unknown.exe",
            r"C:\Users\Test\Spotify\Spotify.exe%session"
        ));
        assert!(!spotify_identity("chrome.exe", "chrome"));
    }
    #[test]
    fn fade_can_reverse_and_clamp() {
        let v = ramp(1.0, 0.0, 250, 1000);
        assert!((v - 0.75).abs() < 0.001);
        assert_eq!(ramp(v, 1.0, 500, 1000), 1.0);
        assert_eq!(ramp(1.0, 0.2, 3000, 400), 0.2);
        assert_eq!(ramp(0.5, 0.0, 1, 0), 0.0);
        assert!(volume_matches(0.504, 0.5));
        assert!(!volume_matches(0.6, 0.5));
    }
}
