#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod config;
#[cfg(any(windows, test))]
mod diagnostics;
mod i18n;
mod policy;
mod repeat_guard;
#[cfg(windows)]
mod ui;
#[cfg(any(windows, test))]
mod update;
#[cfg(windows)]
mod windows_audio;

#[cfg(windows)]
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a == "--install-update") {
        update::install(&args);
        return;
    }
    ui::run();
}
#[cfg(not(windows))]
fn main() {
    println!("Hushify runs on Windows 10/11.");
}
