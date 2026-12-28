# Hushify

Tiny Windows 10/11 Spotify audio priority, written in Rust. No web view, telemetry,
network calls, audio recording, Spotify login, admin privileges or extra runtime.

## Download

[Hushify v0.2.0 for Windows x64](dist/Hushify-v0.2.0-Windows-x64.zip)

**Updating from 0.1.0:** run the old `stop.cmd` first and unmute Spotify in the
Windows volume mixer if the old version left it muted. Extract the new archive
into its own folder; launch `hushify.exe`. The app is unsigned.

## Features

- Native, lightweight settings window, with a custom icon and notification-area tray.
- Close or Hide to tray keeps audio monitoring running. Click the tray icon to open
  settings; right-click and choose Exit to restore the audio and stop.
- Start with Windows is optional, applied immediately when you click Apply.
- Three modes: fade out, then pause (default); fade-only / duck; immediate pause.
- Smooth fade-out and fade-in, configurable remaining volume, minimum sound level,
  duration before interruption and quiet delay.
- Include/ignore lists of process names; system sounds and Frame-Rust helpers are
  ignored by default. Edit the lists for your own apps.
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

Copy `target/release/hushify.exe`, `hushify.ico`, `settings.ini` and `stop.cmd`
into a writable folder. If an icon resource compiler is available, the executable
also has the custom embedded icon. Cross-builds can set `HUSHIFY_WINDRES` to a
compatible windres executable. The optional GitHub Actions workflow builds and
tests on Windows; private repositories require manual dispatch to use Actions minutes.
