use std::collections::{HashMap, VecDeque};

pub const REQUIRED_PAUSES: usize = 3;
pub const WINDOW_MS: u64 = 1000;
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
    pauses: VecDeque<u64>,
    offered: HashMap<String, u64>,
    next_id: u64,
}
impl RepeatGuard {
    pub fn reset(&mut self) {
        self.app = None;
        self.pauses.clear();
    }
    // Called only when a distinct targeted Spotify pause is accepted, not on every audio sample.
    pub fn record_pause(&mut self, app: &str, now: u64, can_offer: bool) -> Option<Notice> {
        if !app.ends_with(".exe") {
            self.reset();
            return None;
        }
        if self.app.as_deref() != Some(app) {
            self.reset();
            self.app = Some(app.to_string());
        }
        self.pauses.push_back(now);
        while self
            .pauses
            .front()
            .is_some_and(|first| now.saturating_sub(*first) > WINDOW_MS)
        {
            self.pauses.pop_front();
        }
        self.offered
            .retain(|_, when| now.saturating_sub(*when) < COOLDOWN_MS);
        if can_offer && self.pauses.len() >= REQUIRED_PAUSES && !self.offered.contains_key(app) {
            self.next_id = self.next_id.wrapping_add(1).max(1);
            let notice = Notice {
                id: self.next_id,
                app: app.to_string(),
                cycles: self.pauses.len(),
            };
            self.offered.insert(app.to_string(), now);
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
    fn three_in_one_second_inclusive() {
        let mut g = RepeatGuard::default();
        assert!(g.record_pause("frame-tools.exe", 0, true).is_none());
        assert!(g.record_pause("frame-tools.exe", 450, true).is_none());
        assert_eq!(
            g.record_pause("frame-tools.exe", 1000, true)
                .unwrap()
                .cycles,
            3
        );
    }
    #[test]
    fn slow_or_mixed_pauses_do_not_offer() {
        let mut g = RepeatGuard::default();
        for t in (0..10000).step_by(501) {
            assert!(g.record_pause("browser.exe", t, true).is_none());
        }
        for i in 0..15 {
            assert!(g
                .record_pause(
                    if i % 2 == 0 {
                        "browser.exe"
                    } else {
                        "game.exe"
                    },
                    20000 + i * 80,
                    true
                )
                .is_none());
        }
    }
    #[test]
    fn pending_and_cooldown_do_not_spam() {
        let mut g = RepeatGuard::default();
        for i in 0..6 {
            assert!(g.record_pause("a.exe", i * 100, false).is_none());
        }
        assert!(g.record_pause("a.exe", 600, true).is_some());
        for i in 0..10 {
            assert!(g.record_pause("a.exe", 1000 + i * 100, true).is_none());
        }
        for t in [301000, 301100] {
            assert!(g.record_pause("a.exe", t, true).is_none());
        }
        assert!(g.record_pause("a.exe", 301200, true).is_some());
    }
}
