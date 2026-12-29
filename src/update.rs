use serde_json::Value;
use sha2::{Digest, Sha256};

const REPO: &str = "whedy2328/Hushify";
const MAX_EXE: usize = 20 * 1024 * 1024;
#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    url: String,
    digest: String,
    size: usize,
}
#[derive(Debug)]
pub enum Check {
    NoRelease,
    Current,
    Available(Release),
}

fn version(s: &str) -> Option<[u32; 3]> {
    let mut parts = s.strip_prefix('v').unwrap_or(s).split('.');
    let values = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(values)
}

fn parse_release(body: &[u8], current: &str) -> Result<Check, &'static str> {
    let value: Value = serde_json::from_slice(body).map_err(|_| "invalid release metadata")?;
    if value["draft"].as_bool() != Some(false) || value["prerelease"].as_bool() != Some(false) {
        return Err("not a stable release");
    }
    let tag = value["tag_name"]
        .as_str()
        .ok_or("missing release version")?;
    let latest = version(tag).ok_or("invalid release version")?;
    if latest <= version(current).ok_or("invalid installed version")? {
        return Ok(Check::Current);
    }
    let assets = value["assets"].as_array().ok_or("missing release assets")?;
    let asset = assets
        .iter()
        .find(|a| a["name"] == "hushify.exe")
        .ok_or("missing Windows executable")?;
    let url = asset["browser_download_url"]
        .as_str()
        .ok_or("missing asset URL")?;
    let expected = format!("https://github.com/{REPO}/releases/download/{tag}/hushify.exe");
    if url != expected {
        return Err("unexpected asset URL");
    }
    let digest = asset["digest"]
        .as_str()
        .and_then(|v| v.strip_prefix("sha256:"))
        .ok_or("missing asset checksum")?;
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid asset checksum");
    }
    let size = asset["size"].as_u64().ok_or("missing asset size")?;
    if size == 0 || size > MAX_EXE as u64 {
        return Err("invalid asset size");
    }
    Ok(Check::Available(Release {
        version: tag.trim_start_matches('v').into(),
        url: url.into(),
        digest: digest.to_ascii_lowercase(),
        size: size as usize,
    }))
}

fn verify_asset(release: &Release, bytes: &[u8]) -> bool {
    bytes.len() == release.size
        && bytes.starts_with(b"MZ")
        && format!("{:x}", Sha256::digest(bytes)) == release.digest
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::{
        fs,
        io::Write,
        os::windows::process::CommandExt,
        path::{Path, PathBuf},
        process::Command,
    };
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_ACCESS_RIGHTS,
    };
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    // Windows 10/11 include curl.exe. Use the system binary, no shell or user curl config.
    // Enforce HTTPS (including redirects), size and time limits. No credentials are sent.
    fn request(url: &str, max: usize) -> Result<(u16, Vec<u8>), String> {
        let root = std::env::var_os("SystemRoot").ok_or("Windows directory unavailable")?;
        let curl = PathBuf::from(root).join("System32").join("curl.exe");
        let output = Command::new(curl)
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "--disable",
                "--silent",
                "--show-error",
                "--location",
                "--max-redirs",
                "4",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--connect-timeout",
                "6",
                "--max-time",
                "30",
                "--max-filesize",
                &max.to_string(),
                "--user-agent",
                "Hushify",
                "--write-out",
                "\n%{http_code}",
                url,
            ])
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() || output.stdout.len() > max + 4 {
            return Err("network request failed".into());
        }
        let mut data = output.stdout;
        let split = data.len().checked_sub(4).ok_or("missing HTTP status")?;
        if data[split] != b'\n' {
            return Err("missing HTTP status".into());
        }
        let status = std::str::from_utf8(&data[split + 1..])
            .ok()
            .and_then(|s| s.parse().ok())
            .ok_or("invalid HTTP status")?;
        data.truncate(split);
        Ok((status, data))
    }
    pub fn check() -> Result<Check, String> {
        let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
        let (code, body) = request(&url, 1024 * 1024)?;
        match code {
            200 => parse_release(&body, env!("CARGO_PKG_VERSION")).map_err(str::to_owned),
            // A private repository and a repository without releases both return 404.
            404 => Ok(Check::NoRelease),
            _ => Err(format!("HTTP {code}")),
        }
    }
    pub fn stage(release: &Release, dir: &Path) -> Result<PathBuf, String> {
        let (code, bytes) = request(&release.url, MAX_EXE)?;
        if code != 200 || !verify_asset(release, &bytes) {
            return Err("download size or SHA-256 verification failed".into());
        }
        let path = dir.join(format!(".hushify-update-{}.exe", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|e| e.to_string())?;
        if let Err(e) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(e.to_string());
        }
        Ok(path)
    }
    pub fn launch(path: &Path, background: bool) -> Result<(), String> {
        let target = std::env::current_exe().map_err(|e| e.to_string())?;
        Command::new(path)
            .creation_flags(CREATE_NO_WINDOW)
            .arg("--install-update")
            .arg(std::process::id().to_string())
            .arg(target)
            .arg(if background { "background" } else { "visible" })
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    fn restart(
        target: &Path,
        background: bool,
        cleanup: Option<&Path>,
        backup: Option<&Path>,
    ) -> bool {
        let mut cmd = Command::new(target);
        cmd.arg("--skip-autoplay");
        if background {
            cmd.arg("--background");
        }
        if let (Some(cleanup), Some(backup)) = (cleanup, backup) {
            cmd.arg("--cleanup-update").arg(cleanup).arg(backup);
        }
        cmd.spawn().is_ok()
    }
    // Executed by the verified new binary, not a script or elevated process.
    // Preserve the prior executable until the replacement has been started.
    pub fn install(args: &[std::ffi::OsString]) {
        let Some(pid) = args
            .get(2)
            .and_then(|s| s.to_str())
            .and_then(|s| s.parse::<u32>().ok())
        else {
            return;
        };
        let Some(target) = args.get(3).map(PathBuf::from) else {
            return;
        };
        let Ok(source) = std::env::current_exe() else {
            return;
        };
        let Some(dir) = source.parent() else {
            return;
        };
        if target.parent() != Some(dir)
            || target == source
            || source.file_name().and_then(|s| s.to_str())
                != Some(&format!(".hushify-update-{pid}.exe"))
            || target
                .extension()
                .and_then(|s| s.to_str())
                .is_none_or(|s| !s.eq_ignore_ascii_case("exe"))
        {
            return;
        }
        let background = args.get(4).is_some_and(|s| s == "background");
        if let Ok(handle) = unsafe { OpenProcess(PROCESS_ACCESS_RIGHTS(0x00100000), false, pid) } {
            let result = unsafe { WaitForSingleObject(handle, 40_000) };
            let _ = unsafe { CloseHandle(handle) };
            if result != WAIT_OBJECT_0 {
                return;
            }
        }
        let backup = dir.join(format!(".hushify-backup-{pid}.exe"));
        let replacement = dir.join(format!(".hushify-replacement-{pid}.exe"));
        if backup.exists() || replacement.exists() || fs::copy(&source, &replacement).is_err() {
            let _ = restart(&target, background, None, None);
            return;
        }
        if fs::rename(&target, &backup).is_err() {
            let _ = fs::remove_file(&replacement);
            let _ = restart(&target, background, None, None);
            return;
        }
        if fs::rename(&replacement, &target).is_ok() {
            if restart(&target, background, Some(&source), Some(&backup)) {
                return;
            }
            let _ = fs::remove_file(&target);
        }
        let _ = fs::rename(&backup, &target);
        let _ = fs::remove_file(&replacement);
        let _ = restart(&target, background, None, None);
    }
    // The restarted application clears its staging and backup after the helper exits.
    pub fn cleanup(args: &[std::ffi::OsString]) {
        let Some(index) = args.iter().position(|a| a == "--cleanup-update") else {
            return;
        };
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let (Some(source), Some(backup)) = (
            args.get(index + 1).map(PathBuf::from),
            args.get(index + 2).map(PathBuf::from),
        ) else {
            return;
        };
        if source.parent() != exe.parent()
            || backup.parent() != exe.parent()
            || source == exe
            || backup == exe
        {
            return;
        }
        let Some(pid) = source
            .file_name()
            .and_then(|s| s.to_str())
            .and_then(|s| s.strip_prefix(".hushify-update-"))
            .and_then(|s| s.strip_suffix(".exe"))
            .and_then(|s| s.parse::<u32>().ok())
        else {
            return;
        };
        if backup.file_name().and_then(|s| s.to_str())
            != Some(&format!(".hushify-backup-{pid}.exe"))
        {
            return;
        }
        std::thread::spawn(move || {
            for _ in 0..20 {
                if fs::remove_file(&source).is_ok() || !source.exists() {
                    let _ = fs::remove_file(&backup);
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        });
    }
}
#[cfg(windows)]
pub use platform::*;

#[cfg(test)]
mod tests {
    use super::*;
    fn metadata(tag: &str, hash: &str, size: usize) -> Value {
        serde_json::json!({"draft":false,"prerelease":false,"tag_name":tag,"assets":[{"name":"hushify.exe","browser_download_url":format!("https://github.com/{REPO}/releases/download/{tag}/hushify.exe"),"digest":format!("sha256:{hash}"),"size":size}]})
    }
    #[test]
    fn stable_new_release_only_and_verified_binary() {
        let bytes = b"MZtest";
        let value = metadata(
            "v1.2.0",
            &format!("{:x}", Sha256::digest(bytes)),
            bytes.len(),
        );
        let serialized = serde_json::to_vec(&value).unwrap();
        let Check::Available(r) = parse_release(&serialized, "1.1.0").unwrap() else {
            panic!()
        };
        assert_eq!(r.version, "1.2.0");
        assert!(verify_asset(&r, bytes));
        assert!(!verify_asset(&r, b"MZfake"));
        assert!(matches!(
            parse_release(&serialized, "1.2.0"),
            Ok(Check::Current)
        ));
        assert!(matches!(
            parse_release(&serialized, "2.0.0"),
            Ok(Check::Current)
        ));
    }
    #[test]
    fn rejects_prerelease_untrusted_url_and_missing_digest() {
        let mut v = metadata("v1.2.0", &"a".repeat(64), 100);
        v["prerelease"] = true.into();
        assert!(parse_release(&serde_json::to_vec(&v).unwrap(), "1.0.0").is_err());
        v["prerelease"] = false.into();
        v["assets"][0]["browser_download_url"] = "https://example.com/hushify.exe".into();
        assert!(parse_release(&serde_json::to_vec(&v).unwrap(), "1.0.0").is_err());
        v = metadata("v1.2.0", "", 100);
        assert!(parse_release(&serde_json::to_vec(&v).unwrap(), "1.0.0").is_err());
    }
}
