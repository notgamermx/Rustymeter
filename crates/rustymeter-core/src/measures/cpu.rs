use super::{Measure, MeasureBase};
use crate::config_parser::{ConfigParser, SectionResolver};
use windows::Win32::Foundation::FILETIME;
use windows::Win32::System::Threading::GetSystemTimes;

fn ft_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

pub struct CpuMeasure {
    base: MeasureBase,
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
}

impl CpuMeasure {
    pub fn new(name: &str, raw_type: &str) -> Self {
        let mut base = MeasureBase::new(name, raw_type);
        base.min_value = 0.0;
        base.max_value = 100.0;
        Self {
            base,
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
        }
    }
}

impl Measure for CpuMeasure {
    fn base(&self) -> &MeasureBase { &self.base }
    fn base_mut(&mut self) -> &mut MeasureBase { &mut self.base }

    fn read_options(&mut self, parser: &ConfigParser, resolver: Option<&dyn SectionResolver>) {
        self.base.read_common_options(parser, resolver);
        self.base.min_value = 0.0;
        self.base.max_value = 100.0;
    }

    fn update(&mut self, _parser: &ConfigParser, _resolver: Option<&dyn SectionResolver>) {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        let pct = unsafe {
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_ok() {
                let i = ft_to_u64(idle);
                let k = ft_to_u64(kernel);
                let u = ft_to_u64(user);
                if self.prev_kernel != 0 || self.prev_user != 0 {
                    let di = i.saturating_sub(self.prev_idle);
                    let dk = k.saturating_sub(self.prev_kernel);
                    let du = u.saturating_sub(self.prev_user);
                    let total = dk.saturating_add(du);
                    self.prev_idle = i;
                    self.prev_kernel = k;
                    self.prev_user = u;
                    if total > 0 {
                        ((total.saturating_sub(di)) as f64 / total as f64) * 100.0
                    } else {
                        0.0
                    }
                } else {
                    self.prev_idle = i;
                    self.prev_kernel = k;
                    self.prev_user = u;
                    0.0
                }
            } else {
                0.0
            }
        };
        self.base.apply_value(pct.clamp(0.0, 100.0));
        self.base.initialized = true;
    }
}
