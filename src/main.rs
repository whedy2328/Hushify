#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod policy;

#[cfg(windows)]
mod windows_audio;

#[cfg(windows)]
fn main() {
    windows_audio::run();
}

#[cfg(not(windows))]
fn main() {
    println!("Hushify runs on Windows 10/11.");
}
