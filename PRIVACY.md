# Privacy

Hushify runs locally on Windows. It inspects Windows audio-session state and process executable names to decide whether to pause or resume Spotify. The running-app picker reads executable names only when opened. Hushify does not record audio, collect track titles, require an account, or send telemetry.

Settings are stored locally next to the executable. Optional diagnostic logging is disabled by default; logs remain on the device unless you choose to share them. Existing logs can be reviewed and deleted manually.

Hushify checks GitHub Releases once when it starts and when you manually request a check. This HTTPS request exposes ordinary connection information (such as your IP address and the Hushify user agent) to GitHub. It downloads an update only when you confirm installation or enable automatic updates. Hushify does not send local app names, settings, or diagnostic logs to GitHub for update checks. See [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

To uninstall Hushify, turn off Start with Windows and apply the change if enabled, exit Hushify from its tray menu, then delete the executable and optionally the local settings and log files.
