# Hushify v1.0.0

Development build of the lightweight, native Windows Spotify auto-pause utility. A final release will be published after testing.

- Automatically pauses the local Spotify desktop app on competing audio and resumes only its own pause.
- No artificial volume changes, web view, accounts, telemetry or audio capture.
- Compact Win11-inspired UI, tray, optional Windows startup and optional playback of an already-running Spotify session.
- Efficient local Windows media control, EcoQoS and adjustable low-latency detection.
- Four actual rapid pauses by the same app trigger an immediate exclusion prompt; the time window adapts to detection settings. The suspect app is ignored only while the prompt is pending; unrelated audio monitoring continues.
- Topmost dark confirmation dialog with its own language selector; automatic Windows UI language selection and 14 interface translations.
- Compact window with expandable advanced settings: sensitivity (0%), minimum sound (0 ms), quiet wait (0 ms), and app filters. Windows system sounds are always excluded; automatic pause is active while Hushify runs.
- Opt-in local diagnostic logging (off by default), with 20 ms target polling, detailed decision/meter events, bounded rotation and an Open log button for voluntary issue reports.
- Close-to-tray toggle changes the X button between hiding the window and quitting.
- Native light and dark themes follow Windows app settings; the native rounded language menu includes a separate system-language row in both windows.
- A translated hint explains optional Spotify auto-start in Spotify’s own settings.
- Self-contained portable EXE with embedded icon and translations; no archive or additional files required.
- Windows file properties include Hushify product name, description, file and product versions.
- English README and 13 translated README files. Existing user filters and preferences are migrated.

Windows 10/11 x64. Download and run hushify.exe from a writable folder. Exit the old version via its tray menu before updating. This executable is unsigned.
