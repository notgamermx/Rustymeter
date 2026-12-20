//! Remaining built-in Rainmeter measures: String, Loop, SysInfo, Power, Process, Ping,
//! RunCommand, RecycleManager, FolderInfo, Quote, and compatible stubs.

use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use rustymeter_common::string_parser::to_wide;
use rustymeter_common::win_util::primary_screen_size;
use std::path::Path;
use std::process::Command;
use windows::core::PCWSTR;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};

pub struct StringMeasure {
    base: MeasureBase,
    text: String,
}

impl StringMeasure {
    pub fn new(name: &str) -> Self {
        Self { base: MeasureBase::new(name, "String"), text: String::new() }
    }
}

impl Measure for StringMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.text = parser.read_string(&self.base.name, "String", "", false, resolver);
    }
    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        if let Ok(n) = self.text.trim().parse::<f64>() {
            self.base.apply_value(n);
        }
        self.base.string_value = Some(self.base.apply_substitute(&self.text));
        self.base.initialized = true;
    }
}

pub struct LoopMeasure {
    base: MeasureBase,
    start: i64,
    end: i64,
    increment: i64,
    current: i64,
    loop_count: u64,
    runs: u64,
}

impl LoopMeasure {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeasureBase::new(name, "Loop"),
            start: 1,
            end: 100,
            increment: 1,
            current: 0,
            loop_count: 0,
            runs: 0,
        }
    }
}

impl Measure for LoopMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.start = parser.read_int(&self.base.name, "StartValue", 1, false, resolver) as i64;
        self.end = parser.read_int(&self.base.name, "EndValue", 100, false, resolver) as i64;
        self.increment = parser.read_int(&self.base.name, "Increment", 1, false, resolver) as i64;
        self.loop_count = parser.read_uint(&self.base.name, "LoopCount", 0, false, resolver) as u64;
        if !self.base.initialized {
            self.current = self.start - self.increment;
        }
    }
    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        if self.loop_count == 0 || self.runs < self.loop_count {
            self.current += self.increment;
            if (self.increment > 0 && self.current > self.end)
                || (self.increment < 0 && self.current < self.end)
            {
                self.runs += 1;
                if self.loop_count == 0 || self.runs < self.loop_count {
                    self.current = self.start;
                } else {
                    self.current = self.end;
                }
            }
        }
        self.base.apply_value(self.current as f64);
        self.base.string_value = Some(self.current.to_string());
        self.base.initialized = true;
    }
}

pub struct SysInfoMeasure {
    base: MeasureBase,
    sys_info_type: String,
}

impl SysInfoMeasure {
    pub fn new(name: &str) -> Self {
        Self { base: MeasureBase::new(name, "SysInfo"), sys_info_type: String::new() }
    }
}

impl Measure for SysInfoMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.sys_info_type = parser.read_string(&self.base.name, "SysInfoType", "COMPUTER_NAME", false, resolver);
    }
    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let (sw, sh) = primary_screen_size();
        let val = match self.sys_info_type.to_ascii_uppercase().as_str() {
            "COMPUTER_NAME" => std::env::var("COMPUTERNAME").unwrap_or_default(),
            "USER_NAME" => std::env::var("USERNAME").unwrap_or_default(),
            "OS_VERSION" => "Windows".into(),
            "SCREEN_SIZE" => format!("{sw} x {sh}"),
            "NUM_MONITORS" => rustymeter_common::win_util::enumerate_monitors().len().to_string(),
            "NUM_CORES" | "NUM_LOGICAL_CORES" => std::thread::available_parallelism()
                .map(|n| n.get().to_string())
                .unwrap_or_else(|_| "1".into()),
            _ => String::new(),
        };
        if let Ok(n) = val.parse::<f64>() {
            self.base.apply_value(n);
        }
        self.base.string_value = Some(self.base.apply_substitute(&val));
        self.base.initialized = true;
    }
}

pub struct PowerMeasure {
    base: MeasureBase,
    power_state: String,
}

impl PowerMeasure {
    pub fn new(name: &str) -> Self {
        Self { base: MeasureBase::new(name, "Power"), power_state: "PERCENT".into() }
    }
}

impl Measure for PowerMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.power_state = parser.read_string(&self.base.name, "PowerState", "PERCENT", false, resolver);
    }
    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let mut sps = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut sps) }.is_ok() {
            let v = match self.power_state.to_ascii_uppercase().as_str() {
                "ACLINE" => sps.ACLineStatus as f64,
                "LIFETIME" => sps.BatteryLifeTime as f64,
                "FULLLIFETIME" => sps.BatteryFullLifeTime as f64,
                _ => {
                    self.base.max_value = 100.0;
                    if sps.BatteryLifePercent == 255 { 100.0 } else { sps.BatteryLifePercent as f64 }
                }
            };
            self.base.apply_value(v);
        }
        self.base.initialized = true;
    }
}

pub struct RecycleManagerMeasure {
    base: MeasureBase,
    recycle_type: String,
}

impl RecycleManagerMeasure {
    pub fn new(name: &str) -> Self {
        Self { base: MeasureBase::new(name, "RecycleManager"), recycle_type: "COUNT".into() }
    }
}

impl Measure for RecycleManagerMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.recycle_type = parser.read_string(&self.base.name, "RecycleType", "COUNT", false, resolver);
    }
    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        let res = unsafe { SHQueryRecycleBinW(PCWSTR::null(), &mut info) };
        if res.is_ok() {
            let v = if self.recycle_type.eq_ignore_ascii_case("SIZE") {
                info.i64Size.max(0) as f64
            } else {
                info.i64NumItems.max(0) as f64
            };
            self.base.apply_value(v);
        }
        self.base.initialized = true;
    }
    fn execute_bang(&mut self, command: &str) {
        if command.eq_ignore_ascii_case("EmptyBin") || command.eq_ignore_ascii_case("EmptyBinSilent") {
            let flags = if command.eq_ignore_ascii_case("EmptyBinSilent") { 7u32 } else { 0u32 };
            unsafe {
                let _ = windows::Win32::UI::Shell::SHEmptyRecycleBinW(
                    windows::Win32::Foundation::HWND::default(),
                    PCWSTR::null(),
                    flags,
                );
            }
        } else if command.eq_ignore_ascii_case("OpenBin") {
            rustymeter_common::win_util::shell_open("shell:RecycleBinFolder", "", None);
        }
    }
}

pub struct FolderInfoMeasure {
    base: MeasureBase,
    folder: String,
    info_type: String,
}

impl FolderInfoMeasure {
    pub fn new(name: &str) -> Self {
        Self { base: MeasureBase::new(name, "FolderInfo"), folder: String::new(), info_type: "FolderSize".into() }
    }
}

impl Measure for FolderInfoMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.folder = parser.read_string(&self.base.name, "Folder", "", false, resolver);
        self.info_type = parser.read_string(&self.base.name, "InfoType", "FolderSize", false, resolver);
    }
    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let p = Path::new(&self.folder);
        if let Ok(rd) = std::fs::read_dir(p) {
            let (mut files, mut dirs, mut bytes) = (0u64, 0u64, 0u64);
            for entry in rd.flatten() {
                if let Ok(meta) = entry.metadata() {
                    if meta.is_dir() { dirs += 1; } else { files += 1; bytes += meta.len(); }
                }
            }
            let v = match self.info_type.to_ascii_lowercase().as_str() {
                "filecount" => files as f64,
                "foldercount" => dirs as f64,
                _ => bytes as f64,
            };
            self.base.apply_value(v);
        }
        self.base.initialized = true;
    }
}

pub struct RunCommandMeasure {
    base: MeasureBase,
    program: String,
    parameter: String,
}

impl RunCommandMeasure {
    pub fn new(name: &str) -> Self {
        Self { base: MeasureBase::new(name, "RunCommand"), program: String::new(), parameter: String::new() }
    }
}

impl Measure for RunCommandMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.program = parser.read_string(&self.base.name, "Program", "", false, resolver);
        self.parameter = parser.read_string(&self.base.name, "Parameter", "", false, resolver);
    }
    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        self.base.initialized = true;
    }
    fn execute_bang(&mut self, command: &str) {
        if command.eq_ignore_ascii_case("Run") && !self.program.is_empty() {
            let mut cmd = Command::new(&self.program);
            if !self.parameter.is_empty() {
                cmd.args(self.parameter.split_whitespace());
            }
            if let Ok(out) = cmd.output() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
                self.base.string_value = Some(self.base.apply_substitute(&s));
            }
        }
    }
}

pub struct ProcessMeasure {
    base: MeasureBase,
    process_name: String,
}

impl ProcessMeasure {
    pub fn new(name: &str) -> Self {
        Self { base: MeasureBase::new(name, "Process"), process_name: String::new() }
    }
}

impl Measure for ProcessMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.process_name = parser.read_string(&self.base.name, "ProcessName", "", false, resolver);
    }
    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let _ = to_wide(&self.process_name);
        self.base.apply_value(-1.0);
        self.base.initialized = true;
    }
}

pub struct PingMeasure {
    base: MeasureBase,
    dest_address: String,
}

impl PingMeasure {
    pub fn new(name: &str) -> Self {
        Self { base: MeasureBase::new(name, "Ping"), dest_address: String::new() }
    }
}

impl Measure for PingMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.dest_address = parser.read_string(&self.base.name, "DestAddress", "", false, resolver);
    }
    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let _ = &self.dest_address;
        self.base.initialized = true;
    }
}

pub struct QuoteMeasure {
    base: MeasureBase,
    path_name: String,
}

impl QuoteMeasure {
    pub fn new(name: &str) -> Self {
        Self { base: MeasureBase::new(name, "Quote"), path_name: String::new() }
    }
}

impl Measure for QuoteMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.path_name = parser.read_string(&self.base.name, "PathName", "", false, resolver);
    }
    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        if !self.path_name.is_empty() {
            if let Ok(content) = std::fs::read_to_string(&self.path_name) {
                let first = content.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
                self.base.string_value = Some(self.base.apply_substitute(first));
            }
        }
        self.base.initialized = true;
    }
}

pub struct SimpleStubMeasure {
    base: MeasureBase,
}

impl SimpleStubMeasure {
    pub fn new(name: &str, mtype: &str) -> Self {
        Self { base: MeasureBase::new(name, mtype) }
    }
}

impl Measure for SimpleStubMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }
    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
    }
    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        self.base.initialized = true;
    }
}
