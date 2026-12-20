//! Path normalization, resolution, and directory watching helpers.

use std::path::{Component, Path, PathBuf};

pub fn ensure_trailing_backslash(path: &str) -> String {
    if path.is_empty() || path.ends_with('\\') || path.ends_with('/') {
        path.to_owned()
    } else {
        format!("{path}\\")
    }
}

pub fn remove_trailing_backslash(path: &str) -> &str {
    path.trim_end_matches(['\\', '/'])
}

pub fn normalize_separators(path: &str) -> String {
    path.replace('/', "\\")
}

pub fn is_absolute(path: &str) -> bool {
    let p = Path::new(path);
    p.is_absolute()
        || (path.len() >= 2 && path.as_bytes()[1] == b':')
        || path.starts_with("\\\\")
}

pub fn resolve_path(base_dir: &Path, relative_or_abs: &str) -> PathBuf {
    let cleaned = normalize_separators(relative_or_abs.trim());
    if cleaned.is_empty() {
        return base_dir.to_path_buf();
    }
    let candidate = if is_absolute(&cleaned) {
        PathBuf::from(&cleaned)
    } else {
        base_dir.join(&cleaned)
    };
    normalize_path(&candidate)
}

pub fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub fn get_drive(path: &Path) -> String {
    let s = path.to_string_lossy();
    if s.len() >= 2 && s.as_bytes()[1] == b':' {
        format!("{}:\\", &s[..1])
    } else {
        "C:\\".to_owned()
    }
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn appdata_settings_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join("Rustymeter")
    } else {
        exe_dir()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_helpers() {
        assert_eq!(ensure_trailing_backslash("C:\\Skins"), "C:\\Skins\\");
        assert_eq!(ensure_trailing_backslash("C:\\Skins\\"), "C:\\Skins\\");
        assert_eq!(remove_trailing_backslash("C:\\Skins\\"), "C:\\Skins");
        assert_eq!(
            resolve_path(Path::new("C:\\Skins\\illustro\\Clock"), "..\\@Resources\\Background.png"),
            PathBuf::from("C:\\Skins\\illustro\\@Resources\\Background.png")
        );
    }
}
