use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use parking_lot::Mutex;
use regex::Regex;
use rustymeter_common::path_util::{appdata_settings_dir, exe_dir};
use rustymeter_common::string_parser::decode_html_entities;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAX_WEBPARSER_BYTES: u64 = 4 * 1024 * 1024; // 4 MiB

pub struct WebParserMeasure {
    base: MeasureBase,
    url: String,
    regex_str: String,
    string_index: usize,
    decode_chars: bool,
    allow_local_files: bool,
    user_agent: String,
    update_rate: u32,
    update_counter: u32,
    finish_action: String,
    error_action: String,
    result_buf: Arc<Mutex<Option<String>>>,
    in_flight: Arc<Mutex<bool>>,
    last_raw: String,
}

impl WebParserMeasure {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeasureBase::new(name, "WebParser"),
            url: String::new(),
            regex_str: String::new(),
            string_index: 1,
            decode_chars: false,
            allow_local_files: false,
            user_agent: String::new(),
            update_rate: 1,
            update_counter: 0,
            finish_action: String::new(),
            error_action: String::new(),
            result_buf: Arc::new(Mutex::new(None)),
            in_flight: Arc::new(Mutex::new(false)),
            last_raw: String::new(),
        }
    }

    fn apply_regex(&mut self, body: &str) {
        let mut val = if !self.regex_str.is_empty() {
            if let Ok(re) = Regex::new(&self.regex_str) {
                if let Some(caps) = re.captures(body) {
                    caps.get(self.string_index)
                        .or_else(|| caps.get(0))
                        .map(|m| m.as_str().to_owned())
                        .unwrap_or_default()
                } else {
                    String::new()
                }
            } else {
                String::new()
            }
        } else {
            body.to_owned()
        };
        if self.decode_chars {
            val = decode_html_entities(&val);
        }
        val = self.base.apply_substitute(&val);
        if let Ok(n) = val.trim().parse::<f64>() {
            self.base.apply_value(n);
        }
        self.base.string_value = Some(val);
    }

    fn spawn_fetch(&self) {
        if self.url.is_empty() || *self.in_flight.lock() {
            return;
        }
        let url = self.url.clone();
        let allow_local_files = self.allow_local_files;
        let user_agent = self.user_agent.clone();
        let buf = self.result_buf.clone();
        let flag = self.in_flight.clone();
        *flag.lock() = true;
        std::thread::spawn(move || {
            let body = if let Some(raw_path) = url.strip_prefix("file://") {
                if allow_local_files {
                    read_permitted_local_file(raw_path)
                } else {
                    None
                }
            } else if url.starts_with("http://") || url.starts_with("https://") {
                let mut req = ureq::get(&url).timeout(std::time::Duration::from_secs(10));
                if !user_agent.is_empty() {
                    req = req.set("User-Agent", &user_agent);
                }
                req.call()
                    .ok()
                    .and_then(|r| {
                        let mut text = String::new();
                        let mut reader = r.into_reader().take(MAX_WEBPARSER_BYTES + 1);
                        reader.read_to_string(&mut text).ok()?;
                        if (text.len() as u64) <= MAX_WEBPARSER_BYTES {
                            Some(text)
                        } else {
                            None
                        }
                    })
            } else {
                None
            };
            if let Some(text) = body {
                *buf.lock() = Some(text);
            }
            *flag.lock() = false;
        });
    }
}

fn permitted_local_roots() -> Vec<PathBuf> {
    let candidates = [appdata_settings_dir(), exe_dir().join("Skins")];
    candidates
        .into_iter()
        .filter_map(|p| fs::canonicalize(p).ok())
        .collect()
}

fn normalize_file_url_path(raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    // Handle file:///C:/... on Windows
    let stripped = if trimmed.starts_with('/')
        && trimmed.as_bytes().get(2) == Some(&b':')
        && trimmed.as_bytes().get(1).is_some_and(|b| b.is_ascii_alphabetic())
    {
        &trimmed[1..]
    } else {
        trimmed
    };
    PathBuf::from(stripped)
}

fn read_permitted_local_file(raw_path: &str) -> Option<String> {
    let path = normalize_file_url_path(raw_path);
    read_local_file_with_roots(&path, &permitted_local_roots())
}

fn read_local_file_with_roots(path: &Path, roots: &[PathBuf]) -> Option<String> {
    let canon = fs::canonicalize(path).ok()?;
    if !roots.iter().any(|root| canon.starts_with(root)) {
        return None;
    }
    let meta = fs::metadata(&canon).ok()?;
    if !meta.is_file() || meta.len() > MAX_WEBPARSER_BYTES {
        return None;
    }
    let file = File::open(&canon).ok()?;
    let mut text = String::new();
    file.take(MAX_WEBPARSER_BYTES + 1).read_to_string(&mut text).ok()?;
    if (text.len() as u64) > MAX_WEBPARSER_BYTES {
        return None;
    }
    Some(text)
}

impl Measure for WebParserMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.url = parser.read_string(&self.base.name, "URL", "", false, resolver);
        self.regex_str = parser.read_string(&self.base.name, "RegExp", "", false, resolver);
        self.string_index = parser.read_uint(&self.base.name, "StringIndex", 1, false, resolver) as usize;
        self.decode_chars = parser.read_bool(&self.base.name, "DecodeCharacterReference", false, false, resolver);
        self.allow_local_files = parser.read_bool(&self.base.name, "AllowLocalFiles", false, false, resolver);
        self.user_agent = parser.read_string(&self.base.name, "UserAgent", "", false, resolver);
        self.update_rate = parser.read_uint(&self.base.name, "UpdateRate", 1, false, resolver).max(1);
        if parser.read_bool(&self.base.name, "ForceReload", false, false, resolver) {
            self.update_counter = 0;
        }
        self.finish_action = parser.read_action_string(&self.base.name, "FinishAction", false);
        self.error_action = parser.read_action_string(&self.base.name, "ErrorAction", false);
    }

    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let taken = self.result_buf.lock().take();
        if let Some(body) = taken {
            self.last_raw = body.clone();
            self.apply_regex(&body);
        }
        let should_fetch = self.update_counter % self.update_rate == 0;
        self.update_counter = self.update_counter.wrapping_add(1);
        if should_fetch && !self.url.starts_with('[') {
            self.spawn_fetch();
        }
        self.base.initialized = true;
    }

    fn execute_bang(&mut self, command: &str) {
        if command.eq_ignore_ascii_case("Update") {
            self.spawn_fetch();
        } else if command.eq_ignore_ascii_case("Reset") {
            self.update_counter = 0;
            self.last_raw.clear();
            self.base.string_value = Some(String::new());
            self.base.apply_value(0.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_files_outside_permitted_roots() {
        let temp = std::env::temp_dir();
        let allowed_root = temp.join("rustymeter_webparser_test_root");
        let outside_file = temp.join("rustymeter_webparser_outside.txt");
        let _ = fs::create_dir_all(&allowed_root);
        let _ = fs::write(&outside_file, "secret");
        let canon_root = fs::canonicalize(&allowed_root).unwrap();

        assert!(read_local_file_with_roots(&outside_file, &[canon_root.clone()]).is_none());

        let inside_file = allowed_root.join("allowed.txt");
        let _ = fs::write(&inside_file, "ok");
        assert_eq!(
            read_local_file_with_roots(&inside_file, &[canon_root]).as_deref(),
            Some("ok")
        );

        let _ = fs::remove_file(&outside_file);
        let _ = fs::remove_file(&inside_file);
        let _ = fs::remove_dir_all(&allowed_root);
    }
}
