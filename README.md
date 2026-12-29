# Hushify

Tiny Windows 10/11 Spotify audio priority, written in Rust. No web view, telemetry,
network calls, audio recording, Spotify login, admin privileges or extra runtime.

## Download

[Hushify v0.3.5 for Windows x64](dist/Hushify-v0.3.5-Windows-x64.zip)

**Updating:** exit the old version from its tray icon or via `stop.cmd`. Unzip the
new archive into the same folder; it contains `settings.example.ini` instead of
replacing your existing `settings.ini`. Launch `hushify.exe`. The app is unsigned.

## Features

- Windows 11-inspired dark native settings window, custom icon and notification-area tray.
- English/Russian switch in the header; language choice is saved separately.
- Hover over any control or numeric label for a bilingual explanation. Invalid input is indicated in red before Apply; valid values (including zero) have no warning.
- Aligned cards and supersampled switch/indicator edges without a graphics engine.
- Optional one-shot Spotify auto-play at Hushify startup (off by default).
- Close or Hide to tray keeps audio monitoring running. Click the tray icon to open
  settings; right-click and choose Exit to restore the audio and stop.
- Start with Windows is optional, applied immediately when you click Apply.
- Three modes: fade out, then pause (default); fade-only / duck; immediate pause.
- Fixed audio detection at 0.01% peak, no additional attack or quiet delay, and 50 ms audio sampling. Fade-out, fade-in and remaining volume are configurable. Zero fade duration is valid.
- Include/ignore lists of process names; system sounds are ignored by default. Editable application filters begin empty, with gray examples that are not actual rules. Older full wallpaper presets are removed automatically while custom exclusions are preserved. No third-party executable is excluded automatically. A repeated-interruption guard can suggest adding one to your editable ignore list.
- Detects desktop Spotify using both the executable and audio session identifiers,
  and excludes Spotify-related sessions from competing audio detection.
- Status displays the last competing application. Hushify.log records triggers and
  whether Windows accepted the pause request, useful for troubleshooting.

## How to use

1. Play music in the local Spotify desktop app.
2. Launch Hushify and select your preferred action and settings. Click **Apply**.
3. Play sound in another allowed application. Hushify fades Spotify down; in Fade +
   Pause mode, it sends a targeted pause through Windows media controls when the
   fade completes, then resumes after the configured quiet delay and fades back in.
4. To stop or update safely, use **Exit Hushify**, the tray's Exit menu, or `stop.cmd`.

If it triggers unexpectedly, check the last application shown in the status or
`Hushify.log`, then add its executable name to Ignore apps. System notifications
are excluded when the Windows system-sound checkbox is on; notifications generated
by other apps may require an exclusion or a higher level/minimum duration.

Settings are stored in the `settings.ini` next to the executable. Apply saves them
and updates the running monitor. Enable Start with Windows to add this exact
executable to the current user's Windows startup registry; uncheck and Apply to
remove that entry. If you move the folder, re-enable startup from its new path.

Enable Play Spotify on next launch and click Apply to opt in: on the next Hushify
start it will try to open Spotify and start/resume its last available playback,
waiting up to one minute if competing audio is active or the media session is not ready.
This uses Spotify-specific local Windows media controls; it cannot select a new playlist
or guarantee playback if Spotify has no previous music queue. This is a one-shot action,
not a forced resume loop. Disable automatic audio priority if you want the startup
playback without the competing-audio check.

### Limitations

This operates on local Windows audio sessions (Spotify desktop, not the web player
or Spotify Connect playback on another device). If Windows media controls do not
expose a Spotify session, Fade + Pause mode falls back to fading, and Pause-only mode
does not send a generic media key to another app. Manual mixer volume changes and
manual resume are respected as far as the Windows APIs expose them. Only playback
paused by Hushify is eligible for automatic resume.

Use the tray Exit action for normal shutdown: force-killing during a fade may
leave Spotify at its lowered Windows mixer volume. Restore it manually if necessary.
This is an early build. Actual Spotify/Windows audio behavior, screen rendering,
and resource consumption must be verified on a real Windows desktop.

## Build from source

Requires Rust stable and Windows 10/11. Run:

```powershell
cargo test --locked
cargo build --locked --release
```

Copy `target/release/hushify.exe`, `hushify.ico` and `stop.cmd`
into a writable folder. If an icon resource compiler is available, the executable
also has the custom embedded icon. Cross-builds can set `HUSHIFY_WINDRES` to a
compatible windres executable. The optional GitHub Actions workflow builds and
tests on Windows; private repositories require manual dispatch to use Actions minutes.


## Русский

Hushify автоматически снижает громкость Spotify при появлении звука других
приложений и при необходимости ставит музыку на паузу. Вверху окна можно
переключить EN/RU, изменения языка сохраняются автоматически.

- **Обновление:** завершите предыдущую версию через трей или `stop.cmd`, затем
  распакуйте ZIP в прежнюю папку. Ваш `settings.ini` не будет перезаписан.
- **Автовоспроизведение:** включите отдельный переключатель и нажмите
  «Применить». При следующем запуске Hushify попробует открыть Spotify и
  продолжить последний доступный трек; эта функция выключена по умолчанию.
- **Подсказки:** наведите указатель на поле, название параметра или переключатель. Красная индикация означает недопустимый ввод.
- **Обнаружение:** фиксированные 0,01%, 0 мс, 0 мс; справа можно менять переходы. Ноль — допустимое значение.
- **Фильтры:** если звук приглушается неожиданно, проверьте последнее
  срабатывание в панели состояния или Hushify.log и добавьте приложение
  в исключения. Серые примеры внутри пустых полей — только подсказки, а не реальные правила.




## Fixed detection and editable transitions / Фиксированное обнаружение и переходы

| Setting / Параметр | Value / Значение |
|---|---:|
| Audio peak / Чувствительность (fixed) | 0.01% |
| Sampling / Опрос (fixed) | 50 ms |
| Minimum competing sound / Мин. звук (fixed) | 0 ms |
| Quiet delay / Ожидание (fixed) | 0 ms |
| Fade out / Затухание (default) | 200 ms |
| Fade in / Возврат (default) | 200 ms |
| Remaining volume / Остаток звука (default) | 0% |

Detection follows the fixed profile above; changes to these four keys in an old
or edited INI are ignored. The Defaults button resets only the three transition
settings on the right, and preserves filters, playback mode and startup choices.
Actual reaction time includes Windows audio sampling and OS scheduling.

Обнаружение фиксировано; изменения этих параметров в settings.ini игнорируются.
Кнопка «По умолчанию» сбрасывает только три настройки переходов справа.
Красная индикация предупреждает только о недопустимом вводе.

## Frequent interruption guard / Частые прерывания

If one application causes eight completed short interruptions within a rolling
20-second window, Hushify offers a choice to exclude that app. Each interruption
must last no more than two seconds and the gap between cycles no more than two
seconds. Longer interruptions, longer gaps, or mixed causes reset the sequence.
The guard observes actual Spotify audio episodes, not continuous playback.
The user chooses Exclude or Not now; only Exclude changes the editable ignore
list. After either decision, prompts for that app are limited to once every
five minutes. When the guard triggers, Hushify restores the main window from the tray, requests foreground focus and taskbar flashing, and presents a topmost Windows confirmation dialog. Windows may limit focus changes in some exclusive fullscreen applications.

Если одно приложение вызовет восемь коротких прерываний за 20 секунд, Hushify
предложит добавить его в исключения. Длительность каждого цикла и пауза между
циклами должны быть не более двух секунд. Продолжительный звук, длинный перерыв
или разные приложения сбрасывают счётчик. Вы можете принять или отклонить
предложение; без согласия исключения не изменяются. При срабатывании окно Hushify восстанавливается из трея, мигает на панели задач и открывает диалог поверх окон.


## Windows efficiency mode

At startup Hushify requests EcoQoS execution-speed throttling and the low/idle
CPU priority for its own process. The startup log records Windows API results
and readback when available. It does not change Spotify or other applications'
priority; it does not request timer-resolution throttling. On Windows 11,
Task Manager may show the Efficiency mode leaf. Under heavy CPU contention,
low priority may increase audio monitoring delay; launch with
`hushify.exe --normal-priority` to skip both requests for troubleshooting.

При запуске Hushify запрашивает EcoQoS и низкий приоритет своего процесса.
Результаты Windows API фиксируются в Hushify.log. При полной загрузке CPU
реакция может стать медленнее; для проверки можно запустить
`hushify.exe --normal-priority`, чтобы не включать этот режим.
