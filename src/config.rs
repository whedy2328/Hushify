use std::collections::HashSet;
use std::fs;
use std::path::Path;

// Fixed instant detection. The OS audio sample/scheduler still determines actual latency.
pub const DETECTION_PEAK: f32 = 0.0001;
pub const POLL_MS: u32 = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub enabled: bool,
    pub autoplay: bool,
    pub ignore: HashSet<String>,
    pub only: HashSet<String>,
    pub ignore_system: bool,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            autoplay: false,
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
                "ignore_system" => c.ignore_system = bool_value(v),
                "ignore_list_version" => new_ignore_list = v == "2",
                "ignore" => c.ignore = names(v),
                "only" => c.only = names(v),
                // Old mode, volume, fade and detector keys are intentionally ignored.
                _ => {}
            }
        }
        const OLD_PRESET: [&str; 4] = [
            "frame-rust.exe",
            "frame-tools.exe",
            "frame-worker.exe",
            "frame-rust-worker.exe",
        ];
        if !new_ignore_list && OLD_PRESET.iter().all(|n| c.ignore.contains(*n)) {
            c.ignore.retain(|n| !OLD_PRESET.contains(&n.as_str()));
        }
        c
    }
    pub fn to_text(&self) -> String {
        format!("enabled={}\nautoplay={}\nignore_system={}\nignore_list_version=2\nignore={}\nonly={}\n",self.enabled,self.autoplay,self.ignore_system,list(&self.ignore),list(&self.only))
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
    fn legacy_config_migrates_without_losing_user_choices() {
        let c=Config::from_text("enabled=true\nautoplay=true\nmode=fade_only\nthreshold=1\npoll_ms=999\nfade_out_ms=3000\nignore_system=false\nignore_list_version=2\nignore=frame-tools.exe,telegram.exe\nonly=zen.exe");
        assert!(c.enabled && c.autoplay && !c.ignore_system);
        assert_eq!(c.ignore, names("frame-tools.exe,telegram.exe"));
        assert_eq!(c.only, names("zen.exe"));
        let saved = c.to_text();
        for key in [
            "mode=",
            "threshold=",
            "poll_ms=",
            "fade_out_ms=",
            "duck_percent=",
        ] {
            assert!(!saved.contains(key));
        }
        assert_eq!(Config::from_text(&saved), c);
    }
    #[test]
    fn no_third_party_excluded_by_default() {
        assert_eq!(POLL_MS, 50);
        assert_eq!(DETECTION_PEAK, 0.0001);
        let c = Config::default();
        assert!(c.allows("frame-tools.exe") && c.allows("zen.exe"));
        assert_eq!(c, Config::from_text(include_str!("../settings.ini")));
    }
    #[test]
    fn ignore_overrides_allowlist() {
        let c = Config::from_text("ignore=chrome.exe\nonly=chrome.exe,zen.exe");
        assert!(!c.allows("chrome.exe"));
        assert!(c.allows("zen.exe"));
        assert!(!c.allows("discord.exe"));
    }
    #[test]
    fn original_stock_preset_is_removed_but_custom_entries_remain() {
        let c=Config::from_text("ignore=frame-tools.exe,frame-worker.exe,frame-rust.exe,frame-rust-worker.exe,discord.exe");
        assert_eq!(c.ignore, names("discord.exe"));
        let c = Config::from_text("ignore_list_version=2\nignore=frame-tools.exe");
        assert!(!c.allows("frame-tools.exe"));
    }
}
