use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use rustymeter_common::datetime_parser::format_now_with_offset;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::Win32::System::SystemInformation::GetTickCount64;

pub struct TimeMeasure {
    base: MeasureBase,
    format: String,
    timezone: Option<f64>,
}

impl TimeMeasure {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeasureBase::new(name, "Time"),
            format: "%H:%M:%S".into(),
            timezone: None,
        }
    }
}

impl Measure for TimeMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.format = parser.read_string(&self.base.name, "Format", "%H:%M:%S", false, resolver);
        let tz = parser.read_string(&self.base.name, "TimeZone", "", false, resolver);
        self.timezone = if tz.trim().is_empty() || tz.eq_ignore_ascii_case("local") {
            None
        } else {
            tz.trim().parse::<f64>().ok()
        };
    }

    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        self.base.apply_value(secs);
        let formatted = format_now_with_offset(&self.format, self.timezone);
        self.base.string_value = Some(self.base.apply_substitute(&formatted));
        self.base.initialized = true;
    }
}

pub struct UptimeMeasure {
    base: MeasureBase,
    format: String,
    add_days_to_hours: bool,
}

impl UptimeMeasure {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeasureBase::new(name, "Uptime"),
            format: "%4!i!d %3!i!:%2!02i!".into(),
            add_days_to_hours: false,
        }
    }
}

impl Measure for UptimeMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.format = parser.read_string(&self.base.name, "Format", "%4!i!d %3!i!:%2!02i!", false, resolver);
        self.add_days_to_hours = parser.read_bool(&self.base.name, "AddDaysToHours", false, false, resolver);
    }

    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let total_secs = unsafe { GetTickCount64() } / 1000;
        self.base.apply_value(total_secs as f64);
        let days = total_secs / 86400;
        let hours = if self.add_days_to_hours {
            total_secs / 3600
        } else {
            (total_secs % 86400) / 3600
        };
        let mins = (total_secs % 3600) / 60;
        let secs = total_secs % 60;
        let s = self
            .format
            .replace("%4!i!", &days.to_string())
            .replace("%4!02i!", &format!("{days:02}"))
            .replace("%3!i!", &hours.to_string())
            .replace("%3!02i!", &format!("{hours:02}"))
            .replace("%2!i!", &mins.to_string())
            .replace("%2!02i!", &format!("{mins:02}"))
            .replace("%1!i!", &secs.to_string())
            .replace("%1!02i!", &format!("{secs:02}"));
        self.base.string_value = Some(self.base.apply_substitute(&s));
        self.base.initialized = true;
    }
}
