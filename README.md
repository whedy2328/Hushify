<p align="center">
  <img src="assets/hushify.svg" width="112" alt="Hushify logo">
</p>

# Hushify · v1.0.0

**English** · [Русский](docs/README.ru.md) · [Українська](docs/README.uk.md) · [Română](docs/README.ro.md) · [Deutsch](docs/README.de.md) · [Français](docs/README.fr.md) · [Español](docs/README.es.md) · [Italiano](docs/README.it.md) · [Português](docs/README.pt.md) · [Polski](docs/README.pl.md) · [Türkçe](docs/README.tr.md) · [日本語](docs/README.ja.md) · [简体中文](docs/README.zh.md) · [한국어](docs/README.ko.md)

Lightweight native Windows utility written in Rust that automatically pauses Spotify when another app plays audio and resumes it when quiet. Features a minimal UI, app filters, tray controls, multilingual support and EcoQoS. No accounts, telemetry or extra runtimes.

> [!NOTE]
> **Vibe-coded with AI.** Hushify was conceived, directed and tested by [whedy2328](https://github.com/whedy2328), and built with the help of **ChatGPT**.

## Download

[Hushify v1.0.0 for Windows x64](https://github.com/whedy2328/Hushify/releases/latest) (Windows 10/11)

Download `hushify.exe` to a writable folder and run it. For a manual replacement, exit the previous version using its tray menu, then replace the executable. Your settings are preserved. The executable is unsigned.

The EXE is self-contained; the icon and translations are embedded. Settings files are generated when you save preferences.

## Usage

- **Automatic pause:** Hushify automatically pauses local Spotify while it runs, ignores Windows system sounds, and resumes only a pause it initiated. Spotify handles its own audio transitions.
- **Startup:** optionally start Hushify hidden in the Windows tray. Enable automatic Spotify playback separately; Hushify waits until Spotify is started (even much later), retries until playback is ready, and never launches Spotify itself. Configure Spotify's own autostart in Spotify.
- **Filters:** enter executable names separated by commas. The ignore list takes precedence; an empty allowlist permits all other apps. Gray examples are not rules.
- **Choose apps:** click `+` next to either filter to search running executables and add multiple apps. You can still type names manually; Apply saves your selections.
- **Reset settings:** restores defaults after confirmation, including app filters and startup options, without deleting existing logs or changing the interface language.
- **Frequent interruptions:** Four rapid pauses caused by the same app open a topmost confirmation dialog immediately. The detection window adapts to timing settings. That app is temporarily ignored while you decide; no permanent exclusion is added without approval.
- **Language:** detected from the Windows interface language at first launch, with English fallback. The language menu in both windows supports 14 languages; manual choices are saved.
- **Quit:** Use Exit in the window or tray. With Close to tray enabled, X hides the window; otherwise X exits Hushify.
- **Theme:** the interface and menus automatically follow the Windows app light/dark setting.
- **Updates:** checks the official GitHub stable release once at startup and when requested through the Updates menu. A new version triggers a Windows notification. Automatic installation is off by default; when enabled, it downloads and verifies the GitHub asset SHA-256, then restarts Hushify when it is hidden or minimized. Public releases must contain a raw asset named `hushify.exe` and its GitHub SHA-256 digest. If there are no public releases, updates are unavailable.

Open Advanced settings to adjust sensitivity, minimum sound duration, quiet wait, and application filters. Defaults: 0% peak, 0 ms minimum sound, 0 ms quiet; samples every 50 ms. Actual response time depends on Windows/Spotify. Hushify requests EcoQoS and low CPU priority; use `hushify.exe --normal-priority` to troubleshoot latency under CPU contention.

Spotify desktop and Windows audio/media sessions must be available locally. Web Spotify and remote Spotify Connect are not supported. No audio is recorded, uploaded, or modified.

Diagnostic logging is off by default. Enable it in Advanced settings to capture local executable names, settings, audio peak measurements and media-control events at a target 20 ms interval. Logs are limited to two 8 MiB files, Hushify.log and Hushify.previous.log; use Open log, review the contents, and attach them voluntarily to an issue. No audio, track titles, URLs or full paths are recorded.

## Build

On Windows with Rust stable: `cargo test --locked` and `cargo build --locked --release`.
The [localization catalog](locales/catalog.txt) allows additional translations; keep the language table in `src/i18n.rs` in sync.

## License and privacy

[MIT license](LICENSE) · [Privacy](PRIVACY.md)
