// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--mcp") {
        if let Err(e) = tauri_app_lib::run_mcp() {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }

    tauri_app_lib::run()
}
