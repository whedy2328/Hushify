# Hushify

Tiny Windows 10/11 Spotify auto-pause, written in Rust. No web view, telemetry,
network calls, audio recording, Spotify login, admin privileges or extra runtime.

## Download

[Hushify v0.4.0 for Windows x64](dist/Hushify-v0.4.0-Windows-x64.zip)

**Updating:** exit the old version via its tray menu or `stop.cmd`, then extract
the new ZIP into the same folder and run `hushify.exe`. The package does not
replace your existing settings.ini. Settings from older versions are migrated:
the playback modes, artificial fades and volume changes are obsolete. If a
force-killed older version left Spotify's mixer volume lowered, restore it once
in the Windows mixer.

## Features

- Automatically pauses the local Spotify desktop app when an allowed program
  becomes audible. Resumes only playback paused by Hushify.
- Spotify manages its own pause/resume audio transitions. Hushify does not
  set the Windows mixer volume or mute state.
- Fixed detection: 0.01% audio peak, 50 ms audio sampling, no additional
  attack or release delay. Actual timing depends on Windows and Spotify.
- Compact dark native interface, system tray icon, English/Russian switch,
  startup option, optional Spotify playback on Hushify's next launch.
- Application include/ignore filters with gray example text. Windows system
  sounds can be ignored. No automatic third-party app exclusions.
- Low-priority execution and EcoQoS are requested on launch, with API results
  recorded in Hushify.log. To troubleshoot under CPU saturation, run
  `hushify.exe --normal-priority`.
- Frequent interruption guard: after eight short consecutive pause/resume
  cycles in 20 seconds (cycles and gaps at most 2 seconds), Hushify opens a
  topmost confirmation dialog and requests taskbar flashing. The user can
  accept an editable exception or decline. No app is excluded without consent;
  no repeat question about that app for at least five minutes.
  Windows may limit focus changes in some exclusive fullscreen applications.

## Usage

Run the executable and click Apply after changing settings. Close the window or
Hide to tray to keep monitoring. The tray Exit action or stop.cmd releases
Hushify's own pause and stops the application. Only playback it paused is eligible
for automatic resume. Manual pauses and manual resume overrides are respected
as far as the Windows media APIs expose them.

The Spotify desktop application must have a local Windows media session. Browser
Spotify and remote Spotify Connect playback are not supported. If the Windows
media control is unavailable, Hushify does not send an untargeted media key.
Task Manager's Efficiency mode display and the exact behavior of the native
window should be verified on a real Windows desktop.

## Build

On Windows with Rust stable:

```powershell
cargo test --locked
cargo build --locked --release
```

Copy `target/release/hushify.exe`, `hushify.ico` and `stop.cmd` to a writable
folder. If available, the resource compiler embeds the icon and Windows
common-controls manifest. Cross builds may use `HUSHIFY_WINDRES`. Private
GitHub repositories can manually dispatch the optional Windows CI workflow.

## Русский

Hushify ставит Spotify на паузу при звуке других программ и продолжает
только музыку, которую остановила сама. Затухание Spotify происходит
нативно: Hushify больше не изменяет громкость в микшере Windows.
Обнаружение фиксировано: 0,01%, опрос каждые 50 мс, без дополнительных задержек.

- EN/RU переключает язык. «Применить» сохраняет пользовательские настройки.
- Автозапуск Windows открывает Hushify в трее. Автовоспроизведение Spotify —
  отдельная опция, по умолчанию выключена.
- «Исключить приложения» и «Только эти приложения» содержат реальные правила,
  а серые примеры ничего не меняют. Исключения имеют приоритет.
- При восьми коротких последовательных циклах за 20 секунд Hushify
  показывает вопрос поверх окон. Можно добавить причинное приложение в
  исключения или отказаться; решение сохраняется только после согласия.
- «Свернуть» оставляет мониторинг включённым. «Выход» или stop.cmd
  прекращает мониторинг и освобождает собственную паузу.
- EcoQoS и низкий приоритет запрашиваются автоматически. При полной загрузке
  CPU реакция может замедлиться; `hushify.exe --normal-priority` отключает
  запросы для диагностики.
- Обновление сохраняет фильтры, язык, автозапуск и автовоспроизведение.
  Старые поля искусственного затухания больше не используются.
