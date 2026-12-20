//! Localization loader reading `Language/*.inc` with English defaults.

use crate::ini::DecodedText;
use parking_lot::RwLock;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

pub struct Language {
    strings: RwLock<HashMap<u32, String>>,
    name: RwLock<String>,
}

impl Language {
    fn new() -> Self {
        Self {
            strings: RwLock::new(default_english_strings()),
            name: RwLock::new("English".into()),
        }
    }

    pub fn global() -> &'static Language {
        static INST: OnceLock<Language> = OnceLock::new();
        INST.get_or_init(Language::new)
    }

    pub fn load_file(&self, path: impl AsRef<Path>) -> bool {
        let Ok(decoded) = DecodedText::from_file(path) else {
            return false;
        };
        let mut map = default_english_strings();
        let mut lang_name = "English".to_owned();
        decoded.parse(
            |_| {},
            |k, v| {
                if k.eq_ignore_ascii_case("LanguageName") {
                    lang_name = v.to_owned();
                } else if let Ok(id) = k.parse::<u32>() {
                    map.insert(id, v.replace("\\n", "\n"));
                }
            },
        );
        *self.strings.write() = map;
        *self.name.write() = lang_name;
        true
    }

    pub fn get_string(&self, id: u32) -> String {
        self.strings
            .read()
            .get(&id)
            .cloned()
            .unwrap_or_default()
    }

    pub fn language_name(&self) -> String {
        self.name.read().clone()
    }
}

fn default_english_strings() -> HashMap<u32, String> {
    let mut m = HashMap::new();
    m.insert(100, "Rustymeter".into());
    m.insert(101, "Manage".into());
    m.insert(102, "About".into());
    m.insert(103, "Help".into());
    m.insert(104, "Skins".into());
    m.insert(105, "Layouts".into());
    m.insert(106, "Settings".into());
    m.insert(107, "Refresh all".into());
    m.insert(108, "Exit".into());
    m.insert(109, "Edit settings".into());
    m.insert(110, "Open folder".into());
    m.insert(111, "Log".into());
    m.insert(112, "Skins folder".into());
    m.insert(113, "Unload skin".into());
    m.insert(114, "Refresh skin".into());
    m.insert(115, "Edit skin".into());
    m.insert(116, "Load".into());
    m.insert(117, "Unload".into());
    m.insert(118, "OK".into());
    m.insert(119, "Cancel".into());
    m.insert(120, "Close".into());
    m.insert(121, "Create new skin".into());
    m.insert(122, "Create .rmskin package".into());
    m
}
