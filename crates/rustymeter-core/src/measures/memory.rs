use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryKind {
    Total,
    Physical,
    Swap,
}

pub struct MemoryMeasure {
    base: MeasureBase,
    kind: MemoryKind,
    total_ram: bool,
}

impl MemoryMeasure {
    pub fn new(name: &str, kind: MemoryKind) -> Self {
        Self {
            base: MeasureBase::new(name, "Memory"),
            kind,
            total_ram: false,
        }
    }
}

impl Measure for MemoryMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.total_ram = parser.read_bool(&self.base.name, "Total", false, false, resolver);
    }

    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let mut ms = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        unsafe {
            if GlobalMemoryStatusEx(&mut ms).is_ok() {
                let (used, total) = match self.kind {
                    MemoryKind::Physical => {
                        let t = ms.ullTotalPhys as f64;
                        let u = (ms.ullTotalPhys.saturating_sub(ms.ullAvailPhys)) as f64;
                        (u, t)
                    }
                    MemoryKind::Swap => {
                        let t = ms.ullTotalPageFile as f64;
                        let u = (ms.ullTotalPageFile.saturating_sub(ms.ullAvailPageFile)) as f64;
                        (u, t)
                    }
                    MemoryKind::Total => {
                        let t = (ms.ullTotalPhys.saturating_add(ms.ullTotalPageFile)) as f64;
                        let avail = ms.ullAvailPhys.saturating_add(ms.ullAvailPageFile);
                        let u = (ms.ullTotalPhys.saturating_add(ms.ullTotalPageFile).saturating_sub(avail)) as f64;
                        (u, t)
                    }
                };
                self.base.min_value = 0.0;
                self.base.max_value = total.max(1.0);
                self.base.apply_value(if self.total_ram { total } else { used });
            }
        }
        self.base.initialized = true;
    }
}
