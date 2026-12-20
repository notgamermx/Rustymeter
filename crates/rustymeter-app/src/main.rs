//! Rustymeter desktop application entry point (`Rustymeter.exe`).

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if let Some(first) = args.first() {
        match first.as_str() {
            "--version" | "-V" => {
                println!("Rustymeter 0.1.0 (https://github.com/notgamermx/Rustymeter)");
                return;
            }
            "--help" | "-h" => {
                println!("Rustymeter 0.1.0 — Pure-Rust Rainmeter-compatible desktop customization tool");
                println!("Repository: https://github.com/notgamermx/Rustymeter");
                println!();
                println!("Usage:");
                println!("  Rustymeter.exe                     Start Rustymeter on the desktop");
                println!("  Rustymeter.exe <skin.ini|.rmskin>  Open or install and load a skin");
                println!("  Rustymeter.exe !<Bang> [args...]   Send a bang command to running instance");
                println!("  Rustymeter.exe --check-skins <dir> Validate and render all .ini skins headlessly");
                println!("  Rustymeter.exe --version           Print version information");
                println!("  Rustymeter.exe --help              Print this help message");
                return;
            }
            "--render" => {
                if args.len() < 4 {
                    eprintln!("Usage: Rustymeter.exe --render <skinsRoot> <skin.ini> <out.bmp>");
                    std::process::exit(2);
                }
                match rustymeter_core::app::render_skin_preview(&args[1], &args[2], &args[3]) {
                    Ok(()) => {
                        println!("Wrote {}", args[3]);
                        return;
                    }
                    Err(e) => {
                        eprintln!("ERROR: {e}");
                        std::process::exit(1);
                    }
                }
            }
            "--check-skins" => {
                let target = args
                    .get(1)
                    .map(|s| s.as_str())
                    .unwrap_or("Build/Skins/illustro");
                match rustymeter_core::app::validate_skins_dir(target) {
                    Ok(results) => {
                        for (path, measures, meters, (w, h)) in &results {
                            println!(
                                "OK  {} ({} measures, {} meters, {}x{})",
                                path.display(),
                                measures,
                                meters,
                                w,
                                h
                            );
                        }
                        println!("Validated {} skin(s) successfully.", results.len());
                        return;
                    }
                    Err(e) => {
                        eprintln!("ERROR: {e}");
                        std::process::exit(1);
                    }
                }
            }
            s if s.starts_with('!') => {
                let cmd = args.join(" ");
                if !rustymeter_core::app::forward_bang_to_running_instance(&cmd) {
                    eprintln!("No running Rustymeter instance found to receive: {cmd}");
                    std::process::exit(1);
                }
                return;
            }
            path_arg => {
                let p = std::path::PathBuf::from(path_arg);
                if p.exists() {
                    if rustymeter_core::app::forward_file_to_running_instance(&p) {
                        return;
                    }
                    let code = rustymeter_core::app::run_main_with_file(Some(p));
                    std::process::exit(code);
                }
            }
        }
    }

    let code = rustymeter_core::app::run_main();
    std::process::exit(code);
}
