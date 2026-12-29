# Hushify

Tiny Windows 10/11 Spotify audio priority, written in Rust. No web view, telemetry,
network calls, audio recording, Spotify login, admin privileges or extra runtime.

## Download

[Hushify v0.3.4 for Windows x64](dist/Hushify-v0.3.4-Windows-x64.zip)

**Updating:** exit the old version from its tray icon or via `stop.cmd`. Unzip the
new archive into the same folder; it contains `settings.example.ini` instead of
replacing your existing `settings.ini`. Launch `hushify.exe`. The app is unsigned.

## Features

- Windows 11-inspired dark native settings window, custom icon and notification-area tray.
- English/Russian switch in the header; language choice is saved separately.
- Hover over any control or numeric label for a bilingual explanation. Live amber warnings advise against extreme values without blocking them; red warnings identify invalid input before Apply.
- Aligned cards and supersampled switch/indicator edges without a graphics engine.
- Optional one-shot Spotify auto-play at Hushify startup (off by default).
- Close or Hide to tray keeps audio monitoring running. Click the tray icon to open
  settings; right-click and choose Exit to restore the audio and stop.
- Start with Windows is optional, applied immediately when you click Apply.
- Three modes: fade out, then pause (default); fade-only / duck; immediate pause.
- Smooth fade-out and fade-in, configurable remaining volume, minimum sound level,
  duration before interruption and quiet delay. Zero is supported for all detection/fade
  durations and threshold. Zero sensitivity still ignores absolute silence; non-zero
  settings are recommended to prevent rapid interruptions.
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
- **Подсказки:** наведите указатель на поле, название параметра или переключатель. Жёлтое предупреждение советует подходящее значение; красное означает недопустимый ввод.
- **Нулевые значения:** 0 мс = без задержки, 0% чувствительности = любой
  ненулевой сигнал. Для комфортного прослушивания рекомендуются ненулевые
  значения, например 0,5% и ожидание тишины 500 мс.
- **Фильтры:** если звук приглушается неожиданно, проверьте последнее
  срабатывание в панели состояния или Hushify.log и добавьте приложение
  в исключения. Серые примеры внутри пустых полей — только подсказки, а не реальные правила.




## Recommended fast profile / Рекомендованный быстрый профиль

| Setting / Параметр | Default |
|---|---:|
| Audio peak / Чувствительность | 0.5% |
| Sampling / Опрос | 75 ms |
| Minimum competing sound / Мин. звук | 75 ms |
| Quiet delay / Ожидание | 500 ms |
| Fade out / Затухание | 150 ms |
| Fade in / Возврат | 200 ms |
| Remaining volume / Остаток звука | 0% |

These are fast, practical starting values rather than measured end-to-end latency.
The Defaults button restores the numeric settings and sampling interval without
changing your mode, startup settings, or filters. Click Apply to save them.
Longer quiet delays can be useful for videos with silent gaps. Third-party
applications are never auto-excluded.

Кнопка «По умолчанию» загружает этот профиль без изменения режима и фильтров.
Ранее сохранённые значения не перезаписываются автоматически. При просмотре
видео длительную тишину можно настроить отдельно. Ни одно стороннее приложение не исключается автоматически.

## Frequent interruption guard / Частые прерывания

If one application causes eight completed short interruptions within a rolling
20-second window, Hushify offers a choice to exclude that app. Each interruption
must last no more than two seconds and the gap between cycles no more than two
seconds. Longer interruptions, longer gaps, or mixed causes reset the sequence.
The guard observes actual Spotify audio episodes, not continuous playback.
The user chooses Exclude or Not now; only Exclude changes the editable ignore
list. After either decision, prompts for that app are limited to once every
five minutes. When the main window is hidden, an optional native notification
and the tray menu expose the question without forcing a window open.

Если одно приложение вызовет восемь коротких прерываний за 20 секунд, Hushify
предложит добавить его в исключения. Длительность каждого цикла и пауза между
циклами должны быть не более двух секунд. Продолжительный звук, длинный перерыв
или разные приложения сбрасывают счётчик. Вы можете принять или отклонить
предложение; без согласия исключения не изменяются. Вопрос доступен и в трее.
