# Hushify

A tiny, local Windows 10/11 utility that gives other audio apps priority over Spotify.

- Mutes Spotify's Windows audio session when other audible applications play.
- Restores only mutes it applied after 2 seconds of quiet.
- Does not change the Spotify volume slider, pause tracks, access your Spotify account or capture audio.
- Ignores Windows system sounds and optional application exclusions.
- No web view, telemetry, network calls, admin privileges or extra runtime.

## Run

Download and extract [Hushify v0.1.0 for Windows x64](dist/Hushify-v0.1.0-Windows-x64.zip) (or build from source). Run
`hushify.exe` once. It runs quietly in the background. Launching twice has no effect.
To stop **and restore Spotify**, run `stop.cmd` from the same directory.
Keep the files together. No automatic startup is installed.

For automatic startup, press Win+R, enter `shell:startup`, and create a shortcut to the
EXE in the folder that opens. Remove that shortcut to disable automatic startup.

Edit the included `settings.ini` and restart the utility if you want to configure
sensitivity, minimum sound duration, resume delay, polling interval, or ignored
executable names. The optional local startup/shutdown log is `Hushify.log`.

The utility is for the local Spotify desktop application (`Spotify.exe`).
Spotify's web player, casting/Connect to remote devices, and unknown or
inaccessible processes are not supported. It detects actual audible sessions rather
than window focus; short sounds below the configured duration may be missed.
Device enumeration refreshes every 3 seconds. Audio is never recorded or saved.

## Important behavior

While other audio is playing, manually unmuting Spotify in the Windows volume mixer
overrides this interruption. The program respects mutes that existed before it took
control. Windows cannot distinguish a manual mute request while a session is already
muted. If Windows forcibly terminates the program (for example via Task Manager),
the audio session may remain muted; use the Windows volume mixer to unmute Spotify.
Always use `stop.cmd` for normal shutdown.

## Build and tests

Install Rust stable on Windows:

```powershell
cargo test --locked
cargo build --locked --release
```

The executable is `target/release/hushify.exe`. Copy the settings and stop script
alongside it. The optional GitHub Actions workflow builds the portable package on Windows. Automatic builds run on public repositories; for private repositories, run it manually if you want to use Actions minutes.
This initial version needs real-world testing on Windows with Spotify and other audio applications.
