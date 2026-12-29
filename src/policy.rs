pub fn spotify_identity(name: &str, session: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let session = session.to_ascii_lowercase();
    name == "spotify.exe"
        || name == "spotify"
        || session.contains("spotifyab.spotifymusic")
        || session.contains("\\spotify.exe")
        || session.starts_with("spotify.exe")
        || session.starts_with("spotifyab.")
        || session.starts_with("spotify:")
}
pub fn should_pause(
    busy: bool,
    local_playback: bool,
    attempted: bool,
    manual_override: bool,
) -> bool {
    busy && local_playback && !attempted && !manual_override
}
pub fn should_resume(owned: bool, paused: bool) -> bool {
    owned && paused
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spotify_identity_handles_store_and_native_client() {
        assert!(spotify_identity("SPOTIFY.EXE", ""));
        assert!(spotify_identity(
            "backgroundtaskhost.exe",
            "SpotifyAB.SpotifyMusic_abc!Spotify"
        ));
        assert!(spotify_identity(
            "unknown.exe",
            r"C:\\Users\\Test\\Spotify\\Spotify.exe%session"
        ));
        assert!(!spotify_identity("chrome.exe", "chrome"));
    }
    #[test]
    fn only_pause_when_other_audio_and_local_spotify_is_active() {
        assert!(should_pause(true, true, false, false));
        assert!(!should_pause(false, true, false, false));
        assert!(!should_pause(true, false, false, false));
        assert!(!should_pause(true, true, true, false));
        assert!(!should_pause(true, true, false, true));
    }
    #[test]
    fn resume_requires_ownership_and_paused_state() {
        assert!(should_resume(true, true));
        assert!(!should_resume(false, true));
        assert!(!should_resume(true, false));
    }
}
