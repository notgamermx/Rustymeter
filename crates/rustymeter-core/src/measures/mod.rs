//! Measure trait, shared `MeasureBase`, AutoScale/Substitute formatting, and factory covering all
//! built-in Rainmeter measures.

pub mod calc;
pub mod cpu;
pub mod disk_space;
pub mod memory;
pub mod net;
pub mod plugin;
pub mod registry;
pub mod script;
pub mod system_misc;
pub mod time;
pub mod web_parser;

use crate::config_parser::{ConfigParser, SectionResolver};
use crate::if_actions::IfActions;
use regex::Regex;
use rustymeter_common::logger::Logger;
use std::collections::VecDeque;

const SCALE_1024: [f64; 4] = [
    1024.0 * 1024.0 * 1024.0 * 1024.0,
    1024.0 * 1024.0 * 1024.0,
    1024.0 * 1024.0,
    1024.0,
];
const SCALE_1000: [f64; 4] = [
    1000.0 * 1000.0 * 1000.0 * 1000.0,
    1000.0 * 1000.0 * 1000.0,
    1000.0 * 1000.0,
    1000.0,
];
const SCALE_SUFFIX: [&str; 4] = ["T", "G", "M", "k"];

#[derive(Debug, Clone)]
pub struct SubstituteRule {
    pub pattern: String,
    pub replacement: String,
}

#[derive(Debug, Clone)]
pub struct MeasureBase {
    pub name: String,
    pub measure_type: String,
    pub value: f64,
    pub old_value: Option<f64>,
    pub string_value: Option<String>,
    pub min_value: f64,
    pub max_value: f64,
    pub invert: bool,
    pub disabled: bool,
    pub paused: bool,
    pub dynamic_variables: bool,
    pub update_divider: i32,
    pub update_counter: i32,
    pub groups: Vec<String>,
    pub average_size: usize,
    pub average_buf: VecDeque<f64>,
    pub reg_exp_substitute: bool,
    pub substitutes: Vec<SubstituteRule>,
    pub on_change_action: String,
    pub if_actions: IfActions,
    pub initialized: bool,
}

impl MeasureBase {
    pub fn new(name: &str, measure_type: &str) -> Self {
        Self {
            name: name.to_owned(),
            measure_type: measure_type.to_owned(),
            value: 0.0,
            old_value: None,
            string_value: None,
            min_value: 0.0,
            max_value: 1.0,
            invert: false,
            disabled: false,
            paused: false,
            dynamic_variables: false,
            update_divider: 1,
            update_counter: 0,
            groups: Vec::new(),
            average_size: 0,
            average_buf: VecDeque::new(),
            reg_exp_substitute: false,
            substitutes: Vec::new(),
            on_change_action: String::new(),
            if_actions: IfActions::default(),
            initialized: false,
        }
    }

    pub fn read_common_options(
        &mut self,
        parser: &ConfigParser,
        resolver: Option<&dyn SectionResolver>,
    ) {
        let s = self.name.as_str();
        self.invert = parser.read_bool(s, "InvertMeasure", false, false, resolver);
        self.disabled = parser.read_bool(s, "Disabled", false, false, resolver);
        self.paused = parser.read_bool(s, "Paused", false, false, resolver);
        self.dynamic_variables = parser.read_bool(s, "DynamicVariables", false, false, resolver);
        self.update_divider = parser.read_int(s, "UpdateDivider", 1, false, resolver);
        self.min_value = parser.read_float(s, "MinValue", self.min_value, false, resolver);
        self.max_value = parser.read_float(s, "MaxValue", self.max_value, false, resolver);
        self.on_change_action = parser.read_action_string(s, "OnChangeAction", false);

        let group_s = parser.read_string(s, "Group", "", false, resolver);
        self.groups = group_s
            .split('|')
            .map(|g| g.trim().to_ascii_lowercase())
            .filter(|g| !g.is_empty())
            .collect();

        let avg = parser.read_uint(s, "AverageSize", 0, false, resolver) as usize;
        self.average_size = avg;
        if avg == 0 {
            self.average_buf.clear();
        }

        self.reg_exp_substitute = parser.read_bool(s, "RegExpSubstitute", false, false, resolver);
        let sub_s = parser.read_string(s, "Substitute", "", false, resolver);
        self.substitutes = parse_substitute(&sub_s);

        self.if_actions.read_options(parser, s, resolver);
    }

    pub fn apply_value(&mut self, raw: f64) {
        let v = if self.average_size > 0 {
            self.average_buf.push_back(raw);
            while self.average_buf.len() > self.average_size {
                self.average_buf.pop_front();
            }
            let sum: f64 = self.average_buf.iter().sum();
            sum / (self.average_buf.len().max(1) as f64)
        } else {
            raw
        };
        self.old_value = Some(self.value);
        self.value = v;
    }

    pub fn relative_value(&self) -> f64 {
        let range = self.max_value - self.min_value;
        let mut pct = if range.abs() < 1e-12 {
            0.0
        } else {
            ((self.value - self.min_value) / range).clamp(0.0, 1.0)
        };
        if self.invert {
            pct = 1.0 - pct;
        }
        pct
    }

    pub fn in_group(&self, group: &str) -> bool {
        let g = group.to_ascii_lowercase();
        self.groups.iter().any(|x| x == &g)
    }

    pub fn should_update(&mut self) -> bool {
        if self.disabled || self.paused {
            return false;
        }
        if self.update_divider < 0 {
            return !self.initialized;
        }
        self.update_counter += 1;
        if !self.initialized || self.update_counter >= self.update_divider.max(1) {
            self.update_counter = 0;
            true
        } else {
            false
        }
    }

    pub fn apply_substitute(&self, input: &str) -> String {
        if self.substitutes.is_empty() {
            return input.to_owned();
        }
        let mut s = input.to_owned();
        for rule in &self.substitutes {
            if self.reg_exp_substitute {
                if let Ok(re) = Regex::new(&rule.pattern) {
                    s = re.replace_all(&s, rule.replacement.as_str()).into_owned();
                }
            } else {
                s = s.replace(&rule.pattern, &rule.replacement);
            }
        }
        s
    }

    pub fn format_number(&self, autoscale: i32, num_decimals: i32, percentual: bool) -> String {
        if percentual {
            let pct = (self.relative_value() * 100.0).clamp(0.0, 100.0);
            let dec = num_decimals.max(0) as usize;
            return format!("{pct:.dec$}");
        }
        let mut v = self.value;
        if self.invert {
            v = self.max_value - (v - self.min_value);
        }
        if autoscale == 1 || autoscale == 2 {
            let table = if autoscale == 2 { &SCALE_1000 } else { &SCALE_1024 };
            let abs = v.abs();
            for (i, &unit) in table.iter().enumerate() {
                if abs >= unit {
                    let dec = if num_decimals >= 0 { num_decimals as usize } else { 1 };
                    return format!("{:.dec$}{}", v / unit, SCALE_SUFFIX[i]);
                }
            }
            let dec = if num_decimals >= 0 { num_decimals as usize } else { 0 };
            return format!("{v:.dec$}B");
        }
        let dec = if num_decimals >= 0 { num_decimals as usize } else { 0 };
        format!("{v:.dec$}")
    }

    pub fn take_actions(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) -> Vec<String> {
        let mut actions = Vec::new();
        if let Some(old) = self.old_value {
            if (old - self.value).abs() > 1e-12 && !self.on_change_action.is_empty() {
                actions.push(self.on_change_action.clone());
            }
        }
        let s = self
            .string_value
            .clone()
            .unwrap_or_else(|| self.format_number(0, 0, false));
        actions.extend(self.if_actions.evaluate(self.value, &s, parser, resolver));
        actions
    }
}

pub fn parse_substitute(raw: &str) -> Vec<SubstituteRule> {
    let mut rules = Vec::new();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return rules;
    }

    // If INI quote-stripping removed the outer quotes from `"a":"b","c":"d"`,
    // restore them so quoted pairs stay balanced.
    let owned;
    let src = if !trimmed.starts_with('"') && !trimmed.starts_with('\'') && trimmed.contains("\":\"") {
        owned = format!("\"{trimmed}\"");
        owned.as_str()
    } else if !trimmed.starts_with('\'') && !trimmed.starts_with('"') && trimmed.contains("':'") {
        owned = format!("'{trimmed}'");
        owned.as_str()
    } else {
        trimmed
    };

    let mut chars = src.chars().peekable();
    let read_token = |chars: &mut std::iter::Peekable<std::str::Chars<'_>>, stop: char| -> String {
        while matches!(chars.peek(), Some(c) if c.is_whitespace()) {
            chars.next();
        }
        let mut buf = String::new();
        if matches!(chars.peek(), Some('"' | '\'')) {
            let q = chars.next().unwrap();
            while let Some(c) = chars.next() {
                if c == q {
                    break;
                }
                buf.push(c);
            }
            while matches!(chars.peek(), Some(c) if c.is_whitespace()) {
                chars.next();
            }
            if chars.peek() == Some(&stop) {
                chars.next();
            }
        } else {
            while let Some(c) = chars.next() {
                if c == stop {
                    break;
                }
                buf.push(c);
            }
            return buf.trim().to_owned();
        }
        buf
    };

    while chars.peek().is_some() {
        let pat = read_token(&mut chars, ':');
        let rep = read_token(&mut chars, ',');
        if !pat.is_empty() {
            rules.push(SubstituteRule { pattern: pat, replacement: rep });
        }
    }
    rules
}

pub trait Measure: Send {
    fn base(&self) -> &MeasureBase;
    fn base_mut(&mut self) -> &mut MeasureBase;
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>);
    fn update(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>);
    fn get_string_value(&self) -> Option<String> {
        self.base().string_value.clone()
    }
    fn execute_bang(&mut self, command: &str) {
        Logger::global().debug(
            &self.base().name,
            format!("Ignored CommandMeasure: {command}"),
        );
    }
    fn call_custom_func(&self, _func: &str, _args: &[String]) -> Option<String> {
        None
    }
}

pub fn create_measure(name: &str, raw_type: &str, parser: &ConfigParser) -> Box<dyn Measure> {
    let lower = raw_type.trim().to_ascii_lowercase();
    match lower.as_str() {
        "calc" => Box::new(calc::CalcMeasure::new(name)),
        "time" => Box::new(time::TimeMeasure::new(name)),
        "uptime" => Box::new(time::UptimeMeasure::new(name)),
        "cpu" | "advancedcpu" => Box::new(cpu::CpuMeasure::new(name, raw_type)),
        "memory" => Box::new(memory::MemoryMeasure::new(name, memory::MemoryKind::Total)),
        "physicalmemory" => Box::new(memory::MemoryMeasure::new(name, memory::MemoryKind::Physical)),
        "virtualmemory" | "swapmemory" => {
            Box::new(memory::MemoryMeasure::new(name, memory::MemoryKind::Swap))
        }
        "freediskspace" => Box::new(disk_space::DiskSpaceMeasure::new(name)),
        "netin" => Box::new(net::NetMeasure::new(name, net::NetDir::In)),
        "netout" => Box::new(net::NetMeasure::new(name, net::NetDir::Out)),
        "nettotal" | "net" => Box::new(net::NetMeasure::new(name, net::NetDir::Total)),
        "registry" => Box::new(registry::RegistryMeasure::new(name)),
        "webparser" => Box::new(web_parser::WebParserMeasure::new(name)),
        "script" => Box::new(script::ScriptMeasure::new(name)),
        "plugin" => {
            let plugin_name = parser.read_string(name, "Plugin", "", false, None);
            let file_name = plugin_name
                .rsplit(['\\', '/'])
                .next()
                .unwrap_or(&plugin_name)
                .trim()
                .to_ascii_lowercase();
            let stem = file_name.strip_suffix(".dll").unwrap_or(&file_name);
            match stem {
                "webparser" => Box::new(web_parser::WebParserMeasure::new(name)),
                "sysinfo" | "sysinfoplugin" => Box::new(system_misc::SysInfoMeasure::new(name)),
                "powerplugin" | "power" => Box::new(system_misc::PowerMeasure::new(name)),
                "recyclemanager" => Box::new(system_misc::RecycleManagerMeasure::new(name)),
                "folderinfo" => Box::new(system_misc::FolderInfoMeasure::new(name)),
                "runcommand" => Box::new(system_misc::RunCommandMeasure::new(name)),
                "pingplugin" | "ping" => Box::new(system_misc::PingMeasure::new(name)),
                "quoteplugin" | "quote" => Box::new(system_misc::QuoteMeasure::new(name)),
                "process" => Box::new(system_misc::ProcessMeasure::new(name)),
                "wifistatus" => Box::new(system_misc::SimpleStubMeasure::new(name, "WifiStatus")),
                "nowplaying" => Box::new(system_misc::SimpleStubMeasure::new(name, "NowPlaying")),
                "audiolevel" => Box::new(system_misc::SimpleStubMeasure::new(name, "AudioLevel")),
                "actiontimer" => Box::new(system_misc::SimpleStubMeasure::new(name, "ActionTimer")),
                "fileview" => Box::new(system_misc::FolderInfoMeasure::new(name)),
                "usagemonitor" | "perfmon" | "resmon" => {
                    Box::new(system_misc::SimpleStubMeasure::new(name, &plugin_name))
                }
                _ => Box::new(plugin::PluginMeasure::new(name, &plugin_name)),
            }
        }
        "string" => Box::new(system_misc::StringMeasure::new(name)),
        "loop" => Box::new(system_misc::LoopMeasure::new(name)),
        "sysinfo" => Box::new(system_misc::SysInfoMeasure::new(name)),
        "power" => Box::new(system_misc::PowerMeasure::new(name)),
        "process" => Box::new(system_misc::ProcessMeasure::new(name)),
        "ping" => Box::new(system_misc::PingMeasure::new(name)),
        "runcommand" => Box::new(system_misc::RunCommandMeasure::new(name)),
        "recyclemanager" => Box::new(system_misc::RecycleManagerMeasure::new(name)),
        "folderinfo" => Box::new(system_misc::FolderInfoMeasure::new(name)),
        "quote" => Box::new(system_misc::QuoteMeasure::new(name)),
        _ => Box::new(system_misc::SimpleStubMeasure::new(name, raw_type)),
    }
}
