#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)]
pub enum Lang {
    #[default]
    En,
    Ru,
}
impl Lang {
    pub fn from_code(s: &str) -> Self {
        if s.trim().eq_ignore_ascii_case("ru") {
            Self::Ru
        } else {
            Self::En
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Ru => "ru",
        }
    }
    pub fn text<'a>(self, en: &'a str, ru: &'a str) -> &'a str {
        if self == Self::Ru {
            ru
        } else {
            en
        }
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
        "Restoring volume" => lang.text("Restoring volume", "Восстановление громкости"),
        "Faded (pause unavailable)" => {
            lang.text("Faded (pause unavailable)", "Затухание (пауза недоступна)")
        }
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
    } else if lang == Lang::Ru {
        last.replace("system sounds", "системные звуки")
    } else {
        last.to_string()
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
