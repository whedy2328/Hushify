#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
#[repr(u8)]
pub enum Lang {
    #[default]
    En,
    Ru,
    Uk,
    Ro,
    De,
    Fr,
    Es,
    It,
    Pt,
    Pl,
    Tr,
    Ja,
    Zh,
    Ko,
}
pub const LANGS: [Lang; 14] = [
    Lang::En,
    Lang::Ru,
    Lang::Uk,
    Lang::Ro,
    Lang::De,
    Lang::Fr,
    Lang::Es,
    Lang::It,
    Lang::Pt,
    Lang::Pl,
    Lang::Tr,
    Lang::Ja,
    Lang::Zh,
    Lang::Ko,
];
const CATALOG: &str = include_str!("../locales/catalog.txt");
impl Lang {
    pub fn from_code(s: &str) -> Self {
        LANGS
            .into_iter()
            .find(|l| l.code().eq_ignore_ascii_case(s.trim()))
            .unwrap_or_default()
    }
    pub fn from_windows(langid: u16) -> Self {
        match langid & 0x3ff {
            0x19 => Self::Ru,
            0x22 => Self::Uk,
            0x18 => Self::Ro,
            0x07 => Self::De,
            0x0c => Self::Fr,
            0x0a => Self::Es,
            0x10 => Self::It,
            0x16 => Self::Pt,
            0x15 => Self::Pl,
            0x1f => Self::Tr,
            0x11 => Self::Ja,
            0x04 => Self::Zh,
            0x12 => Self::Ko,
            _ => Self::En,
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ru => "ru",
            Self::Uk => "uk",
            Self::Ro => "ro",
            Self::De => "de",
            Self::Fr => "fr",
            Self::Es => "es",
            Self::It => "it",
            Self::Pt => "pt",
            Self::Pl => "pl",
            Self::Tr => "tr",
            Self::Ja => "ja",
            Self::Zh => "zh",
            Self::Ko => "ko",
        }
    }
    pub fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ru => "Русский",
            Self::Uk => "Українська",
            Self::Ro => "Română",
            Self::De => "Deutsch",
            Self::Fr => "Français",
            Self::Es => "Español",
            Self::It => "Italiano",
            Self::Pt => "Português",
            Self::Pl => "Polski",
            Self::Tr => "Türkçe",
            Self::Ja => "日本語",
            Self::Zh => "简体中文",
            Self::Ko => "한국어",
        }
    }
    pub fn text<'a>(self, en: &'a str, ru: &'a str) -> &'a str {
        if self == Self::Ru {
            return ru;
        }
        if self == Self::En {
            return en;
        }
        let column = self as usize - 1;
        CATALOG
            .lines()
            .filter(|l| !l.starts_with('#'))
            .find_map(|row| {
                let mut fields = row.split('|');
                (fields.next()? == en)
                    .then(|| fields.nth(column - 1))
                    .flatten()
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or(en)
    }
}
pub fn local_status(lang: Lang, status: &str) -> (String, String) {
    let (main, last) = status.split_once(" | Last: ").unwrap_or((status, "none"));
    let translated_error = main.strip_prefix("Audio backend error: ").map(|e| {
        format!(
            "{}: {e}",
            lang.text("Audio backend error", "Ошибка аудиодвижка")
        )
    });
    let label = match main {
        "Disabled" => lang.text("Disabled", "Выключено"),
        "Waiting for audio device" => {
            lang.text("Waiting for audio device", "Ожидание аудиоустройства")
        }
        "Waiting for Spotify" => lang.text("Waiting for Spotify", "Ожидание Spotify"),
        "Spotify paused" => lang.text("Spotify paused", "Spotify на паузе"),
        "Manual override" => lang.text("Manual override", "Ручное управление"),
        "Other audio detected" => lang.text("Other audio detected", "Обнаружен другой звук"),
        "Pause unavailable" => lang.text("Pause unavailable", "Пауза недоступна"),
        "Listening" => lang.text("Listening", "Отслеживание звука"),
        "Starting audio monitor..." => {
            lang.text("Starting audio monitor…", "Запуск аудиомонитора…")
        }
        "Settings saved." => lang.text("Settings saved", "Настройки сохранены"),
        _ => translated_error.as_deref().unwrap_or(main),
    };
    let last = if last == "none" {
        lang.text("none", "нет").to_string()
    } else {
        last.replace(
            "system sounds",
            lang.text("system sounds", "системные звуки"),
        )
    };
    (
        label.to_string(),
        format!(
            "{}: {last}",
            lang.text("Last trigger", "Последнее срабатывание")
        ),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_catalog_rows_complete_and_languages_roundtrip() {
        for row in CATALOG
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
        {
            assert_eq!(row.split('|').count(), 13);
        }
        for l in LANGS {
            assert_eq!(Lang::from_code(l.code()), l);
            assert!(!l.text("Apply", "Применить").is_empty());
        }
        assert_eq!(Lang::from_windows(0x0418), Lang::Ro);
        assert_eq!(Lang::from_windows(0x0419), Lang::Ru);
        assert_eq!(Lang::from_windows(0x0411), Lang::Ja);
        assert_eq!(Lang::from_windows(0x0439), Lang::En);
        assert_eq!(Lang::De.text("Apply", "Применить"), "Übernehmen");
    }
    #[test]
    fn status_translation_retains_process() {
        assert_eq!(
            local_status(Lang::Ru, "Listening | Last: zen.exe (19.3%)"),
            (
                "Отслеживание звука".into(),
                "Последнее срабатывание: zen.exe (19.3%)".into()
            )
        );
        assert_eq!(Lang::from_code("RU\n"), Lang::Ru);
    }
}
