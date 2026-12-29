use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const LOG_NAME: &str = "Hushify.log";
pub const PREVIOUS_LOG_NAME: &str = "Hushify.previous.log";
const MAX_BYTES: u64 = 8 * 1024 * 1024;

pub struct Diagnostics {
    path: PathBuf,
    previous: PathBuf,
    writer: Option<BufWriter<File>>,
    requested: bool,
    bytes: u64,
    limit: u64,
    started: Instant,
    last_flush: Instant,
}
impl Diagnostics {
    pub fn new(dir: &Path) -> Self {
        let now = Instant::now();
        Self {
            path: dir.join(LOG_NAME),
            previous: dir.join(PREVIOUS_LOG_NAME),
            writer: None,
            requested: false,
            bytes: 0,
            limit: MAX_BYTES,
            started: now,
            last_flush: now,
        }
    }
    pub fn active(&self) -> bool {
        self.writer.is_some()
    }
    pub fn set_enabled(&mut self, enabled: bool) {
        if enabled == self.requested {
            return;
        }
        self.requested = enabled;
        if enabled {
            self.open();
            if self.active() {
                let unix = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                self.event("session",&format!("Hushify {} diagnostic logging enabled; unix_utc={unix}; platform={} {}; no audio, track titles, URLs or full paths recorded",env!("CARGO_PKG_VERSION"),std::env::consts::OS,std::env::consts::ARCH));
            }
        } else {
            // The existing file remains available for a voluntary issue attachment.
            self.event("session", "diagnostic logging disabled");
            self.close();
        }
    }
    fn close(&mut self) {
        if let Some(mut out) = self.writer.take() {
            let _ = out.flush();
        }
    }
    fn open(&mut self) {
        self.bytes = fs::metadata(&self.path)
            .map(|m| m.len())
            .unwrap_or_default();
        if self.bytes >= self.limit {
            self.rotate();
            return;
        }
        self.writer = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .ok()
            .map(BufWriter::new);
        self.last_flush = Instant::now();
    }
    fn rotate(&mut self) {
        self.close();
        if self.previous.exists() && fs::remove_file(&self.previous).is_err() {
            return;
        }
        if self.path.exists() && fs::rename(&self.path, &self.previous).is_err() {
            return;
        }
        self.bytes = 0;
        self.writer = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .ok()
            .map(BufWriter::new);
        self.last_flush = Instant::now();
        if let Some(w) = &mut self.writer {
            let header = format!(
                "--- rotated diagnostic log; previous file: {} ---\n",
                PREVIOUS_LOG_NAME
            );
            if w.write_all(header.as_bytes()).is_ok() {
                self.bytes = header.len() as u64;
            }
        }
    }
    pub fn event(&mut self, category: &str, message: &str) {
        if !self.active() {
            return;
        }
        let safe = message.replace(['\n', '\r'], " ");
        let line = format!(
            "+{:010} ms [{category}] {safe}\n",
            self.started.elapsed().as_millis()
        );
        if self.bytes.saturating_add(line.len() as u64) > self.limit {
            self.rotate();
        }
        let Some(w) = &mut self.writer else {
            return;
        };
        if w.write_all(line.as_bytes()).is_err() {
            self.close();
            return;
        }
        self.bytes += line.len() as u64;
        if self.last_flush.elapsed() >= Duration::from_millis(250) {
            if w.flush().is_err() {
                self.close();
                return;
            }
            self.last_flush = Instant::now();
        }
    }
    pub fn flush(&mut self) {
        if let Some(w) = &mut self.writer {
            let _ = w.flush();
        }
    }
}
impl Drop for Diagnostics {
    fn drop(&mut self) {
        self.close();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn test_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "hushify-log-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn default_disabled_writes_nothing_and_disabling_stops_writes() {
        let d = test_dir();
        let path = d.join(LOG_NAME);
        let mut log = Diagnostics::new(&d);
        log.event("test", "no file");
        assert!(!path.exists());
        log.set_enabled(true);
        log.event("test", "on");
        log.set_enabled(false);
        let before = fs::read(&path).unwrap();
        log.event("test", "must not write");
        assert_eq!(before, fs::read(&path).unwrap());
        drop(log);
        fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn rotates_and_keeps_only_one_previous_log() {
        let d = test_dir();
        let mut log = Diagnostics::new(&d);
        log.limit = 600;
        log.set_enabled(true);
        for _ in 0..50 {
            log.event("test", &"a".repeat(90));
        }
        log.flush();
        drop(log);
        assert!(d.join(PREVIOUS_LOG_NAME).exists());
        assert!(fs::metadata(d.join(LOG_NAME)).unwrap().len() <= 600);
        assert!(fs::metadata(d.join(PREVIOUS_LOG_NAME)).unwrap().len() <= 600);
        fs::remove_dir_all(d).unwrap();
    }
}
