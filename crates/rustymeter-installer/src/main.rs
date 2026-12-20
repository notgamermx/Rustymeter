//! Rustymeter `.rmskin` package installer (`SkinInstaller.exe`).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use windows::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "--silent" || a == "--skins-dir") {
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
        let code = rustymeter_core::skin_installer::run_skin_installer(&args);
        std::process::exit(code);
    }

    // GUI mode: forward .rmskin directly to Rustymeter (or launch Rustymeter with it)
    let p = std::path::PathBuf::from(&args[0]);
    if p.exists() {
        if rustymeter_core::app::forward_file_to_running_instance(&p) {
            return;
        }
        let code = rustymeter_core::app::run_main_with_file(Some(p));
        std::process::exit(code);
    }

    let code = rustymeter_core::skin_installer::run_skin_installer(&args);
    std::process::exit(code);
}
