//! `.rmskin` (ZIP) package installer and validator.

use rustymeter_common::ini::{read_section_from_decoded, DecodedText, IniSection};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use zip::ZipArchive;

const MAX_INI_SIZE: u64 = 1024 * 1024; // 1 MiB
const MAX_ARCHIVE_ENTRIES: usize = 10_000;
const MAX_ENTRY_SIZE: u64 = 64 * 1024 * 1024; // 64 MiB
const MAX_TOTAL_EXTRACTED_SIZE: u64 = 512 * 1024 * 1024; // 512 MiB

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
    pub fn from_ini_bytes(bytes: &[u8]) -> Self {
        let decoded = DecodedText::from_bytes(bytes);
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

    pub fn from_ini(text: &str) -> Self {
        Self::from_ini_bytes(text.as_bytes())
    }
}

pub fn inspect_rmskin(rmskin_path: impl AsRef<Path>) -> Result<RmSkinInfo, String> {
    let file = File::open(rmskin_path).map_err(|e| format!("Failed to open .rmskin: {e}"))?;
    let mut zip = ZipArchive::new(file).map_err(|e| format!("Invalid .rmskin archive: {e}"))?;
    let mut ini_index = None;
    for i in 0..zip.len() {
        if let Ok(entry) = zip.by_index(i) {
            let name = entry.name().replace('\\', "/");
            if name.eq_ignore_ascii_case("RMSKIN.ini") {
                ini_index = Some(i);
                break;
            }
        }
    }
    let idx = ini_index.ok_or_else(|| "Archive is missing RMSKIN.ini".to_owned())?;
    let ini_file = zip
        .by_index(idx)
        .map_err(|e| format!("Failed to open RMSKIN.ini: {e}"))?;
    if ini_file.size() > MAX_INI_SIZE {
        return Err("RMSKIN.ini exceeds maximum allowed size".to_owned());
    }
    let mut raw_bytes = Vec::new();
    ini_file
        .take(MAX_INI_SIZE + 1)
        .read_to_end(&mut raw_bytes)
        .map_err(|e| format!("Failed to read RMSKIN.ini: {e}"))?;
    if raw_bytes.len() as u64 > MAX_INI_SIZE {
        return Err("RMSKIN.ini exceeds maximum allowed size".to_owned());
    }
    Ok(RmSkinInfo::from_ini_bytes(&raw_bytes))
}

fn sanitize_relative_path(rel: &str) -> Result<PathBuf, String> {
    if rel.is_empty() || rel.contains('\0') {
        return Err("Invalid empty or NUL archive entry path".to_owned());
    }
    if rel.starts_with('/') || rel.starts_with('\\') {
        return Err(format!("Absolute path not allowed in archive: {rel}"));
    }
    let mut clean = PathBuf::new();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(seg) => {
                let s = seg.to_string_lossy();
                if s.contains(':') {
                    return Err(format!("Invalid drive or stream prefix in archive path: {rel}"));
                }
                clean.push(seg);
            }
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!("Path traversal not allowed in archive: {rel}"));
            }
        }
    }
    if clean.as_os_str().is_empty() {
        return Err(format!("Invalid archive entry path: {rel}"));
    }
    Ok(clean)
}

fn resolve_safe_target(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let clean_rel = sanitize_relative_path(rel)?;
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let canon_root = fs::canonicalize(root).map_err(|e| e.to_string())?;
    let candidate = canon_root.join(&clean_rel);
    let parent = candidate
        .parent()
        .ok_or_else(|| format!("Invalid destination parent for {rel}"))?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let canon_parent = fs::canonicalize(parent).map_err(|e| e.to_string())?;
    if !canon_parent.starts_with(&canon_root) {
        return Err(format!("Archive entry escapes target directory: {rel}"));
    }
    let file_name = candidate
        .file_name()
        .ok_or_else(|| format!("Missing filename in archive entry: {rel}"))?;
    let target = canon_parent.join(file_name);

    // Reject existing symlink/reparse-point destinations before opening a file.
    // Canonicalization also catches destinations resolving outside the extraction root.
    match fs::symlink_metadata(&target) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() {
                return Err(format!("Symbolic-link destination is not allowed: {}", target.display()));
            }
            let canonical_target = fs::canonicalize(&target).map_err(|e| {
                format!("Could not validate existing destination {}: {e}", target.display())
            })?;
            if !canonical_target.starts_with(&canon_root) {
                return Err(format!("Archive entry resolves outside target directory: {rel}"));
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not inspect destination {}: {error}", target.display())),
    }

    Ok(target)
}

pub fn install_rmskin(
    rmskin_path: impl AsRef<Path>,
    skins_dir: impl AsRef<Path>,
    settings_dir: impl AsRef<Path>,
) -> Result<RmSkinInfo, String> {
    let info = inspect_rmskin(&rmskin_path)?;
    let file = File::open(rmskin_path).map_err(|e| e.to_string())?;
    let mut zip = ZipArchive::new(file).map_err(|e| e.to_string())?;

    if zip.len() > MAX_ARCHIVE_ENTRIES {
        return Err(format!(
            "Archive contains too many entries ({} > {MAX_ARCHIVE_ENTRIES})",
            zip.len()
        ));
    }

    let skins_dir = skins_dir.as_ref();
    let settings_dir = settings_dir.as_ref();
    fs::create_dir_all(skins_dir).map_err(|e| e.to_string())?;

    let mut total_written: u64 = 0;

    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let name = entry.name().replace('\\', "/");
        if name.is_empty() || entry.is_dir() {
            continue;
        }
        if entry.is_symlink() {
            return Err(format!("Symlinks are not allowed in .rmskin archives: {name}"));
        }
        if entry.size() > MAX_ENTRY_SIZE {
            return Err(format!("Archive entry exceeds maximum size: {name}"));
        }

        let target: Option<PathBuf> = if let Some(rel) = strip_prefix_ignore_ascii_case(&name, "Skins/") {
            Some(resolve_safe_target(skins_dir, rel)?)
        } else if let Some(rel) = strip_prefix_ignore_ascii_case(&name, "Layouts/") {
            Some(resolve_safe_target(&settings_dir.join("Layouts"), rel)?)
        } else if let Some(rel) = strip_prefix_ignore_ascii_case(&name, "Plugins/") {
            Some(resolve_safe_target(&settings_dir.join("Plugins"), rel)?)
        } else if let Some(rel) = strip_prefix_ignore_ascii_case(&name, "Addons/") {
            Some(resolve_safe_target(&settings_dir.join("Addons"), rel)?)
        } else {
            None
        };

        if let Some(dst) = target {
            let mut out = File::create(&dst).map_err(|e| e.to_string())?;
            let copied = std::io::copy(&mut entry.take(MAX_ENTRY_SIZE + 1), &mut out)
                .map_err(|e| e.to_string())?;
            if copied > MAX_ENTRY_SIZE {
                let _ = fs::remove_file(&dst);
                return Err(format!("Archive entry exceeded maximum uncompressed size: {name}"));
            }
            total_written = total_written
                .checked_add(copied)
                .ok_or_else(|| "Archive total extracted size overflow".to_owned())?;
            if total_written > MAX_TOTAL_EXTRACTED_SIZE {
                let _ = fs::remove_file(&dst);
                return Err("Archive total extracted size exceeds maximum limit".to_owned());
            }
        }
    }
    Ok(info)
}

fn strip_prefix_ignore_ascii_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    if head.eq_ignore_ascii_case(prefix) {
        s.get(prefix.len()..)
    } else {
        None
    }
}

pub fn run_skin_installer(args: &[String]) -> i32 {
    if args.is_empty() {
        println!("Rustymeter SkinInstaller v{}", env!("CARGO_PKG_VERSION"));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_traversal_paths() {
        assert!(sanitize_relative_path("../../evil.txt").is_err());
        assert!(sanitize_relative_path("foo/../../evil.txt").is_err());
        assert!(sanitize_relative_path("/etc/passwd").is_err());
        assert!(sanitize_relative_path("C:/Windows/System32/cmd.exe").is_err());
        assert!(sanitize_relative_path("").is_err());
        assert!(sanitize_relative_path("MySkin/Clock.ini").is_ok());
    }

    #[test]
    fn prefix_check_is_safe_for_non_ascii_entry_names() {
        assert_eq!(strip_prefix_ignore_ascii_case("ééé/Clock.ini", "Skins/"), None);
        assert_eq!(strip_prefix_ignore_ascii_case("Skins/é/Clock.ini", "skins/"), Some("é/Clock.ini"));
    }

    #[cfg(windows)]
    #[test]
    fn rejects_existing_symlink_destination() {
        use std::os::windows::fs::symlink_file;
        use std::time::{SystemTime, UNIX_EPOCH};

        let unique = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let root = std::env::temp_dir().join(format!("rustymeter_symlink_test_{unique}"));
        let outside = std::env::temp_dir().join(format!("rustymeter_outside_test_{unique}.txt"));
        fs::create_dir_all(&root).unwrap();
        fs::write(&outside, "keep me").unwrap();

        let link = root.join("payload.txt");
        if symlink_file(&outside, &link).is_err() {
            let _ = fs::remove_file(&outside);
            let _ = fs::remove_dir_all(&root);
            eprintln!("Skipping symlink test: creating Windows symlinks is not permitted");
            return;
        }

        assert!(resolve_safe_target(&root, "payload.txt").is_err());
        assert_eq!(fs::read_to_string(&outside).unwrap(), "keep me");
        let _ = fs::remove_file(link);
        let _ = fs::remove_file(outside);
        let _ = fs::remove_dir_all(root);
    }
}
