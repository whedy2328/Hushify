use std::collections::HashSet;
use std::fs;
use std::path::Path;

// 1 unit = 0.001 percentage points; integer storage avoids rounding drift.
pub const DEFAULT_SENSITIVITY: u32 = 0; // any nonzero peak
pub const DEFAULT_MIN_SOUND_MS: u32 = 0;
pub const DEFAULT_QUIET_MS: u32 = 0;
pub const MAX_DELAY_MS: u32 = 600_000;
pub const POLL_MS: u32 = 50;
pub const DIAGNOSTIC_POLL_MS: u32 = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    pub autoplay: bool,
    pub auto_update: bool,
    pub diagnostics: bool,
    pub ignore: HashSet<String>,
    pub only: HashSet<String>,
    pub close_to_tray: bool,
    pub sensitivity: u32,
    pub min_sound_ms: u32,
    pub quiet_ms: u32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            autoplay: false,
            auto_update: false,
            diagnostics: false,
            ignore: HashSet::new(),
            only: HashSet::new(),
            close_to_tray: true,
            sensitivity: DEFAULT_SENSITIVITY,
            min_sound_ms: DEFAULT_MIN_SOUND_MS,
            quiet_ms: DEFAULT_QUIET_MS,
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
/// Keep existing draft entries while merging names chosen in the running-app picker.
pub fn merge_apps(draft: &str, chosen: impl IntoIterator<Item = String>) -> String {
    let mut result = names(draft);
    result.extend(chosen.into_iter().map(|n| n.to_ascii_lowercase()));
    list(&result)
}
pub fn search_apps(apps: &[String], query: &str) -> Vec<String> {
    let query = query.trim().to_ascii_lowercase();
    apps.iter()
        .filter(|n| n.to_ascii_lowercase().contains(&query))
        .cloned()
        .collect()
}
fn bool_value(s: &str) -> bool {
    matches!(s.to_ascii_lowercase().as_str(), "true" | "1" | "yes")
}
pub fn parse_sensitivity(s: &str) -> Option<u32> {
    let v: f64 = s.trim().replace(',', ".").parse().ok()?;
    (v.is_finite() && (0.0..=100.0).contains(&v)).then(|| (v * 1000.0).round() as u32)
}
pub fn sensitivity_text(value: u32) -> String {
    let mut s = format!("{:.3}", value as f64 / 1000.0);
    while s.ends_with('0') {
        s.pop();
    }
    if s.ends_with('.') {
        s.pop();
    }
    s
}
pub fn parse_delay(s: &str) -> Option<u32> {
    let value = s.trim().parse::<u32>().ok()?;
    (value <= MAX_DELAY_MS).then_some(value)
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
                "autoplay" => c.autoplay = bool_value(v),
                "auto_update" => c.auto_update = bool_value(v),
                "diagnostics" => c.diagnostics = bool_value(v),
                "close_to_tray" => c.close_to_tray = bool_value(v),
                "sensitivity_pct" => {
                    if let Some(n) = parse_sensitivity(v) {
                        c.sensitivity = n;
                    }
                }
                "min_sound_ms" => {
                    if let Some(n) = parse_delay(v) {
                        c.min_sound_ms = n;
                    }
                }
                "quiet_ms" => {
                    if let Some(n) = parse_delay(v) {
                        c.quiet_ms = n;
                    }
                }
                "ignore_list_version" => new_ignore_list = v == "2",
                "ignore" => c.ignore = names(v),
                "only" => c.only = names(v),
                // Old enable/system toggles and obsolete mode/volume/detector keys are ignored.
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
        format!("autoplay={}\nauto_update={}\ndiagnostics={}\nclose_to_tray={}\nsensitivity_pct={}\nmin_sound_ms={}\nquiet_ms={}\nignore_list_version=2\nignore={}\nonly={}\n",
            self.autoplay,self.auto_update,self.diagnostics,self.close_to_tray,sensitivity_text(self.sensitivity),self.min_sound_ms,self.quiet_ms,list(&self.ignore),list(&self.only))
    }
    pub fn read(p: &Path) -> Self {
        fs::read_to_string(p)
            .map(|s| Self::from_text(&s))
            .unwrap_or_default()
    }
    pub fn save(&self, p: &Path) -> std::io::Result<()> {
        fs::write(p, self.to_text())
    }
    pub fn detection_peak(&self) -> f32 {
        self.sensitivity as f32 / 100_000.0
    }
    pub fn allows(&self, name: &str) -> bool {
        !self.ignore.contains(name) && (self.only.is_empty() || self.only.contains(name))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn picker_merges_without_losing_manual_entries() {
        assert_eq!(
            merge_apps(
                "ZEN.EXE, custom.exe",
                ["zen.exe".into(), "Discord.EXE".into()]
            ),
            "custom.exe, discord.exe, zen.exe"
        );
        let apps = vec!["chrome.exe".into(), "discord.exe".into(), "zen.exe".into()];
        assert_eq!(search_apps(&apps, " CHROME "), vec!["chrome.exe"]);
        assert_eq!(search_apps(&apps, ""), apps);
    }
    #[test]
    fn auto_update_is_opt_in_and_persists() {
        assert!(!Config::default().auto_update);
        assert!(!Config::from_text("autoplay=true").auto_update);
        let c = Config::from_text("auto_update=true");
        assert!(c.auto_update);
        assert!(Config::from_text(&c.to_text()).auto_update);
    }
    #[test]
    fn legacy_config_migrates_without_losing_user_choices() {
        let c=Config::from_text("enabled=true\nautoplay=true\nmode=fade_only\nthreshold=1\npoll_ms=999\nfade_out_ms=3000\nignore_system=false\nignore_list_version=2\nignore=frame-tools.exe,telegram.exe\nonly=zen.exe");
        assert!(c.autoplay && c.close_to_tray);
        assert_eq!(c.sensitivity, DEFAULT_SENSITIVITY);
        assert_eq!(c.ignore, names("frame-tools.exe,telegram.exe"));
        assert_eq!(c.only, names("zen.exe"));
        let saved = c.to_text();
        for key in [
            "enabled=",
            "ignore_system=",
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

        let c = Config::default();
        assert_eq!(c.sensitivity, 0);
        assert!(!c.diagnostics);
        assert_eq!(c.detection_peak(), 0.0);
        assert_eq!(c.min_sound_ms, 0);
        assert_eq!(c.quiet_ms, 0);
        assert!(c.allows("frame-tools.exe") && c.allows("zen.exe"));
        assert_eq!(c, Config::from_text(include_str!("../settings.ini")));
    }
    #[test]
    fn diagnostic_opt_in_persists_but_is_off_for_legacy_files() {
        assert!(!Config::from_text("autoplay=true").diagnostics);
        let c = Config::from_text("diagnostics=true");
        assert!(c.diagnostics);
        assert!(Config::from_text(&c.to_text()).diagnostics);
    }
    #[test]
    fn detector_settings_roundtrip_and_reject_invalid_values() {
        let c = Config::from_text(
            "sensitivity_pct=0,125\nmin_sound_ms=250\nquiet_ms=0\nclose_to_tray=false",
        );
        assert_eq!(
            (c.sensitivity, c.min_sound_ms, c.quiet_ms, c.close_to_tray),
            (125, 250, 0, false)
        );
        assert_eq!(Config::from_text(&c.to_text()), c);
        assert_eq!(parse_sensitivity("0"), Some(0));
        assert_eq!(parse_sensitivity("100"), Some(100000));
        assert_eq!(parse_sensitivity("NaN"), None);
        assert_eq!(parse_sensitivity("-1"), None);
        assert_eq!(parse_delay("600001"), None);
        assert_eq!(
            Config::from_text("sensitivity_pct=nope\nmin_sound_ms=-1\nquiet_ms=oops"),
            Config::default()
        );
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
