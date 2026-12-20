use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use rustymeter_common::string_parser::to_wide;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

pub struct DiskSpaceMeasure {
    base: MeasureBase,
    drive: String,
    total_mode: bool,
    invert_measure: bool,
}

impl DiskSpaceMeasure {
    pub fn new(name: &str) -> Self {
        Self {
            base: MeasureBase::new(name, "FreeDiskSpace"),
            drive: "C:\\".into(),
            total_mode: false,
            invert_measure: false,
        }
    }
}

impl Measure for DiskSpaceMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        let d = parser.read_string(&self.base.name, "Drive", "C:\\", false, resolver);
        self.drive = if d.ends_with('\\') || d.ends_with('/') { d } else { format!("{d}\\") };
        self.total_mode = parser.read_bool(&self.base.name, "Total", false, false, resolver);
        self.invert_measure = self.base.invert;
    }

    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let wide = to_wide(&self.drive);
        let mut free_avail = 0u64;
        let mut total_bytes = 0u64;
        let mut total_free = 0u64;
        unsafe {
            if GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total_bytes),
                Some(&mut total_free),
            )
            .is_ok()
            {
                self.base.min_value = 0.0;
                self.base.max_value = (total_bytes as f64).max(1.0);
                let val = if self.total_mode {
                    total_bytes as f64
                } else {
                    free_avail as f64
                };
                self.base.apply_value(val);
            }
        }
        self.base.initialized = true;
    }
}
