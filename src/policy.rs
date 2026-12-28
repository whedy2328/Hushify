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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ownership {
    #[default]
    Free,
    Owned,
    Override,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None(Ownership),
    Mute,
    Restore,
}

pub fn decide(busy: bool, owner: Ownership, is_muted: bool) -> Action {
    use Action::*;
    use Ownership::*;
    match (busy, owner, is_muted) {
        (false, Owned, true) => Restore,
        (false, _, _) => None(Free),
        (true, Owned, false) => None(Override),
        (true, Owned, true) => None(Owned),
        (true, Override, _) | (true, Free, true) => None(Override),
        (true, Free, false) => Mute,
    }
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
    fn never_restore_preexisting_mute_or_override() {
        assert_eq!(
            decide(true, Ownership::Free, true),
            Action::None(Ownership::Override)
        );
        assert_eq!(
            decide(false, Ownership::Override, true),
            Action::None(Ownership::Free)
        );
        assert_eq!(
            decide(true, Ownership::Owned, false),
            Action::None(Ownership::Override)
        );
        assert_eq!(
            decide(true, Ownership::Override, false),
            Action::None(Ownership::Override)
        );
    }
    #[test]
    fn restore_only_owned_mutes() {
        assert_eq!(decide(true, Ownership::Free, false), Action::Mute);
        assert_eq!(decide(false, Ownership::Owned, true), Action::Restore);
        assert_eq!(
            decide(false, Ownership::Free, true),
            Action::None(Ownership::Free)
        );
    }
}
