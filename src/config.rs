use std::collections::HashSet;
use std::fs;
use std::path::Path;

pub const FIXED_PEAK: f32 = 0.0001;
pub const FIXED_POLL_MS: u32 = 50;
pub const FIXED_ATTACK_MS: u64 = 0;
pub const FIXED_QUIET_MS: u64 = 0;
pub const RECOMMENDED_FADE_OUT_MS: u64 = 200;
pub const RECOMMENDED_FADE_IN_MS: u64 = 200;
pub const RECOMMENDED_DUCK_PERCENT: u32 = 0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    FadePause,
    FadeOnly,
    PauseOnly,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub enabled: bool,
    pub autoplay: bool,
    pub mode: Mode,
    pub threshold: f32,
    pub poll_ms: u32,
    pub attack_ms: u64,
    pub release_ms: u64,
    pub fade_out_ms: u64,
    pub fade_in_ms: u64,
    pub duck_percent: u32,
    pub ignore: HashSet<String>,
    pub only: HashSet<String>,
    pub ignore_system: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            autoplay: false,
            mode: Mode::FadePause,
            threshold: FIXED_PEAK,
            poll_ms: FIXED_POLL_MS,
            attack_ms: FIXED_ATTACK_MS,
            release_ms: FIXED_QUIET_MS,
            fade_out_ms: RECOMMENDED_FADE_OUT_MS,
            fade_in_ms: RECOMMENDED_FADE_IN_MS,
            duck_percent: RECOMMENDED_DUCK_PERCENT,
            ignore: HashSet::new(),
            only: HashSet::new(),
            ignore_system: true,
        }
    }
}

pub fn names(s: &str) -> HashSet<String> {
    s.split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}
pub fn list(s: &HashSet<String>) -> String {
    let mut v = s.iter().cloned().collect::<Vec<_>>();
    v.sort();
    v.join(", ")
}
fn bool_value(s: &str) -> bool {
    matches!(s.to_ascii_lowercase().as_str(), "true" | "1" | "yes")
}
impl Config {
    pub fn enforce_detection(&mut self) {
        self.threshold = FIXED_PEAK;
        self.poll_ms = FIXED_POLL_MS;
        self.attack_ms = FIXED_ATTACK_MS;
        self.release_ms = FIXED_QUIET_MS;
    }
    pub fn from_text(s: &str) -> Self {
        let mut c = Self::default();
        let mut new_ignore_list = false;
        for line in s.lines() {
            let Some((key, value)) = line.split('#').next().unwrap_or("").split_once('=') else {
                continue;
            };
            let v = value.trim();
            match key.trim() {
                "enabled" => c.enabled = bool_value(v),
                "autoplay" => c.autoplay = bool_value(v),
                "mode" => {
                    c.mode = match v {
                        "fade_only" => Mode::FadeOnly,
                        "pause_only" => Mode::PauseOnly,
                        _ => Mode::FadePause,
                    }
                }
                "ignore_system" => c.ignore_system = bool_value(v),
                "ignore_list_version" => new_ignore_list = v == "2",
                "ignore" => c.ignore = names(v),
                "only" => c.only = names(v),
                // Detection is intentionally fixed; older or edited INI values cannot override it.
                "threshold" | "poll_ms" | "attack_ms" | "release_ms" => {}
                "fade_out_ms" => {
                    if let Ok(n) = v.parse::<u64>() {
                        c.fade_out_ms = n.min(10000);
                    }
                }
                "fade_in_ms" => {
                    if let Ok(n) = v.parse::<u64>() {
                        c.fade_in_ms = n.min(10000);
                    }
                }
                "duck_percent" => {
                    if let Ok(n) = v.parse::<u32>() {
                        c.duck_percent = n.min(100);
                    }
                }
                _ => {}
            }
        }
        // Old releases seeded these four wallpaper executables. Remove the complete
        // legacy preset on migration, retaining any other choices and deliberate subsets.
        const LEGACY_PRESET: [&str; 4] = [
            "frame-rust.exe",
            "frame-tools.exe",
            "frame-worker.exe",
            "frame-rust-worker.exe",
        ];
        if !new_ignore_list && LEGACY_PRESET.iter().all(|n| c.ignore.contains(*n)) {
            c.ignore.retain(|n| !LEGACY_PRESET.contains(&n.as_str()));
        }
        c
    }
    pub fn to_text(&self) -> String {
        let mode = match self.mode {
            Mode::FadePause => "fade_pause",
            Mode::FadeOnly => "fade_only",
            Mode::PauseOnly => "pause_only",
        };
        format!("enabled={}\nautoplay={}\nmode={}\nthreshold={}\npoll_ms={}\nattack_ms={}\nrelease_ms={}\nfade_out_ms={}\nfade_in_ms={}\nduck_percent={}\nignore_system={}\nignore_list_version=2\nignore={}\nonly={}\n",
            self.enabled,self.autoplay,mode,FIXED_PEAK,FIXED_POLL_MS,FIXED_ATTACK_MS,FIXED_QUIET_MS,self.fade_out_ms,self.fade_in_ms,self.duck_percent,self.ignore_system,list(&self.ignore),list(&self.only))
    }
    pub fn read(p: &Path) -> Self {
        fs::read_to_string(p)
            .map(|s| Self::from_text(&s))
            .unwrap_or_default()
    }
    pub fn save(&self, p: &Path) -> std::io::Result<()> {
        fs::write(p, self.to_text())
    }
    pub fn allows(&self, name: &str) -> bool {
        !self.ignore.contains(name) && (self.only.is_empty() || self.only.contains(name))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut c = Config::default();
        c.only = names("Chrome.exe, Game.exe");
        c.mode = Mode::PauseOnly;
        c.autoplay = true;
        assert_eq!(c, Config::from_text(&c.to_text()));
    }
    #[test]
    fn old_defaults_removed_and_custom_entries_preserved() {
        let c=Config::from_text("ignore=frame-rust.exe, frame-tools.exe, frame-worker.exe, frame-rust-worker.exe, telegram.exe");
        assert_eq!(c.ignore, names("telegram.exe"));
        assert!(c.allows("frame-worker.exe"));
        let custom = Config::from_text("ignore=frame-rust.exe,telegram.exe");
        assert_eq!(custom.ignore, names("frame-rust.exe,telegram.exe"));
        let mut deliberate = Config::default();
        deliberate.ignore =
            names("frame-rust.exe,frame-tools.exe,frame-worker.exe,frame-rust-worker.exe");
        assert_eq!(Config::from_text(&deliberate.to_text()), deliberate);
        assert!(Config::default().ignore.is_empty());
    }
    #[test]
    fn fixed_detection_matches_example_and_frame_tools_is_user_controlled() {
        let c = Config::default();
        assert_eq!(c, Config::from_text(include_str!("../settings.ini")));
        assert!(c.allows("frame-tools.exe"));
        assert!(c.allows("FRAME-TOOLS.EXE"));
        assert!(c.allows("frame-rust.exe"));
        let c = Config::from_text("ignore_list_version=2\nonly=frame-tools.exe\nignore=");
        assert!(c.allows("frame-tools.exe"));
        let c = Config::from_text("ignore_list_version=2\nignore=frame-tools.exe");
        assert!(!c.allows("frame-tools.exe"));
    }
    #[test]
    fn detection_cannot_be_overridden_by_old_or_edited_ini() {
        let c = Config::from_text(
            "threshold=0.8\npoll_ms=999\nattack_ms=600\nrelease_ms=5000\nfade_in_ms=42",
        );
        assert_eq!(
            (c.threshold, c.poll_ms, c.attack_ms, c.release_ms),
            (FIXED_PEAK, FIXED_POLL_MS, FIXED_ATTACK_MS, FIXED_QUIET_MS)
        );
        assert_eq!(c.fade_in_ms, 42);
    }
    #[test]
    fn validation() {
        let c=Config::from_text("threshold=NaN\npoll_ms=0\nduck_percent=200\nignore=chrome.exe\nonly=chrome.exe,game.exe");
        assert_eq!(c.poll_ms, 50);
        assert_eq!(c.duck_percent, 100);
        let z = Config::from_text(
            "threshold=0\nattack_ms=0\nrelease_ms=0\nfade_out_ms=0\nfade_in_ms=0\n",
        );
        assert_eq!(z.threshold, FIXED_PEAK);
        assert_eq!(z.release_ms, 0);
        assert!(!z.autoplay);
        assert!(!c.allows("chrome.exe"));
        assert!(c.allows("game.exe"));
        assert!(!c.allows("other.exe"));
    }
}
