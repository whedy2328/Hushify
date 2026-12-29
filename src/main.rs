#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod config;
#[cfg(any(windows, test))]
mod diagnostics;
mod i18n;
mod policy;
mod repeat_guard;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod windows_audio;

#[cfg(windows)]
fn main() {
    ui::run();
}
#[cfg(not(windows))]
fn main() {
    println!("Hushify runs on Windows 10/11.");
}
