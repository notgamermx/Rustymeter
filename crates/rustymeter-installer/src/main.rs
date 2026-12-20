//! Rustymeter `.rmskin` package installer (`SkinInstaller.exe`).

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = rustymeter_core::skin_installer::run_skin_installer(&args);
    std::process::exit(code);
}
