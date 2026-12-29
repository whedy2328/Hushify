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
            return if value < 0.5 || value >= 90.0 {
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
            Self::Attack => value < 100,
            Self::Quiet => value < 500,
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
            (Self::Peak,Issue::Caution)=>l.text("Very low or high sensitivity may cause false or missed triggers. Try 0.5–1%.","Слишком низкий или высокий порог может дать ложные или пропущенные срабатывания. Попробуйте 0,5–1%."),
            (Self::Attack,Issue::Caution)=>l.text("Very short sounds may interrupt music. Try 200–300 ms.","Короткие звуки могут прерывать музыку. Попробуйте 200–300 мс."),
            (Self::Quiet,Issue::Caution)=>l.text("Spotify may resume in every quiet gap. Try 800–1500 ms.","Spotify может возобновляться в каждой паузе. Попробуйте 800–1500 мс."),
            (Self::FadeOut,Issue::Caution)=>l.text("Audio will cut off abruptly. Try 200–500 ms.","Звук будет обрываться резко. Попробуйте 200–500 мс."),
            (Self::FadeIn,Issue::Caution)=>l.text("Audio will return abruptly. Try 200–650 ms.","Звук вернётся резко. Попробуйте 200–650 мс."),
            (Self::Duck,Issue::Caution)=>l.text("100% keeps the original volume, so Fade only will have no audible effect.","100% сохраняет исходную громкость, поэтому затухание не будет слышно."),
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
