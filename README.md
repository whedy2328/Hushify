# Hushify · v1.0.0

**English** · [Русский](docs/README.ru.md) · [Українська](docs/README.uk.md) · [Română](docs/README.ro.md) · [Deutsch](docs/README.de.md) · [Français](docs/README.fr.md) · [Español](docs/README.es.md) · [Italiano](docs/README.it.md) · [Português](docs/README.pt.md) · [Polski](docs/README.pl.md) · [Türkçe](docs/README.tr.md) · [日本語](docs/README.ja.md) · [简体中文](docs/README.zh.md) · [한국어](docs/README.ko.md)

Lightweight native Windows utility written in Rust that automatically pauses Spotify when another app plays audio and resumes it when quiet. Features a minimal UI, app filters, tray controls, multilingual support and EcoQoS. No accounts, telemetry or extra runtimes.

## Download

[Hushify v1.0.0 for Windows x64](dist/Hushify-v1.0.0-Windows-x64.zip) (Windows 10/11)

Extract the archive into a writable folder and run `hushify.exe`. To update, exit the previous version using its tray menu, then replace the files. Your settings are preserved. The executable is unsigned.

The ZIP contains only the executable; icons and translations are embedded. Settings files are generated when you save preferences.

## Usage

- **Automatic pause:** enable it and click Apply. Hushify pauses local Spotify when an allowed app becomes audible and resumes only a pause it initiated. Spotify handles its own audio transitions.
- **Startup:** optionally start Hushify hidden in the Windows tray. Enable automatic Spotify playback separately; Hushify waits for the already-running Spotify app and does not launch it. Configure Spotify's own autostart in Spotify.
- **Filters:** enter executable names separated by commas. The ignore list takes precedence; an empty allowlist permits all other apps. Gray examples are not rules.
- **Frequent interruptions:** three pauses of the same app within one second open a topmost confirmation dialog; choose whether to add the app to exclusions. No automatic exclusions.
- **Language:** detected from the Windows interface language at first launch, with English fallback. The language menu in both windows supports 14 languages; manual choices are saved.
- **Quit:** use Exit in the window or tray. Closing the window keeps the monitor running.
- **Theme:** the interface and language menu automatically follow the Windows app light/dark setting.

Detection is fixed at 0.01% audio peak with 50 ms sampling and no extra attack or release wait. Actual response time depends on Windows/Spotify. Hushify requests EcoQoS and low CPU priority; use `hushify.exe --normal-priority` to troubleshoot latency under CPU contention.

Spotify desktop and Windows audio/media sessions must be available locally. Web Spotify and remote Spotify Connect are not supported. No audio is recorded, uploaded, or modified.

## Build

On Windows with Rust stable: `cargo test --locked` and `cargo build --locked --release`.
The [localization catalog](locales/catalog.txt) allows additional translations; keep the language table in `src/i18n.rs` in sync.
