use crate::config::{RECOMMENDED_ATTACK_MS, RECOMMENDED_PEAK, RECOMMENDED_QUIET_MS};
use crate::i18n::Lang;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Field {
    Peak,
    Attack,
    Quiet,
    FadeOut,
    FadeIn,
    Duck,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum Issue {
    #[default]
    Fine,
    Caution,
    Invalid,
}
pub const FIELDS: [Field; 6] = [
    Field::Peak,
    Field::Attack,
    Field::Quiet,
    Field::FadeOut,
    Field::FadeIn,
    Field::Duck,
];
impl Field {
    pub fn name(self, l: Lang) -> &'static str {
        match self {
            Self::Peak => l.text("Sensitivity", "Чувствительность"),
            Self::Attack => l.text("Minimum sound", "Мин. звук"),
            Self::Quiet => l.text("Quiet delay", "Ожидание"),
            Self::FadeOut => l.text("Fade out", "Затухание"),
            Self::FadeIn => l.text("Fade in", "Возврат"),
            Self::Duck => l.text("Duck volume", "Остаток звука"),
        }
    }
    pub fn check(self, text: &str) -> Issue {
        let text = text.trim();
        if self == Self::Peak {
            let Ok(value) = text.replace(',', ".").parse::<f32>() else {
                return Issue::Invalid;
            };
            if !value.is_finite() || !(0.0..=100.0).contains(&value) {
                return Issue::Invalid;
            }
            return if value < RECOMMENDED_PEAK * 100.0 || value >= 90.0 {
                Issue::Caution
            } else {
                Issue::Fine
            };
        }
        let Ok(value) = text.parse::<u64>() else {
            return Issue::Invalid;
        };
        let max = match self {
            Self::Quiet => 60000,
            Self::Duck => 100,
            _ => 10000,
        };
        if value > max {
            return Issue::Invalid;
        }
        let caution = match self {
            Self::Attack => value < RECOMMENDED_ATTACK_MS,
            Self::Quiet => value < RECOMMENDED_QUIET_MS,
            Self::FadeOut | Self::FadeIn => value == 0,
            Self::Duck => value == 100,
            _ => false,
        };
        if caution {
            Issue::Caution
        } else {
            Issue::Fine
        }
    }
    pub fn detail(self, issue: Issue, l: Lang) -> &'static str {
        match (self,issue){
            (Self::Peak,Issue::Invalid)=>l.text("Enter a number from 0 to 100%.","Введите число от 0 до 100%."),
            (Self::Quiet,Issue::Invalid)=>l.text("Enter a whole number from 0 to 60,000 ms.","Введите целое число от 0 до 60 000 мс."),
            (Self::Duck,Issue::Invalid)=>l.text("Enter a whole number from 0 to 100%.","Введите целое число от 0 до 100%."),
            (_,Issue::Invalid)=>l.text("Enter a whole number from 0 to 10,000 ms.","Введите целое число от 0 до 10 000 мс."),
            (Self::Peak,Issue::Caution)=>l.text("Very low or high sensitivity may cause false or missed triggers. Recommended: 0.5%.","Слишком низкий или высокий порог может дать ложные или пропущенные срабатывания. Рекомендуется: 0,5%."),
            (Self::Attack,Issue::Caution)=>l.text("Very short sounds may interrupt music. Recommended: 75 ms.","Короткие звуки могут прерывать музыку. Рекомендуется: 75 мс."),
            (Self::Quiet,Issue::Caution)=>l.text("Spotify may resume in every quiet gap. Recommended: 500 ms.","Spotify может возобновляться в каждой паузе. Рекомендуется: 500 мс."),
            (Self::FadeOut,Issue::Caution)=>l.text("Audio will cut off abruptly. Recommended: 150 ms.","Звук будет обрываться резко. Рекомендуется: 150 мс."),
            (Self::FadeIn,Issue::Caution)=>l.text("Audio will return abruptly. Recommended: 200 ms.","Звук вернётся резко. Рекомендуется: 200 мс."),
            (Self::Duck,Issue::Caution)=>l.text("100% keeps the original volume. Recommended: 0% for full muting.","100% сохраняет исходную громкость. Рекомендуется: 0% для полного приглушения."),
            (_,Issue::Fine)=>"",
        }
    }
}
pub fn choose(issues: [Issue; 6], preferred: Option<usize>) -> Option<usize> {
    // Invalid input is always visible, even if a different field has focus.
    for severity in [Issue::Invalid, Issue::Caution] {
        if preferred.is_some_and(|p| issues.get(p) == Some(&severity)) {
            return preferred;
        }
        if let Some(i) = issues.iter().position(|v| *v == severity) {
            return Some(i);
        }
    }
    None
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_are_not_flagged_as_risky() {
        let cfg = crate::config::Config::default();
        let values = [
            (cfg.threshold * 100.0).to_string(),
            cfg.attack_ms.to_string(),
            cfg.release_ms.to_string(),
            cfg.fade_out_ms.to_string(),
            cfg.fade_in_ms.to_string(),
            cfg.duck_percent.to_string(),
        ];
        for (f, v) in FIELDS.iter().zip(values.iter()) {
            assert_eq!(f.check(v), Issue::Fine, "{f:?}");
        }
    }
    #[test]
    fn zero_values_are_allowed_but_warn_when_risky() {
        for f in &FIELDS[..5] {
            assert_eq!(f.check("0"), Issue::Caution);
        }
        assert_eq!(Field::Duck.check("0"), Issue::Fine);
        assert_eq!(Field::Duck.check("100"), Issue::Caution);
    }
    #[test]
    fn live_input_checks_ranges_and_decimal_separator() {
        assert_eq!(Field::Peak.check("0,8"), Issue::Fine);
        assert_eq!(Field::Peak.check("0.1"), Issue::Caution);
        for value in ["", "abc", "NaN", "-1", "101"] {
            assert_eq!(Field::Peak.check(value), Issue::Invalid)
        }
        assert_eq!(Field::Quiet.check("60000"), Issue::Fine);
        assert_eq!(Field::Quiet.check("60001"), Issue::Invalid);
        assert_eq!(Field::Attack.check("1.2"), Issue::Invalid);
    }
    #[test]
    fn invalid_wins_and_focused_caution_prioritized() {
        let mut a = [Issue::Fine; 6];
        a[0] = Issue::Caution;
        a[2] = Issue::Caution;
        assert_eq!(choose(a, Some(2)), Some(2));
        a[3] = Issue::Invalid;
        assert_eq!(choose(a, Some(2)), Some(3));
        assert_eq!(choose([Issue::Fine; 6], None), None);
    }
}
