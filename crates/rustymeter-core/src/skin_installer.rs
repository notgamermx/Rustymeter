//! `.rmskin` (ZIP) package installer and validator.

use rustymeter_common::ini::{read_section_from_decoded, DecodedText, IniSection};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use zip::ZipArchive;

#[derive(Debug, Clone)]
pub struct RmSkinInfo {
    pub name: String,
    pub author: String,
    pub version: String,
    pub load_type: String,
    pub load: String,
    pub minimum_windows: String,
    pub minimum_rainmeter: String,
}

impl RmSkinInfo {
    pub fn from_ini(text: &str) -> Self {
        let decoded = DecodedText {
            text: text.to_owned(),
            encoding: rustymeter_common::ini::Encoding::Utf8,
            has_bom: false,
        };
        let mut sec = IniSection::default();
        read_section_from_decoded(&decoded, "rmskin", &mut sec);
        Self {
            name: sec.get_or("Name", "Skin Package"),
            author: sec.get_or("Author", "Unknown"),
            version: sec.get_or("Version", ""),
            load_type: sec.get_or("LoadType", ""),
            load: sec.get_or("Load", ""),
            minimum_windows: sec.get_or("MinimumWindows", ""),
            minimum_rainmeter: sec.get_or("MinimumRainmeter", ""),
        }
    }
}

pub fn inspect_rmskin(rmskin_path: impl AsRef<Path>) -> Result<RmSkinInfo, String> {
    let file = File::open(rmskin_path).map_err(|e| format!("Failed to open .rmskin: {e}"))?;
    let mut zip = ZipArchive::new(file).map_err(|e| format!("Invalid .rmskin archive: {e}"))?;
    let mut ini_file = zip
        .by_name("RMSKIN.ini")
        .map_err(|_| "Archive is missing RMSKIN.ini".to_owned())?;
    let mut contents = String::new();
    ini_file
        .read_to_string(&mut contents)
        .map_err(|e| format!("Failed to read RMSKIN.ini: {e}"))?;
    Ok(RmSkinInfo::from_ini(&contents))
}

pub fn install_rmskin(
    rmskin_path: impl AsRef<Path>,
    skins_dir: impl AsRef<Path>,
    settings_dir: impl AsRef<Path>,
) -> Result<RmSkinInfo, String> {
    let info = inspect_rmskin(&rmskin_path)?;
    let file = File::open(rmskin_path).map_err(|e| e.to_string())?;
    let mut zip = ZipArchive::new(file).map_err(|e| e.to_string())?;

    let skins_dir = skins_dir.as_ref();
    let settings_dir = settings_dir.as_ref();
    fs::create_dir_all(skins_dir).map_err(|e| e.to_string())?;

    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        if name.is_empty() || entry.is_dir() {
            continue;
        }
        let target: Option<PathBuf> = if let Some(rel) = name.strip_prefix("Skins/") {
            Some(skins_dir.join(rel))
        } else if let Some(rel) = name.strip_prefix("Layouts/") {
            Some(settings_dir.join("Layouts").join(rel))
        } else if let Some(rel) = name.strip_prefix("Plugins/") {
            Some(settings_dir.join("Plugins").join(rel))
        } else if let Some(rel) = name.strip_prefix("Addons/") {
            Some(settings_dir.join("Addons").join(rel))
        } else {
            None
        };
        if let Some(dst) = target {
            if let Some(parent) = dst.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut out = File::create(&dst).map_err(|e| e.to_string())?;
            std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
        }
    }
    Ok(info)
}

pub fn run_skin_installer(args: &[String]) -> i32 {
    if args.is_empty() {
        println!("Rustymeter SkinInstaller v0.1.0");
        println!("Usage: SkinInstaller.exe <package.rmskin> [--silent] [--skins-dir <path>]");
        return 0;
    }
    let pkg = PathBuf::from(&args[0]);
    let settings = rustymeter_common::path_util::appdata_settings_dir();
    let mut skins_dir = settings.join("Skins");
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--skins-dir" && i + 1 < args.len() {
            skins_dir = PathBuf::from(&args[i + 1]);
            i += 2;
            continue;
        }
        i += 1;
    }
    match install_rmskin(&pkg, &skins_dir, &settings) {
        Ok(info) => {
            println!("Installed '{}' by {} ({})", info.name, info.author, info.version);
            0
        }
        Err(e) => {
            eprintln!("SkinInstaller error: {e}");
            1
        }
    }
}
