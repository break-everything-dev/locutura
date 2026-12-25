//! The program `locutura-window`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    std::process::ExitCode::from(u8::try_from(locutura_window::run()).unwrap_or(1))
}
