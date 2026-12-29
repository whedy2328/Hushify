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
            return if value.is_finite() && (0.0..=100.0).contains(&value) {
                Issue::Fine
            } else {
                Issue::Invalid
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
            Issue::Invalid
        } else {
            Issue::Fine
        }
    }
    pub fn detail(self, issue: Issue, l: Lang) -> &'static str {
        match (self, issue) {
            (Self::Peak, Issue::Invalid) => l.text(
                "Enter a number from 0 to 100%.",
                "Введите число от 0 до 100%.",
            ),
            (Self::Quiet, Issue::Invalid) => l.text(
                "Enter a whole number from 0 to 60,000 ms.",
                "Введите целое число от 0 до 60 000 мс.",
            ),
            (Self::Duck, Issue::Invalid) => l.text(
                "Enter a whole number from 0 to 100%.",
                "Введите целое число от 0 до 100%.",
            ),
            (_, Issue::Invalid) => l.text(
                "Enter a whole number from 0 to 10,000 ms.",
                "Введите целое число от 0 до 10 000 мс.",
            ),
            (_, Issue::Fine) => "",
        }
    }
}
pub fn choose(issues: [Issue; 6], preferred: Option<usize>) -> Option<usize> {
    if preferred.is_some_and(|p| issues.get(p) == Some(&Issue::Invalid)) {
        return preferred;
    }
    issues.iter().position(|v| *v == Issue::Invalid)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_and_editable_defaults_are_valid() {
        let c = crate::config::Config::default();
        let values = [
            (c.threshold * 100.0).to_string(),
            c.attack_ms.to_string(),
            c.release_ms.to_string(),
            c.fade_out_ms.to_string(),
            c.fade_in_ms.to_string(),
            c.duck_percent.to_string(),
        ];
        for (f, v) in FIELDS.iter().zip(values.iter()) {
            assert_eq!(f.check(v), Issue::Fine);
        }
    }
    #[test]
    fn zero_and_all_other_valid_values_are_not_flagged() {
        for f in FIELDS {
            assert_eq!(f.check("0"), Issue::Fine);
        }
        assert_eq!(Field::Duck.check("100"), Issue::Fine);
        assert_eq!(Field::Peak.check("0,01"), Issue::Fine);
    }
    #[test]
    fn invalid_numbers_and_focus_priority() {
        for value in ["", "abc", "NaN", "-1", "101"] {
            assert_eq!(Field::Duck.check(value), Issue::Invalid);
        }
        assert_eq!(Field::FadeOut.check("10001"), Issue::Invalid);
        assert_eq!(Field::FadeIn.check("1.2"), Issue::Invalid);
        let mut a = [Issue::Fine; 6];
        a[3] = Issue::Invalid;
        a[5] = Issue::Invalid;
        assert_eq!(choose(a, Some(5)), Some(5));
        assert_eq!(choose(a, None), Some(3));
    }
}
