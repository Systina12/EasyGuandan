#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(dead_code)]
mod agent;
mod cards;
mod endgame;
mod fastnet;
mod features;
mod game;
mod moves;
mod net;
mod search;
fn seed() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64
}
mod art;
mod client;
mod draw;
#[cfg(test)]
mod inspect;
mod session;
mod sound;
mod ui;
#[cfg(windows)]
mod win;
#[cfg(windows)]
fn main() {
    win::run()
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows x64 desktop game. For headless checks, run cargo test --release.")
}
