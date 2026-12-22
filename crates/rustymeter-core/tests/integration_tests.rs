use rustymeter_core::command_handler::Bang;
use rustymeter_core::skin_installer::{inspect_rmskin, install_rmskin};
use rustymeter_core::{BuiltinVars, Skin, SkinRegistry};
use rustymeter_gfx::Canvas;
use std::io::Write;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn load_update_and_render_all_illustro_skins() {
    let skins_root = repo_root().join("Build").join("Skins");
    let illustro = skins_root.join("illustro");
    assert!(illustro.exists(), "Build/Skins/illustro must exist");

    let mut reg = SkinRegistry::scan(&skins_root);
    reg.entries.retain(|e| e.config.starts_with("illustro"));
    assert!(
        reg.entries.len() >= 6,
        "Expected all illustro skin folders, got {}",
        reg.entries.len()
    );

    let builtins = BuiltinVars {
        skins_path: skins_root.clone(),
        ..Default::default()
    };

    let mut canvas = Canvas::new(200, 100).unwrap();
    let mut loaded_count = 0usize;
    for entry in &reg.entries {
        for ini in &entry.ini_files {
            let path = entry.folder_path.join(ini);
            let skin = Skin::load_from_file(&path, &skins_root, &builtins)
                .unwrap_or_else(|e| panic!("Failed to load {}: {e}", path.display()));
            assert!(
                !skin.meters.is_empty(),
                "Skin {} should have at least one meter",
                path.display()
            );
            skin.render_to_canvas(&mut canvas)
                .unwrap_or_else(|e| panic!("Failed to render {}: {e}", path.display()));
            if ini == "Clock.ini" || ini == "System.ini" {
                assert_eq!(skin.bounds().0, 200, "{ini} should be 200px wide");
            }
            loaded_count += 1;
        }
    }
    assert_eq!(loaded_count, 8, "Expected 8 bundled illustro .ini skins");
}

#[test]
fn horizon_skins_render_with_expected_size() {
    let skins_root = repo_root().join("Build").join("Skins");
    let builtins = BuiltinVars { skins_path: skins_root.clone(), ..Default::default() };
    let mut canvas = Canvas::new(100, 100).unwrap();
    for (rel, w) in [("Horizon/Clock/Clock.ini", 560), ("Horizon/Stats/Stats.ini", 250)] {
        let path = skins_root.join(rel);
        let skin = Skin::load_from_file(&path, &skins_root, &builtins).unwrap();
        assert_eq!(skin.bounds().0, w, "{rel} width");
        skin.render_to_canvas(&mut canvas).unwrap();
    }
}

#[test]
fn skin_bangs_and_meter_style_and_calc() {
    let tmp = std::env::temp_dir().join(format!("rustymeter_skin_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let skin_dir = tmp.join("TestSkin");
    std::fs::create_dir_all(&skin_dir).unwrap();

    let inc_path = skin_dir.join("common.inc");
    std::fs::write(&inc_path, "[Variables]\nmyVal=21\n").unwrap();

    let ini_path = skin_dir.join("Test.ini");
    std::fs::write(
        &ini_path,
        "[Rainmeter]\nUpdate=1000\n@Include=common.inc\n[styleBase]\nFontColor=255,255,255,255\n[mCalc]\nMeasure=Calc\nFormula=#myVal# * 2\n[mtText]\nMeter=String\nMeterStyle=styleBase\nMeasureName=mCalc\nX=10\nY=10\nW=100\nH=20\nText=Val=%1\n",
    )
    .unwrap();

    let builtins = BuiltinVars {
        skins_path: tmp.clone(),
        ..Default::default()
    };
    let mut skin = Skin::load_from_file(&ini_path, &tmp, &builtins).unwrap();
    assert_eq!(skin.measure("mCalc").unwrap().base().value, 42.0);
    assert_eq!(skin.meter("mtText").unwrap().get_text(), Some("Val=42"));

    skin.execute_command("[!HideMeter mtText][!SetVariable myVal 50][!MoveMeter mtText +5r 20]");
    assert!(skin.meter("mtText").unwrap().base().hidden);
    assert_eq!(skin.parser.get_variable("myVal"), Some("50"));
    assert_eq!(skin.meter("mtText").unwrap().base().x, 15);
    assert_eq!(skin.meter("mtText").unwrap().base().y, 20);

    skin.execute_bang(Bang::ShowMeter, &["mtText".into()]);
    assert!(!skin.meter("mtText").unwrap().base().hidden);

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn rmskin_roundtrip() {
    let tmp = std::env::temp_dir().join(format!("rustymeter_rmskin_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let pkg_path = tmp.join("demo.rmskin");

    {
        let file = std::fs::File::create(&pkg_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("RMSKIN.ini", opts).unwrap();
        zip.write_all(b"[rmskin]\nName=DemoSkin\nAuthor=notgamermx\nVersion=1.0.0\n").unwrap();
        zip.start_file("Skins/DemoSkin/Main.ini", opts).unwrap();
        zip.write_all(b"[Rainmeter]\nUpdate=1000\n").unwrap();
        zip.finish().unwrap();
    }

    let info = inspect_rmskin(&pkg_path).unwrap();
    assert_eq!(info.name, "DemoSkin");
    assert_eq!(info.author, "notgamermx");

    let skins_dir = tmp.join("Skins");
    let settings_dir = tmp.join("Settings");
    install_rmskin(&pkg_path, &skins_dir, &settings_dir).unwrap();
    assert!(skins_dir.join("DemoSkin/Main.ini").exists());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn rmskin_utf16le_and_case_insensitive_paths() {
    let tmp = std::env::temp_dir().join(format!("rustymeter_rmskin_utf16_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let pkg_path = tmp.join("utf16.rmskin");

    {
        let file = std::fs::File::create(&pkg_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("rmskin.ini", opts).unwrap();
        let ini_text = "[rmskin]\r\nName=Utf16Skin\r\nAuthor=Tester\r\nVersion=2.0\r\n";
        let mut utf16_bytes = vec![0xFFu8, 0xFEu8];
        for u in ini_text.encode_utf16() {
            utf16_bytes.extend_from_slice(&u.to_le_bytes());
        }
        zip.write_all(&utf16_bytes).unwrap();
        zip.start_file("skins/Utf16Skin/Main.ini", opts).unwrap();
        zip.write_all(b"[Rainmeter]\nUpdate=1000\n").unwrap();
        zip.finish().unwrap();
    }

    let info = inspect_rmskin(&pkg_path).unwrap();
    assert_eq!(info.name, "Utf16Skin");
    assert_eq!(info.author, "Tester");

    let skins_dir = tmp.join("Skins");
    let settings_dir = tmp.join("Settings");
    install_rmskin(&pkg_path, &skins_dir, &settings_dir).unwrap();
    assert!(skins_dir.join("Utf16Skin/Main.ini").exists());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn plugin_path_routes_builtin_webparser() {
    let tmp = std::env::temp_dir().join(format!("rustymeter_plugin_route_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let skin_dir = tmp.join("WebSkin");
    std::fs::create_dir_all(&skin_dir).unwrap();
    let ini_path = skin_dir.join("Test.ini");
    std::fs::write(
        &ini_path,
        "[Rainmeter]\nUpdate=1000\n[mWeb]\nMeasure=Plugin\nPlugin=Plugins\\WebParser.dll\nURL=\n[mt]\nMeter=String\nText=ok\n",
    )
    .unwrap();
    let builtins = BuiltinVars {
        skins_path: tmp.clone(),
        ..Default::default()
    };
    let skin = Skin::load_from_file(&ini_path, &tmp, &builtins).unwrap();
    assert_eq!(skin.measure("mWeb").unwrap().base().measure_type, "WebParser");
    let _ = std::fs::remove_dir_all(&tmp);
}
