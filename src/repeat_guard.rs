use std::collections::{HashMap, VecDeque};

pub const REQUIRED_CYCLES: usize = 8;
pub const WINDOW_MS: u64 = 20_000;
pub const MAX_CYCLE_MS: u64 = 2_000;
pub const MAX_GAP_MS: u64 = 2_000;
const COOLDOWN_MS: u64 = 5 * 60_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notice {
    pub id: u64,
    pub app: String,
    pub cycles: usize,
}

#[derive(Default)]
pub struct RepeatGuard {
    app: Option<String>,
    cycles: VecDeque<(u64, u64)>,
    offered: HashMap<String, u64>,
    next_id: u64,
}
impl RepeatGuard {
    pub fn reset(&mut self) {
        self.app = None;
        self.cycles.clear();
    }
    // A cycle must be a completed brief interruption of actual Spotify playback.
    pub fn complete(&mut self, app: &str, start: u64, end: u64, can_offer: bool) -> Option<Notice> {
        if !app.ends_with(".exe") || end < start || end - start > MAX_CYCLE_MS {
            self.reset();
            return None;
        }
        if self.app.as_deref() != Some(app)
            || self
                .cycles
                .back()
                .is_some_and(|(_, last_end)| start.saturating_sub(*last_end) > MAX_GAP_MS)
        {
            self.reset();
            self.app = Some(app.to_string());
        }
        self.cycles.push_back((start, end));
        while self
            .cycles
            .front()
            .is_some_and(|(first, _)| end.saturating_sub(*first) > WINDOW_MS)
        {
            self.cycles.pop_front();
        }
        self.offered
            .retain(|_, when| end.saturating_sub(*when) < COOLDOWN_MS);
        if can_offer && self.cycles.len() >= REQUIRED_CYCLES && !self.offered.contains_key(app) {
            self.next_id = self.next_id.wrapping_add(1).max(1);
            let notice = Notice {
                id: self.next_id,
                app: app.to_string(),
                cycles: self.cycles.len(),
            };
            self.offered.insert(app.to_string(), end);
            self.reset();
            return Some(notice);
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_sustained_rapid_repeat_offers_once() {
        let mut g = RepeatGuard::default();
        for i in 0..7 {
            assert!(g
                .complete("frame-tools.exe", i * 1500, i * 1500 + 800, true)
                .is_none());
        }
        let n = g.complete("frame-tools.exe", 10500, 11300, true).unwrap();
        assert_eq!(n.cycles, 8);
        for i in 0..10 {
            assert!(g
                .complete("frame-tools.exe", 12000 + i * 1500, 12800 + i * 1500, true)
                .is_none());
        }
        for i in 0..7 {
            assert!(g
                .complete(
                    "frame-tools.exe",
                    320000 + i * 1500,
                    320800 + i * 1500,
                    true
                )
                .is_none());
        }
        assert!(g
            .complete("frame-tools.exe", 330500, 331300, true)
            .is_some());
    }
    #[test]
    fn real_videos_long_gaps_and_mixed_apps_do_not_offer() {
        let mut g = RepeatGuard::default();
        for i in 0..12 {
            assert!(g
                .complete("browser.exe", i * 6000, i * 6000 + 4000, true)
                .is_none());
        }
        for i in 0..12 {
            assert!(g
                .complete("browser.exe", 100000 + i * 5000, 100800 + i * 5000, true)
                .is_none());
        }
        for i in 0..12 {
            assert!(g
                .complete(
                    if i % 2 == 0 {
                        "browser.exe"
                    } else {
                        "game.exe"
                    },
                    200000 + i * 1000,
                    200800 + i * 1000,
                    true
                )
                .is_none());
        }
    }
    #[test]
    fn pending_notice_prevents_additional_offer() {
        let mut g = RepeatGuard::default();
        for i in 0..20 {
            assert!(g
                .complete("browser.exe", i * 900, i * 900 + 400, false)
                .is_none());
        }
        assert!(g.complete("browser.exe", 18000, 18400, true).is_some());
    }
}
