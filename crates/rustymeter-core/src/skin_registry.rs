//! Skin folder discovery and layout registry.

use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SkinEntry {
    pub config: String,
    pub ini_files: Vec<String>,
    pub folder_path: PathBuf,
}

#[derive(Debug, Clone, Default)]
pub struct SkinRegistry {
    pub skins_root: PathBuf,
    pub entries: Vec<SkinEntry>,
}

impl SkinRegistry {
    pub fn scan(skins_root: impl AsRef<Path>) -> Self {
        let root = skins_root.as_ref().to_path_buf();
        let mut entries = Vec::new();
        if root.exists() {
            scan_dir(&root, &root, &mut entries);
        }
        entries.sort_by(|a, b| a.config.to_lowercase().cmp(&b.config.to_lowercase()));
        Self {
            skins_root: root,
            entries,
        }
    }

    pub fn find_ini(&self, config: &str, file: &str) -> Option<PathBuf> {
        let target = config.to_ascii_lowercase().replace('/', "\\");
        self.entries
            .iter()
            .find(|e| e.config.to_ascii_lowercase() == target)
            .map(|e| e.folder_path.join(file))
            .filter(|p| p.exists())
    }
}

fn scan_dir(root: &Path, dir: &Path, out: &mut Vec<SkinEntry>) {
    let Ok(rd) = fs::read_dir(dir) else { return; };
    let mut ini_files = Vec::new();
    let mut subdirs = Vec::new();
    for item in rd.flatten() {
        let path = item.path();
        let name = item.file_name().to_string_lossy().into_owned();
        if name.starts_with('@') || name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            subdirs.push(path);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("ini"))
            .unwrap_or(false)
        {
            ini_files.push(name);
        }
    }
    if !ini_files.is_empty() {
        ini_files.sort();
        let config = dir
            .strip_prefix(root)
            .unwrap_or(dir)
            .to_string_lossy()
            .replace('/', "\\");
        if !config.is_empty() {
            out.push(SkinEntry {
                config,
                ini_files,
                folder_path: dir.to_path_buf(),
            });
        }
    }
    for sub in subdirs {
        scan_dir(root, &sub, out);
    }
}
