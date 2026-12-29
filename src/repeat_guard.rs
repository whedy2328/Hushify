use std::collections::{HashMap, VecDeque};

pub const REQUIRED_PAUSES: usize = 4;
pub const BASE_WINDOW_MS: u64 = 2_000;
const CYCLE_SLACK_MS: u64 = 900;
const COOLDOWN_MS: u64 = 5 * 60_000;

/// Four pauses contain three intervals. The requested minimum-on and quiet delays
/// must fit in each interval, along with Windows media-control and polling jitter.
/// This is an upper bound, not a delay before showing the question.
pub fn adaptive_window_ms(min_sound_ms: u32, quiet_ms: u32) -> u64 {
    let cycle = u64::from(min_sound_ms) + u64::from(quiet_ms) + CYCLE_SLACK_MS;
    BASE_WINDOW_MS.max((REQUIRED_PAUSES as u64 - 1) * cycle)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notice {
    pub id: u64,
    pub app: String,
    pub cycles: usize,
    pub elapsed_ms: u64,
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
    // A long gap breaks the pattern even if the configured adaptive window is otherwise generous.
    pub fn record_pause(
        &mut self,
        app: &str,
        now: u64,
        min_sound_ms: u32,
        quiet_ms: u32,
        can_offer: bool,
    ) -> Option<Notice> {
        if !app.ends_with(".exe") {
            self.reset();
            return None;
        }
        let window = adaptive_window_ms(min_sound_ms, quiet_ms);
        let max_gap = window / (REQUIRED_PAUSES as u64 - 1);
        if self.app.as_deref() != Some(app) {
            self.reset();
            self.app = Some(app.to_string());
        }
        self.pauses.push_back(now);
        while self
            .pauses
            .front()
            .is_some_and(|first| now.saturating_sub(*first) > window)
            || self.pauses.len() > REQUIRED_PAUSES
        {
            self.pauses.pop_front();
        }
        self.offered
            .retain(|_, when| now.saturating_sub(*when) < COOLDOWN_MS);
        let elapsed_ms = now.saturating_sub(*self.pauses.front().unwrap_or(&now));
        let regular = self
            .pauses
            .iter()
            .zip(self.pauses.iter().skip(1))
            .all(|(a, b)| b.saturating_sub(*a) <= max_gap);
        if can_offer
            && self.pauses.len() >= REQUIRED_PAUSES
            && (elapsed_ms <= BASE_WINDOW_MS || regular)
            && !self.offered.contains_key(app)
        {
            self.next_id = self.next_id.wrapping_add(1).max(1);
            let notice = Notice {
                id: self.next_id,
                app: app.to_string(),
                cycles: self.pauses.len(),
                elapsed_ms,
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
    fn four_fast_pauses_prompt_immediately() {
        let mut g = RepeatGuard::default();
        for t in [0, 450, 1000] {
            assert!(g.record_pause("frame-tools.exe", t, 0, 100, true).is_none());
        }
        let n = g
            .record_pause("frame-tools.exe", 1800, 0, 100, true)
            .unwrap();
        assert_eq!((n.cycles, n.elapsed_ms), (4, 1800));
    }
    #[test]
    fn fast_window_accepts_uneven_intervals() {
        let mut g = RepeatGuard::default();
        for t in [0, 100, 1500] {
            assert!(g.record_pause("a.exe", t, 0, 100, true).is_none());
        }
        assert!(g.record_pause("a.exe", 1900, 0, 100, true).is_some());
    }
    #[test]
    fn default_catches_regular_repetition_at_three_second_boundary() {
        let mut g = RepeatGuard::default();
        assert_eq!(adaptive_window_ms(0, 100), 3000);
        for t in [0, 1000, 2000] {
            assert!(g.record_pause("a.exe", t, 0, 100, true).is_none());
        }
        assert!(g.record_pause("a.exe", 3000, 0, 100, true).is_some());
    }
    #[test]
    fn adapts_to_large_configured_delays() {
        let mut g = RepeatGuard::default();
        assert_eq!(adaptive_window_ms(2500, 1000), 13200);
        for t in [0, 4000, 8000] {
            assert!(g.record_pause("a.exe", t, 2500, 1000, true).is_none());
        }
        assert!(g.record_pause("a.exe", 12000, 2500, 1000, true).is_some());
    }
    #[test]
    fn slow_or_mixed_pauses_do_not_offer() {
        let mut g = RepeatGuard::default();
        for t in (0..10000).step_by(1001) {
            assert!(g.record_pause("browser.exe", t, 0, 100, true).is_none());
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
                    0,
                    100,
                    true
                )
                .is_none());
        }
    }
    #[test]
    fn one_long_gap_breaks_pattern() {
        let mut g = RepeatGuard::default();
        for t in [0, 100, 2500, 2600, 2700] {
            assert!(g.record_pause("a.exe", t, 0, 100, true).is_none());
        }
        assert!(g.record_pause("a.exe", 2800, 0, 100, true).is_some());
    }
    #[test]
    fn pending_and_cooldown_do_not_spam() {
        let mut g = RepeatGuard::default();
        for i in 0..6 {
            assert!(g.record_pause("a.exe", i * 100, 0, 100, false).is_none());
        }
        assert!(g.record_pause("a.exe", 600, 0, 100, true).is_some());
        for i in 0..10 {
            assert!(g
                .record_pause("a.exe", 1000 + i * 100, 0, 100, true)
                .is_none());
        }
        for t in [301000, 301100, 301200] {
            assert!(g.record_pause("a.exe", t, 0, 100, true).is_none());
        }
        assert!(g.record_pause("a.exe", 301300, 0, 100, true).is_some());
    }
}
