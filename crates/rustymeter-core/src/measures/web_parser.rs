use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use parking_lot::Mutex;
use regex::Regex;
use rustymeter_common::string_parser::decode_html_entities;
use std::sync::Arc;

pub struct WebParserMeasure {
    base: MeasureBase,
    url: String,
    regex_str: String,
    string_index: usize,
    decode_chars: bool,
    finish_action: String,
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
            finish_action: String::new(),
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
        let buf = self.result_buf.clone();
        let flag = self.in_flight.clone();
        *flag.lock() = true;
        std::thread::spawn(move || {
            let body = if let Some(path) = url.strip_prefix("file://") {
                std::fs::read_to_string(path).ok()
            } else {
                ureq::get(&url)
                    .timeout(std::time::Duration::from_secs(10))
                    .call()
                    .ok()
                    .and_then(|r| r.into_string().ok())
            };
            if let Some(text) = body {
                *buf.lock() = Some(text);
            }
            *flag.lock() = false;
        });
    }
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
        self.finish_action = parser.read_action_string(&self.base.name, "FinishAction", false);
    }

    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let taken = self.result_buf.lock().take();
        if let Some(body) = taken {
            self.last_raw = body.clone();
            self.apply_regex(&body);
        }
        if !self.url.starts_with('[') {
            self.spawn_fetch();
        }
        self.base.initialized = true;
    }

    fn execute_bang(&mut self, command: &str) {
        if command.eq_ignore_ascii_case("Update") {
            self.spawn_fetch();
        }
    }
}
