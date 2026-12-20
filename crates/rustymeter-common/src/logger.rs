//! Thread-safe logger with ring buffer, optional file sink, and UI subscribers.

use chrono::Local;
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(i32)]
pub enum LogLevel {
    Error = 1,
    Warning = 2,
    Notice = 3,
    Debug = 4,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            LogLevel::Error => "ERRO",
            LogLevel::Warning => "WARN",
            LogLevel::Notice => "NOTE",
            LogLevel::Debug => "DBUG",
        }
    }

    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => LogLevel::Error,
            2 => LogLevel::Warning,
            4 => LogLevel::Debug,
            _ => LogLevel::Notice,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub level: LogLevel,
    pub timestamp: String,
    pub source: String,
    pub message: String,
}

struct LoggerInner {
    entries: VecDeque<LogEntry>,
    max_entries: usize,
    log_to_file: bool,
    log_file: Option<PathBuf>,
    debug_enabled: bool,
    listeners: Vec<Arc<dyn Fn(&LogEntry) + Send + Sync>>,
}

pub struct Logger {
    inner: Mutex<LoggerInner>,
}

impl Logger {
    fn new() -> Self {
        Self {
            inner: Mutex::new(LoggerInner {
                entries: VecDeque::with_capacity(256),
                max_entries: 1000,
                log_to_file: false,
                log_file: None,
                debug_enabled: false,
                listeners: Vec::new(),
            }),
        }
    }

    pub fn global() -> &'static Logger {
        static INSTANCE: OnceLock<Logger> = OnceLock::new();
        INSTANCE.get_or_init(Logger::new)
    }

    pub fn set_debug(&self, enabled: bool) {
        self.inner.lock().debug_enabled = enabled;
    }

    pub fn is_debug(&self) -> bool {
        self.inner.lock().debug_enabled
    }

    pub fn set_log_file(&self, path: Option<PathBuf>, enabled: bool) {
        let mut g = self.inner.lock();
        g.log_file = path;
        g.log_to_file = enabled;
    }

    pub fn log_file_path(&self) -> Option<PathBuf> {
        self.inner.lock().log_file.clone()
    }

    pub fn subscribe(&self, cb: Arc<dyn Fn(&LogEntry) + Send + Sync>) {
        self.inner.lock().listeners.push(cb);
    }

    pub fn clear(&self) {
        self.inner.lock().entries.clear();
    }

    pub fn entries(&self) -> Vec<LogEntry> {
        self.inner.lock().entries.iter().cloned().collect()
    }

    pub fn log(&self, level: LogLevel, source: &str, message: &str) {
        let entry = LogEntry {
            level,
            timestamp: Local::now().format("%H:%M:%S.%3f").to_string(),
            source: source.to_owned(),
            message: message.to_owned(),
        };

        let (listeners, file_to_write) = {
            let mut g = self.inner.lock();
            if level == LogLevel::Debug && !g.debug_enabled {
                return;
            }
            if g.entries.len() >= g.max_entries {
                g.entries.pop_front();
            }
            g.entries.push_back(entry.clone());
            let fp = if g.log_to_file {
                g.log_file.clone()
            } else {
                None
            };
            (g.listeners.clone(), fp)
        };

        if let Some(path) = file_to_write {
            append_log_file(&path, &entry);
        }
        for cb in listeners {
            cb(&entry);
        }
    }

    pub fn error(&self, source: &str, msg: impl AsRef<str>) {
        self.log(LogLevel::Error, source, msg.as_ref());
    }
    pub fn warn(&self, source: &str, msg: impl AsRef<str>) {
        self.log(LogLevel::Warning, source, msg.as_ref());
    }
    pub fn notice(&self, source: &str, msg: impl AsRef<str>) {
        self.log(LogLevel::Notice, source, msg.as_ref());
    }
    pub fn debug(&self, source: &str, msg: impl AsRef<str>) {
        self.log(LogLevel::Debug, source, msg.as_ref());
    }
}

fn append_log_file(path: &Path, entry: &LogEntry) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(
            f,
            "{} ({}) {} : {}",
            entry.level.as_str(),
            entry.timestamp,
            entry.source,
            entry.message
        );
    }
}
